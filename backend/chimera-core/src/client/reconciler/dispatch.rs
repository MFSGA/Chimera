//! Round admission and dispatch for the single runtime mailbox.
use super::{
    committed::SourceDomain,
    mailbox::{
        ActiveOperation, AdmissionFailure, Mailbox, Request, RequestKind, Response,
        ShutdownAdmission, replay_shutdown,
    },
    plan::{Conclusion, RunIntent, Trigger},
    release::ReleaseObservation,
    worker::{WorkerCompletion, WorkerPlan, WorkerWorkflow, spawn_worker},
    workflow::{RuntimeAdmission, RuntimeReconcilerState},
};
#[cfg(any(test, feature = "test-support"))]
use crate::actor_v2::service_policy::ServicePhase;
use crate::client::core_lifecycle::command::{Command, runtime_trigger};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[cfg(any(test, feature = "test-support"))]
pub fn is_source_only_application_patch<P>(command: &Command<P>) -> bool {
    matches!(
        command,
        Command::PatchApplicationConfig {
            patch,
            service_connected,
            ..
        }
            if !crate::state::mutation::impact::application_patch_requires_reconcile(
                patch,
                *service_connected,
            )
    )
}

pub fn request_kind<P>(command: &Command<P>) -> RequestKind {
    #[cfg(any(test, feature = "test-support"))]
    if is_source_only_application_patch(command) {
        return RequestKind::SourceOnly;
    }
    if matches!(command, Command::CacheStartupUnsettled { .. }) {
        RequestKind::SourceOnly
    } else if matches!(
        command,
        Command::StartupReconcile { .. }
            | Command::RecoverStartup { .. }
            | Command::RetryStartup { .. }
            | Command::ServiceEndpointDown(..)
    ) {
        RequestKind::StartupOwner
    } else {
        RequestKind::Other
    }
}

/// Ref's sole request admission, retaining the staged Chimera shutdown waiters
/// and actual host connectivity sampled in the same mailbox turn.
pub enum RequestAdmission<P> {
    Accepted,
    Close,
    Reject(Request<Command<P>>, AdmissionFailure),
}

impl RuntimeReconcilerState {
    pub fn request<P>(
        &mut self,
        mailbox: &mut Mailbox<Command<P>>,
        request: Request<Command<P>>,
        #[cfg(any(test, feature = "test-support"))] service_connected: bool,
    ) -> RequestAdmission<P> {
        if self.closing()
            && matches!(
                &request.command,
                Command::RecoverStartup { .. }
                    | Command::RetryStartup { .. }
                    | Command::ServiceEndpointDown(..)
                    | Command::FollowService { .. }
                    | Command::ReconcileSource
                    | Command::Reconcile
            )
        {
            return RequestAdmission::Reject(request, AdmissionFailure::Closing);
        }
        #[cfg(any(test, feature = "test-support"))]
        let mut request = request;
        #[cfg(any(test, feature = "test-support"))]
        if let Command::PatchApplicationConfig {
            service_connected: patch_service_connected,
            ..
        } = &mut request.command
        {
            *patch_service_connected = service_connected;
        }
        if matches!(&request.command, Command::Shutdown) {
            match mailbox.shutdown_admission() {
                ShutdownAdmission::Replay(error) => {
                    mailbox.settle(request.response, replay_shutdown(&error));
                }
                ShutdownAdmission::Full => {
                    return RequestAdmission::Reject(
                        request,
                        AdmissionFailure::TooManyShutdownWaiters,
                    );
                }
                ShutdownAdmission::Wait { first } => {
                    mailbox.enqueue_shutdown_waiter(request.response);
                    if first {
                        return RequestAdmission::Close;
                    }
                }
            }
        } else if let Err(reason) = mailbox.admit_request(request_kind(&request.command)) {
            return RequestAdmission::Reject(request, reason);
        } else {
            if let Command::ScriptStorageCommitted { revision } = &request.command {
                self.seen_sources.observe_script_storage(*revision);
            }
            mailbox.pending.push_back(request);
        }
        RequestAdmission::Accepted
    }

    fn start(
        &self,
        id: chimera_core_manager::OperationId,
        reconciler: &tokio::sync::watch::Sender<super::status::ReconcilerStatus>,
    ) -> super::committed::SourceVersions {
        reconciler.send_modify(|status| status.begin(id));
        self.seen_sources.clone()
    }
}

/// Check run intent and the current committed version when a queued request
/// reaches execution, not merely when the original caller enqueues it.
pub enum RoundAdmission<P> {
    Run(Request<Command<P>>),
    Skipped,
    Rejected(Request<Command<P>>, anyhow::Error),
}

impl<P> Mailbox<Command<P>> {
    pub fn admit_round(
        &self,
        runtime: &mut RuntimeReconcilerState,
        request: Request<Command<P>>,
    ) -> RoundAdmission<P> {
        use crate::client::core_lifecycle::command::admission_command;
        // An unresolved startup owner also blocks explicit Start. Re-establish
        // ownership with the current intent, even when no Core should run.
        if self.owner_unproven() && matches!(&request.command, Command::RecoverStartup { .. }) {
            return RoundAdmission::Run(request);
        }
        match runtime.admit(admission_command(&request.command)) {
            RuntimeAdmission::Run => RoundAdmission::Run(request),
            RuntimeAdmission::SkipInactive => {
                self.settle(request.response, Ok(()));
                RoundAdmission::Skipped
            }
            RuntimeAdmission::RejectStoppedChecked => RoundAdmission::Rejected(
                request,
                anyhow::anyhow!("checked runtime cannot apply while stopped"),
            ),
            RuntimeAdmission::RejectStaleChecked => RoundAdmission::Rejected(
                request,
                anyhow::anyhow!("checked runtime source is no longer the latest committed version"),
            ),
        }
    }

    /// Start a round on the existing worker and retain its JoinHandle in the
    /// same mailbox. A host phase observer is the only side effect supplied
    /// by the composition root; no separate command execution path exists.
    pub fn launch_round<W, M, F>(
        &mut self,
        actor: &ractor::ActorRef<M>,
        workflow: W,
        request: Request<Command<P>>,
        runtime: &RuntimeReconcilerState,
        reconciler: &tokio::sync::watch::Sender<super::status::ReconcilerStatus>,
        #[cfg(any(test, feature = "test-support"))] publish_legacy_service: bool,
        #[cfg(any(test, feature = "test-support"))] publish_phase: impl FnOnce(ServicePhase),
        completed: impl FnOnce(WorkerCompletion<W>, Trigger) -> F + Send + 'static,
    ) where
        P: Send + 'static,
        W: WorkerWorkflow<Command<P>>,
        F: std::future::Future<Output = M> + Send + 'static,
        M: ractor::Message,
    {
        let observed_sources = runtime.start(request.response.id, reconciler);
        let RoundDispatch {
            plan,
            trigger,
            checked_apply,
            checked_clash,
            #[cfg(any(test, feature = "test-support"))]
            service_phase,
        } = prepare_round(
            &request,
            #[cfg(any(test, feature = "test-support"))]
            publish_legacy_service,
        );
        let shutdown = plan.shutdown;
        #[cfg(any(test, feature = "test-support"))]
        if let Some(phase) = service_phase {
            publish_phase(phase);
        }
        let handoff = match &request.command {
            Command::Service { _lease: lease, .. } | Command::ReplaceCoreBinary(_, lease) => {
                Some(lease.clone())
            }
            _ => None,
        };
        let task = spawn_worker(actor, workflow, request.command, plan, move |completion| {
            completed(completion, trigger)
        });
        self.active = Some(ActiveOperation {
            handoff,
            response: request.response,
            task,
            shutdown,
            trigger,
            checked_clash,
            checked_apply,
            observed_sources,
        });
        self.publish();
    }
}

pub struct RoundDispatch {
    pub plan: WorkerPlan,
    pub trigger: Trigger,
    pub checked_apply: bool,
    pub checked_clash: bool,
    #[cfg(any(test, feature = "test-support"))]
    pub service_phase: Option<ServicePhase>,
}

pub fn prepare_round<P>(
    request: &Request<Command<P>>,
    #[cfg(any(test, feature = "test-support"))] publish_legacy_service: bool,
) -> RoundDispatch {
    let id = request.response.id;
    let trigger = runtime_trigger(&request.command);
    let checked_apply = matches!(&request.command, Command::ApplyChecked { .. });
    let checked_clash = matches!(
        &request.command,
        Command::ApplyChecked {
            domain: SourceDomain::Clash,
            ..
        }
    );
    let shutdown = matches!(&request.command, Command::Shutdown);
    let deferred_retry = request.deferred_retry.clone();
    #[cfg(any(test, feature = "test-support"))]
    let runtime_converged = match &request.command {
        Command::PatchApplicationConfig {
            runtime_converged, ..
        } => Some(Arc::clone(runtime_converged)),
        _ => None,
    };
    #[cfg(any(test, feature = "test-support"))]
    let application_runtime_reconcile = matches!(
        &request.command,
        Command::PatchApplicationConfig {
            patch,
            service_connected,
            ..
        }
            if crate::state::mutation::impact::application_patch_requires_reconcile(
                patch,
                *service_connected,
            )
    );
    let reconciled = matches!(
        &request.command,
        Command::Reconcile
            | Command::ReconcileSource
            | Command::ScriptStorageCommitted { .. }
            | Command::ApplyChecked { .. }
            | Command::StartCore
            | Command::StartupReconcile { .. }
            | Command::FollowService { .. }
            | Command::RecoverStartup { .. }
            | Command::RetryStartup { .. }
            | Command::RetryDeferredProfiles { .. }
            | Command::RecoverCore
            | Command::ReplaceCoreBinary(..)
    );
    #[cfg(any(test, feature = "test-support"))]
    let reconciled = reconciled
        || application_runtime_reconcile
        || matches!(
            &request.command,
            Command::SelectCore(_) | Command::ReconcileProfiles { .. }
        );
    use crate::client::core_lifecycle::ServiceOperation;
    #[cfg(any(test, feature = "test-support"))]
    let service_phase = match &request.command {
        Command::Service { operation, .. } => match operation {
            ServiceOperation::Install => Some(ServicePhase::Installing),
            ServiceOperation::Start => Some(ServicePhase::StartingDaemon),
            ServiceOperation::Restart => Some(ServicePhase::Restarting),
            ServiceOperation::Uninstall => Some(ServicePhase::Uninstalling),
            ServiceOperation::Update | ServiceOperation::Stop => None,
        },
        _ => None,
    };
    #[cfg(any(test, feature = "test-support"))]
    let service_mutation = matches!(
        &request.command,
        Command::Service { .. }
            | Command::ServiceEndpointDown(..)
            | Command::StartupReconcile { .. }
            | Command::FollowService { .. }
            | Command::RecoverStartup { .. }
            | Command::RetryStartup { .. }
    );
    let retry_reconcile_on_failure = matches!(
        &request.command,
        Command::Service { operation, .. } if !matches!(operation, ServiceOperation::Install)
    );
    let recover = matches!(&request.command, Command::RecoverCore);
    let service_endpoint_recovery = matches!(&request.command, Command::ServiceEndpointDown(..));
    let progress = match &request.command {
        Command::ReplaceCoreBinary(artifact, _) => Some(artifact.progress.clone()),
        _ => None,
    };

    let plan = WorkerPlan {
        id,
        shutdown,
        deferred_retry,
        reconciled,
        #[cfg(any(test, feature = "test-support"))]
        runtime_converged,
        #[cfg(any(test, feature = "test-support"))]
        service_mutation,
        #[cfg(any(test, feature = "test-support"))]
        publish_legacy_service,
        retry_reconcile_on_failure,
        recover,
        service_endpoint_recovery,
        progress,
    };
    RoundDispatch {
        plan,
        trigger,
        checked_apply,
        checked_clash,
        #[cfg(any(test, feature = "test-support"))]
        service_phase,
    }
}

impl<P> Mailbox<Command<P>> {
    pub fn enqueue_checked_source(
        &mut self,
        checked: super::checked::CheckedRuntimeCandidate,
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        authority: Arc<dyn super::authority::RuntimeSourceAuthority>,
        reply: Option<ractor::RpcReplyPort<anyhow::Result<()>>>,
    ) {
        let id = chimera_core_manager::OperationId::generate();
        self.pending.push_back(Request {
            command: Command::ApplyChecked {
                prepared: checked.prepared,
                core_spec: checked.core_spec,
                domain,
                version,
                authority,
                interrupt_mode: checked.interrupt_mode,
            },
            response: Response { id, reply },
            deferred_retry: None,
        });
    }

    /// Only these rounds drain a source notification deferred until handoff.
    pub fn owner_transition_pending(&self, startup_recovery_pending: &AtomicBool) -> bool {
        startup_recovery_pending.load(Ordering::Acquire)
            || self.pending.iter().any(|request| {
                matches!(
                    &request.command,
                    Command::FollowService { .. }
                        | Command::StartupReconcile { .. }
                        | Command::RecoverStartup { .. }
                        | Command::RetryStartup { .. }
                )
            })
    }

    pub fn owner_followup_allowed(
        &self,
        runtime: &RuntimeReconcilerState,
        startup_recovery_pending: &AtomicBool,
    ) -> bool {
        !runtime.closing()
            && runtime.run_intent == RunIntent::Running
            && !self.uncertain
            && !self.shutting_down
            && !self.owner_unproven()
            && self.active.is_none()
            && !self.owner_transition_pending(startup_recovery_pending)
            // Respect queued manual work without deferring committed sources
            // to a command which will never complete an owner handoff.
            && !self.pending.iter().any(|request| matches!(
                &request.command, Command::Service { .. } | Command::StopCore | Command::Shutdown
            ))
    }

    pub fn push_background(&mut self, command: Command<P>) -> bool {
        if self.queue_full() {
            tracing::warn!("dropping background lifecycle operation because the queue is full");
            return false;
        }
        self.pending.push_back(Request {
            command,
            response: Response {
                id: chimera_core_manager::OperationId::generate(),
                reply: None,
            },
            deferred_retry: None,
        });
        true
    }

    pub fn push_deferred_retry(&mut self, digest: String) -> bool {
        if self.queue_full() {
            tracing::warn!("dropping deferred Profile retry because the lifecycle queue is full");
            return false;
        }
        self.pending.push_back(Request {
            command: Command::RetryDeferredProfiles {
                digest: digest.clone(),
            },
            response: Response {
                id: chimera_core_manager::OperationId::generate(),
                reply: None,
            },
            deferred_retry: Some(digest),
        });
        true
    }

    pub fn enqueue_follow_service(
        &mut self,
        runtime: &mut RuntimeReconcilerState,
        #[cfg(any(test, feature = "test-support"))]
        transition: crate::client::core_lifecycle::ports::FixtureTransition,
    ) {
        if self.queue_full() {
            tracing::warn!("dropping Service owner follow-up because the lifecycle queue is full");
            runtime.service_handoff_maintenance =
                Some("Service owner handoff is waiting for lifecycle queue capacity".into());
            return;
        }
        runtime.service_handoff_maintenance = Some("Service owner handoff is pending".into());
        let operation_id = chimera_core_manager::OperationId::generate();
        // Complete ownership verification before later Core mutations.
        self.pending.push_front(Request {
            command: Command::FollowService {
                operation_id,
                #[cfg(any(test, feature = "test-support"))]
                transition,
            },
            response: Response {
                id: operation_id,
                reply: None,
            },
            deferred_retry: None,
        });
    }

    pub fn release_allowed(
        &self,
        runtime: &RuntimeReconcilerState,
        startup_recovery_pending: &AtomicBool,
        conclusion: &Conclusion,
    ) -> bool {
        self.owner_followup_allowed(runtime, startup_recovery_pending)
            && matches!(conclusion, Conclusion::Converged)
    }

    pub fn observe_release(
        &mut self,
        runtime: &mut RuntimeReconcilerState,
        observation: ReleaseObservation,
        explicit_retry: bool,
    ) {
        runtime.service_release_debt.observe(observation);
        if observation != ReleaseObservation::Owed
            || !runtime.service_release_debt.begin(explicit_retry)
        {
            return;
        }
        if self.queue_full() {
            runtime
                .service_release_debt
                .deferred("lifecycle queue is full".into());
            return;
        }
        self.push_background(Command::MaintainServiceRelease);
    }
}

/// The worker checks the current host and run intent again before handoff.
pub async fn follow_service<P>(
    mailbox: &mut Mailbox<Command<P>>,
    runtime: &mut RuntimeReconcilerState,
    startup_recovery_pending: &AtomicBool,
    workflow: Option<(
        &super::workflow_progress::WorkflowProgress,
        &impl AsRef<crate::client::core_lifecycle::CoreLifecycleWorkflow>,
    )>,
    #[cfg(any(test, feature = "test-support"))]
    service: &dyn crate::client::core_lifecycle::ports::ServiceLifecyclePort,
) -> bool {
    if !mailbox.owner_followup_allowed(runtime, startup_recovery_pending) {
        return false;
    }
    let Some((progress, lifecycle)) = workflow else {
        return false;
    };
    if !progress.service_host_change_due(lifecycle.as_ref()).await {
        return false;
    }
    #[cfg(any(test, feature = "test-support"))]
    let transition = match service.fixture_transition(true).await {
        Ok(transition) => transition,
        Err(error) => {
            tracing::debug!(%error, "Service owner follow-up deferred while a transition is active");
            runtime.service_handoff_maintenance = Some(format!(
                "Service ownership transition is waiting for its lease: {error:#}"
            ));
            return true;
        }
    };
    #[cfg(any(test, feature = "test-support"))]
    if !progress.service_host_change_due(lifecycle.as_ref()).await {
        return false;
    }
    mailbox.enqueue_follow_service(
        runtime,
        #[cfg(any(test, feature = "test-support"))]
        transition,
    );
    true
}

/// Keep deferred Profile recovery on the original mailbox and progress owner.
/// No timer or retry spends a budget before the current Core state is known.
pub async fn dispatch_deferred_retry<P>(
    mailbox: &mut Mailbox<Command<P>>,
    workflow: Option<(
        &mut super::workflow_progress::WorkflowProgress,
        &dyn crate::client::core_lifecycle::ports::CoreLifecyclePort,
    )>,
    digest: &str,
) -> Option<tokio::time::Instant> {
    use std::time::Duration;
    if mailbox.uncertain || mailbox.shutting_down {
        if let Some((progress, _)) = workflow {
            progress
                .finish_deferred_retry(digest, false, false, false, mailbox.uncertain, None)
                .await;
        }
        return None;
    }
    let Some((progress, core)) = workflow else {
        return Some(tokio::time::Instant::now() + super::mailbox::DIRTY_WINDOW);
    };
    if !mailbox.idle() || progress.has_unresolved_attempt() {
        return progress.reschedule_deferred_retry(digest, Duration::from_secs(5));
    }
    match core.status().await.ok() {
        Some(status) if matches!(status.state, chimera_ipc::api::status::CoreState::Running) => {
            if progress.begin_deferred_retry(digest)
                && !mailbox.push_deferred_retry(digest.to_owned())
            {
                return progress.reschedule_deferred_retry(digest, Duration::from_secs(1));
            }
        }
        Some(_) => progress.wait_for_deferred_dependency(digest),
        None => return progress.reschedule_deferred_retry(digest, Duration::from_secs(5)),
    }
    None
}

/// A startup timer must not restart the Core after StopCore.
pub enum StartupRetryAdmission {
    Ignore,
    Reschedule(tokio::time::Instant),
    Ready,
}

pub fn admit_startup_retry<P>(
    mailbox: &Mailbox<Command<P>>,
    runtime: &RuntimeReconcilerState,
    progress: Option<&mut super::workflow_progress::WorkflowProgress>,
    identity: &str,
) -> StartupRetryAdmission {
    if runtime.closing()
        || runtime.run_intent != RunIntent::Running
        || mailbox.uncertain
        || mailbox.shutting_down
    {
        return StartupRetryAdmission::Ignore;
    }
    if mailbox.queue_full() {
        return StartupRetryAdmission::Reschedule(
            tokio::time::Instant::now() + super::mailbox::DIRTY_WINDOW,
        );
    }
    let Some(progress) = progress else {
        return StartupRetryAdmission::Reschedule(
            tokio::time::Instant::now() + super::mailbox::DIRTY_WINDOW,
        );
    };
    if progress.startup_retry_due(identity) && progress.begin_startup_retry(identity) {
        StartupRetryAdmission::Ready
    } else {
        StartupRetryAdmission::Ignore
    }
}

pub fn publish_maintenance(
    runtime: &RuntimeReconcilerState,
    reconciler: &tokio::sync::watch::Sender<super::status::ReconcilerStatus>,
) {
    let product = reconciler.borrow().product_publication_maintenance();
    let reason = runtime.maintenance(product.as_deref());
    reconciler.send_modify(|status| status.set_maintenance(reason));
}

#[cfg(any(test, feature = "test-support"))]
pub fn record_startup_retry_lease_failure(
    workflow: Option<&mut super::workflow_progress::WorkflowProgress>,
    pending: &mut std::collections::VecDeque<(String, String)>,
    identity: String,
    reason: String,
) {
    if let Some(workflow) = workflow {
        workflow.defer_startup_retry(&identity, reason);
    } else {
        pending.push_back((identity, reason));
    }
}

#[cfg(any(test, feature = "test-support"))]
pub fn apply_pending_startup_retry_lease_failures(
    workflow: Option<&mut super::workflow_progress::WorkflowProgress>,
    pending: &mut std::collections::VecDeque<(String, String)>,
) {
    let Some(workflow) = workflow else {
        return;
    };
    while let Some((identity, reason)) = pending.pop_front() {
        workflow.defer_startup_retry(&identity, reason);
    }
}

#[cfg(test)]
mod tests {
    use super::super::mailbox::{CoreLifecycleStatus, MAX_PENDING};
    use super::*;

    fn mailbox() -> Mailbox<Command<()>> {
        Mailbox::new(
            tokio::sync::watch::channel(CoreLifecycleStatus::default()).0,
            Default::default(),
        )
    }

    fn request(command: Command<()>) -> Request<Command<()>> {
        Request {
            command,
            response: Response {
                id: chimera_core_manager::OperationId::generate(),
                reply: None,
            },
            deferred_retry: None,
        }
    }

    #[test]
    fn queued_service_or_stop_precedes_automatic_owner_followup() {
        let mut mailbox = mailbox();
        let mut runtime = RuntimeReconcilerState::default();
        runtime.run_intent = RunIntent::Running;
        let pending = AtomicBool::new(false);
        assert!(mailbox.owner_followup_allowed(&runtime, &pending));
        let handoff = Arc::new(tokio::sync::RwLock::new(()));
        for command in [
            Command::Service {
                operation: crate::client::core_lifecycle::ServiceOperation::Update,
                _lease: Arc::new(handoff.try_read_owned().unwrap()),
                transition: None,
            },
            Command::StopCore,
        ] {
            mailbox.pending.push_back(request(command));
            assert!(!mailbox.owner_followup_allowed(&runtime, &pending));
            use super::super::source_dispatch::{SourceAction, SourceDispatchFacts};
            let result = runtime.dispatch_source_committed(
                SourceDomain::Application,
                chimera_state_engine::Version::new(7),
                true,
                false,
                SourceDispatchFacts {
                    owner_transition_pending: mailbox.owner_transition_pending(&pending),
                    ..Default::default()
                },
            );
            assert!(matches!(result.action, SourceAction::MarkDirty));
            assert!(!runtime.source_after_handoff);
            mailbox.pending.pop_front();
            assert!(mailbox.owner_followup_allowed(&runtime, &pending));
        }
    }

    #[test]
    fn closing_refuses_recovery_but_retains_shutdown_admission() {
        let mut mailbox = mailbox();
        let mut runtime = RuntimeReconcilerState::default();
        runtime.closing_token.cancel();
        assert!(!mailbox.owner_followup_allowed(&runtime, &AtomicBool::new(false)));
        assert!(matches!(
            runtime.request(&mut mailbox, request(Command::Reconcile), false),
            RequestAdmission::Reject(_, AdmissionFailure::Closing)
        ));
        assert!(matches!(
            admit_startup_retry(&mailbox, &runtime, None, "target"),
            StartupRetryAdmission::Ignore
        ));
        assert!(matches!(
            runtime.request(&mut mailbox, request(Command::Shutdown), false),
            RequestAdmission::Close
        ));
    }

    #[test]
    fn startup_timer_never_acquires_lease_when_stopped_or_uncertain() {
        let mut mailbox = mailbox();
        let mut runtime = RuntimeReconcilerState::default();
        assert!(matches!(
            admit_startup_retry(&mailbox, &runtime, None, "target"),
            StartupRetryAdmission::Reschedule(_)
        ));
        runtime.run_intent = RunIntent::Stopped;
        assert!(matches!(
            admit_startup_retry(&mailbox, &runtime, None, "target"),
            StartupRetryAdmission::Ignore
        ));
        runtime.run_intent = RunIntent::Running;
        mailbox.uncertain = true;
        assert!(matches!(
            admit_startup_retry(&mailbox, &runtime, None, "target"),
            StartupRetryAdmission::Ignore
        ));
        mailbox.uncertain = false;
        mailbox.close();
        assert!(matches!(
            admit_startup_retry(&mailbox, &runtime, None, "target"),
            StartupRetryAdmission::Ignore
        ));
        assert!(mailbox.pending.is_empty());
    }

    #[tokio::test]
    async fn deferred_timer_preserves_target_while_worker_owns_workflow_but_not_after_close() {
        let mut mailbox = mailbox();
        assert!(
            dispatch_deferred_retry(&mut mailbox, None, "target")
                .await
                .is_some()
        );
        mailbox.uncertain = true;
        assert!(
            dispatch_deferred_retry(&mut mailbox, None, "target")
                .await
                .is_none()
        );
        mailbox.uncertain = false;
        mailbox.close();
        assert!(
            dispatch_deferred_retry(&mut mailbox, None, "target")
                .await
                .is_none()
        );
        assert!(mailbox.pending.is_empty());
    }

    #[test]
    fn received_request_and_shutdown_use_same_admission_and_terminal_history() {
        let mut mailbox = mailbox();
        assert!(matches!(
            RuntimeReconcilerState::default().request(
                &mut mailbox,
                request(Command::Reconcile),
                false
            ),
            RequestAdmission::Accepted
        ));
        assert_eq!(mailbox.pending.len(), 1);
        assert!(matches!(
            RuntimeReconcilerState::default().request(
                &mut mailbox,
                request(Command::Shutdown),
                false
            ),
            RequestAdmission::Close
        ));
        assert_eq!(mailbox.close().len(), 1);
        assert!(matches!(
            RuntimeReconcilerState::default().request(
                &mut mailbox,
                request(Command::Reconcile),
                false
            ),
            RequestAdmission::Reject(_, AdmissionFailure::Closing)
        ));
        let next = mailbox.take_next(|| Command::Shutdown).unwrap();
        mailbox.finish_operation(
            next.response,
            true,
            Err(anyhow::anyhow!("unconfirmed shutdown")),
        );
        assert!(matches!(
            RuntimeReconcilerState::default().request(
                &mut mailbox,
                request(Command::Shutdown),
                false
            ),
            RequestAdmission::Accepted
        ));
        let status = mailbox.status.borrow();
        assert_eq!(status.completed.len(), 2);
        assert!(
            status
                .completed
                .iter()
                .all(|result| result.error.as_deref() == Some("unconfirmed shutdown"))
        );
    }

    #[test]
    fn queued_reconcile_rechecks_stopped_intent_and_settles_without_worker() {
        let mut mailbox = mailbox();
        let mut runtime = RuntimeReconcilerState::default();
        assert!(matches!(
            RuntimeReconcilerState::default().request(
                &mut mailbox,
                request(Command::Reconcile),
                false
            ),
            RequestAdmission::Accepted
        ));
        runtime.run_intent = RunIntent::Stopped;
        let next = mailbox.take_next(|| Command::Shutdown).unwrap();
        assert!(matches!(
            mailbox.admit_round(&mut runtime, next),
            RoundAdmission::Skipped
        ));
        assert!(mailbox.active.is_none());
        assert_eq!(mailbox.status.borrow().completed.len(), 1);
        assert!(mailbox.status.borrow().completed[0].error.is_none());
    }

    #[test]
    fn release_is_only_admitted_for_converged_running_owner() {
        let mut mailbox = mailbox();
        let mut runtime = RuntimeReconcilerState::default();
        let pending = AtomicBool::new(false);
        assert!(mailbox.release_allowed(&runtime, &pending, &Conclusion::Converged));
        assert!(!mailbox.release_allowed(&runtime, &pending, &Conclusion::Inactive));
        runtime.run_intent = RunIntent::Stopped;
        assert!(!mailbox.release_allowed(&runtime, &pending, &Conclusion::Converged));
        runtime.run_intent = RunIntent::Running;
        pending.store(true, Ordering::Release);
        assert!(!mailbox.owner_followup_allowed(&runtime, &pending));
        pending.store(false, Ordering::Release);
        mailbox.ownership.mark_unproven();
        assert!(!mailbox.owner_followup_allowed(&runtime, &pending));
        mailbox
            .ownership
            .establish(crate::actor_v2::endpoint::ExecutionHost::Local);
        assert!(mailbox.owner_followup_allowed(&runtime, &pending));
        mailbox.uncertain = true;
        assert!(!mailbox.owner_followup_allowed(&runtime, &pending));
    }

    #[test]
    fn release_debt_waits_for_explicit_retry_after_queue_capacity_failure() {
        let mut mailbox = mailbox();
        let mut runtime = RuntimeReconcilerState::default();
        runtime.service_release_debt.observe_preference(false);
        mailbox.observe_release(&mut runtime, ReleaseObservation::Owed, false);
        assert!(
            mailbox.pending.is_empty(),
            "local startup must leave the daemon running"
        );
        runtime.service_release_debt.observe_preference(true);
        runtime.service_release_debt.observe_preference(false);
        for _ in 0..MAX_PENDING {
            assert!(mailbox.push_background(Command::Reconcile));
        }
        mailbox.observe_release(&mut runtime, ReleaseObservation::Owed, false);
        assert_eq!(mailbox.pending.len(), MAX_PENDING);
        assert!(
            runtime
                .service_release_debt
                .maintenance()
                .unwrap()
                .contains("queue is full")
        );
        mailbox.pending.clear();
        mailbox.observe_release(&mut runtime, ReleaseObservation::Owed, false);
        assert!(mailbox.pending.is_empty());
        mailbox.observe_release(&mut runtime, ReleaseObservation::Owed, true);
        assert!(matches!(
            &mailbox.pending.front().unwrap().command,
            Command::MaintainServiceRelease
        ));
        mailbox.observe_release(&mut runtime, ReleaseObservation::Owed, true);
        assert_eq!(mailbox.pending.len(), 1);
    }

    #[test]
    fn deferred_retry_retains_exact_target_and_operation_identity() {
        let mut mailbox = mailbox();
        assert!(mailbox.push_deferred_retry("digest-a".into()));
        let request = mailbox.pending.pop_front().unwrap();
        assert!(
            matches!(&request.command, Command::RetryDeferredProfiles { digest } if digest == "digest-a")
        );
        let dispatch = prepare_round(&request, false);
        assert_eq!(dispatch.plan.id, request.response.id);
        assert_eq!(dispatch.plan.deferred_retry.as_deref(), Some("digest-a"));
        assert_eq!(dispatch.trigger, Trigger::Tick);
        assert!(dispatch.plan.reconciled);
        assert!(!dispatch.plan.service_mutation);
    }

    #[test]
    fn stopped_and_source_only_commands_do_not_claim_runtime_reconciliation() {
        let shutdown = prepare_round(&request(Command::Shutdown), false);
        assert!(shutdown.plan.shutdown);
        assert!(!shutdown.plan.reconciled);
        let stop = prepare_round(&request(Command::StopCore), false);
        assert!(!stop.plan.reconciled);
        let source = request(Command::CacheStartupUnsettled {
            operation_id: chimera_core_manager::OperationId::generate(),
            reason: "owner unknown".into(),
        });
        assert_eq!(request_kind(&source.command), RequestKind::SourceOnly);
        let dispatch = prepare_round(&source, false);
        assert!(!dispatch.plan.reconciled);
        assert!(!dispatch.plan.service_mutation);
    }
}
