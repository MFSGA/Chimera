//! The sole RuntimeReconciler mailbox's state and execution methods.
use super::{
    client::Message,
    committed::SourceDomain,
    dispatch::{RoundAdmission, request_kind},
    mailbox::{AdmissionFailure, DIRTY_WINDOW, Mailbox, MailboxTimers, Request},
    source_dispatch::{SourceAction, SourceDispatch, SourceDispatchFacts},
    status::ReconcilerStatus,
    worker::{WorkerWorkflow, schedule_startup_recovery},
    workflow::RuntimeReconcilerState,
    workflow_progress::WorkflowProgress,
};
#[cfg(any(test, feature = "test-support"))]
use crate::actor_v2::{
    service_policy::ServiceRestartPolicySnapshot,
    service_status::{ServiceHostStatus, ServiceHostWatch},
};
use crate::client::core_lifecycle::{command::Command, ports::ServiceLifecyclePort};
use ractor::{ActorRef, RpcReplyPort};
#[cfg(any(test, feature = "test-support"))]
use std::collections::VecDeque;
use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

/// Platform observations and legacy UI notice delivery. These are installed
/// once by the host, and remain available while the workflow is in flight.
#[derive(Clone, Copy)]
pub struct HostHooks {
    pub legacy_runtime_owned: fn(&chimera_ipc::types::StatusInfo<'_>) -> bool,
    pub checked_clash_notice: fn(Result<(), String>),
}

/// Host workflow adapter: borrow the original progress and lifecycle, and
/// delegate only the existing desktop ownership/legacy fixture operations.
#[async_trait::async_trait]
pub trait MailboxWorkflow<P: Send + 'static>:
    WorkerWorkflow<Command<P>> + Sized + Send + 'static
{
    type Lifecycle: AsRef<crate::client::core_lifecycle::CoreLifecycleWorkflow>
        + Send
        + Sync
        + 'static;
    fn lifecycle(&self) -> &Self::Lifecycle;
    fn progress(&self) -> &WorkflowProgress;
    fn progress_mut(&mut self) -> &mut WorkflowProgress;
    fn recovery_command_allowed(&self, command: &Command<P>) -> bool;
    fn reject_workflow_command(command: &mut Command<P>, error: &anyhow::Error);
    fn admit_workflow_command(&self, command: &Command<P>) -> anyhow::Result<()>;

    fn runtime_bound(&self, ports: Option<chimera_config::runtime::executor::ResolvedPortBindings>);
    // Production refuses fixture messages even when Cargo unifies test-support.
    async fn handle_test_message(
        _message: Message<Self, P>,
        _state: &mut RuntimeReconcilerMailbox<Self, P>,
    ) -> Result<bool, ractor::ActorProcessingErr> {
        Err(anyhow::anyhow!("test-only reconciler message in production").into())
    }
    fn restore_pending_connection(_state: &mut RuntimeReconcilerMailbox<Self, P>) {}
}

pub struct RuntimeReconcilerMailbox<W: Send + 'static, P: Send + 'static> {
    pub(in crate::client) intent_store: Arc<dyn super::ports::CoreRunIntentStore>,
    pub mailbox: Mailbox<Command<P>>,
    pub host: HostHooks,
    pub timers: MailboxTimers<Message<W, P>>,
    pub reconciler: tokio::sync::watch::Sender<ReconcilerStatus>,
    // A queued command can take the workflow before the startup caller
    // reads its reply. Share only the immutable, completed startup report.
    pub startup_report: Option<Arc<super::startup_policy::StartupReport>>,
    pub workflow: Option<W>,
    pub pending_mutation_connection: Option<(W, RpcReplyPort<anyhow::Result<()>>)>,
    #[cfg(any(test, feature = "test-support"))]
    pub pending_startup_retry_lease_failures: VecDeque<(String, String)>,
    #[cfg(any(test, feature = "test-support"))]
    pub startup_retry_lease_failure_observer: Option<tokio::sync::oneshot::Sender<()>>,
    #[cfg(any(test, feature = "test-support"))]
    pub service_status: Option<ServiceHostWatch>,
    pub service: Arc<dyn ServiceLifecyclePort>,
    pub runtime: RuntimeReconcilerState,
    pub source_authority:
        Option<Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>>,
    pub service_recovery_inflight: bool,
    pub startup_recovery_pending: Arc<AtomicBool>,
}

impl<W: MailboxWorkflow<P>, P: Send + 'static> RuntimeReconcilerMailbox<W, P> {
    pub fn source_dispatch_facts(&self) -> SourceDispatchFacts {
        SourceDispatchFacts {
            shutting_down: self.mailbox.shutting_down,
            uncertain: self.mailbox.uncertain,
            startup_owner_unproven: self.mailbox.owner_unproven(),
            owner_transition_pending: self.owner_transition_pending(),
            queue_full: self.mailbox.queue_full(),
            queued_checked: None,
            authority_available: self.source_authority.is_some(),
        }
    }

    pub fn apply_source_dispatch(
        &mut self,
        myself: &ActorRef<Message<W, P>>,
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        dispatch: SourceDispatch,
    ) {
        if dispatch.observe_source_only {
            self.reconciler.send_modify(|status| {
                status.observe_source_only(domain, *version);
                if self.runtime.run_intent == super::plan::RunIntent::Stopped {
                    status.record_inactive_source(domain, *version);
                }
            });
        }
        match dispatch.action {
            SourceAction::None => {}
            SourceAction::MarkDirty => self.mark_runtime_dirty(myself),
            SourceAction::RecoverStartup => self.request_startup_recovery(myself),
            SourceAction::ReplanAfterHandoff => {
                self.replan_retained_source_on_service_change(myself)
            }
            SourceAction::ApplyChecked(checked) => {
                // Source dispatch and enqueue are synchronous in the same
                // mailbox turn: the authority cannot disappear between them.
                let authority = self
                    .source_authority
                    .as_ref()
                    .expect("dispatch requires source authority")
                    .clone();
                self.mailbox
                    .enqueue_checked_source(checked, domain, version, authority, None);
            }
        }
        if let Some(degradation) = dispatch.degradation {
            self.reconciler
                .send_modify(|status| status.record_system_degradation(degradation));
            self.publish_maintenance();
        }
    }

    /// Ref ServiceActor is the sole production publisher of daemon phase,
    /// retry attempts, and readiness generation. The legacy watch is updated
    /// only for injected compatibility ports that have no actor owner.
    #[cfg(any(test, feature = "test-support"))]
    pub fn publishes_legacy_service_status(&self) -> bool {
        self.service_status.is_some() && self.service.actor_status().is_none()
    }

    #[cfg(feature = "test-support")]
    pub fn publish_service_status(&self, info: chimera_ipc::types::StatusInfo<'static>) {
        if let Some(watch) = &self.service_status
            && self.service.actor_status().is_none()
        {
            let runtime_owned = (self.host.legacy_runtime_owned)(&info);
            watch.observe_probe(info, runtime_owned, None);
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn publish_service_status_with_policy(
        &self,
        info: chimera_ipc::types::StatusInfo<'static>,
        policy: ServiceRestartPolicySnapshot,
    ) {
        if let Some(watch) = &self.service_status
            && self.service.actor_status().is_none()
        {
            let runtime_owned = (self.host.legacy_runtime_owned)(&info);
            watch.observe_probe(info, runtime_owned, Some(policy));
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn publish_service_probe_failure(&self) {
        if let Some(watch) = &self.service_status
            && self.service.actor_status().is_none()
        {
            watch.probe_failed();
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn refresh_service_status(&mut self) -> anyhow::Result<ServiceHostStatus> {
        if let Some(actor) = self.service.actor_status() {
            return Ok(actor);
        }
        let workflow = self
            .workflow
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("core lifecycle workflow is busy"))?;
        let policy = workflow.observe_worker().service_restart_policy;
        match workflow.probe_worker_service().await {
            Ok(info) => {
                let runtime_owned = (self.host.legacy_runtime_owned)(&info);
                Ok(self
                    .service_status
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("Service status unavailable"))?
                    .observe_probe(info, runtime_owned, Some(policy)))
            }
            Err(error) => {
                self.publish_service_probe_failure();
                Err(error)
            }
        }
    }

    pub fn mark_runtime_dirty(&mut self, myself: &ActorRef<Message<W, P>>) {
        if self
            .runtime
            .request_dirty_tick(self.mailbox.uncertain, self.mailbox.shutting_down)
        {
            self.timers
                .after(myself, DIRTY_WINDOW, || Message::DirtyTick);
        }
    }

    pub fn schedule_deferred_retry(
        &mut self,
        myself: &ActorRef<Message<W, P>>,
        digest: String,
        next_attempt: tokio::time::Instant,
    ) {
        if self.runtime.closing() {
            return;
        }
        self.timers
            .at(myself, next_attempt, move || Message::DeferredRetry {
                digest,
            });
    }

    pub fn reschedule_deferred_retry(
        &mut self,
        myself: &ActorRef<Message<W, P>>,
        digest: &str,
        delay: Duration,
    ) {
        if self.runtime.closing() {
            return;
        }
        let next_attempt = self.workflow.as_mut().and_then(|workflow| {
            workflow
                .progress_mut()
                .reschedule_deferred_retry(digest, delay)
        });
        if let Some(next_attempt) = next_attempt {
            self.schedule_deferred_retry(myself, digest.to_owned(), next_attempt);
        }
    }

    pub fn schedule_startup_retry(
        &mut self,
        myself: &ActorRef<Message<W, P>>,
        identity: String,
        next_attempt: tokio::time::Instant,
    ) {
        if self.runtime.closing() {
            return;
        }
        self.timers
            .at(myself, next_attempt, move || Message::StartupRetryDue {
                identity,
            });
    }

    pub fn request_startup_recovery(&self, myself: &ActorRef<Message<W, P>>) {
        if self.runtime.closing() {
            return;
        }
        let ownership = self.mailbox.ownership.clone();
        schedule_startup_recovery(
            myself.clone(),
            #[cfg(any(test, feature = "test-support"))]
            self.service.clone(),
            self.startup_recovery_pending.clone(),
            move || ownership.needs_recovery(),
            Message::Request,
            |succeeded| Message::StartupRecoveryFinished { succeeded },
        );
    }

    /// A handoff failure and a degraded Service endpoint are independent
    /// maintenance debts; keep both even when a Core round converged.
    pub fn publish_maintenance(&self) {
        super::dispatch::publish_maintenance(&self.runtime, &self.reconciler);
    }

    /// Shared S2 admission barrier. A startup recovery request may still be
    /// waiting for a reply from the CoreLifecycle mailbox. Startup
    /// and follow-up owner commands may also be queued behind another action.
    /// Neither a readiness event nor a source notification can infer an
    /// established owner before those transitions have settled.
    pub fn owner_transition_pending(&self) -> bool {
        self.mailbox
            .owner_transition_pending(&self.startup_recovery_pending)
    }

    /// Evaluate release debt after a proven runtime round or a Service
    /// observation. This never starts a second Core controller: the actual
    /// daemon stop is admitted as its own serialized lifecycle command.
    pub async fn schedule_service_release(&mut self, explicit_retry: bool) {
        if !self.runtime.service_release_debt.owed()
            || !self.mailbox.release_allowed(
                &self.runtime,
                &self.startup_recovery_pending,
                &self.reconciler.borrow().conclusion,
            )
        {
            return;
        }
        let Some(workflow) = self.workflow.as_ref() else {
            return;
        };
        let observation = workflow
            .lifecycle()
            .as_ref()
            .service_release_observation()
            .await;
        self.mailbox
            .observe_release(&mut self.runtime, observation, explicit_retry);
        self.publish_maintenance();
    }

    /// A Service readiness update can itself resolve a previously blocked
    /// S2 owner step (for example, the other daemon stopped externally). If
    /// no handoff is queued, ask the *existing* source planner to check
    /// the latest committed target again. Keep the continuation latched until
    /// a verified round succeeds. Unreadable or still-owned Service evidence
    /// is rejected by S2; this is not permission to start Core.
    pub fn replan_retained_source_on_service_change(&mut self, myself: &ActorRef<Message<W, P>>) {
        if !self.runtime.source_after_handoff
            || !self
                .mailbox
                .owner_followup_allowed(&self.runtime, &self.startup_recovery_pending)
        {
            return;
        }
        self.runtime.source_dirty = true;
        self.mark_runtime_dirty(myself);
    }

    /// DirtyTick may have fired during startup ownership verification. Keep its latest-target intent
    /// rather than dropping it or submitting Core early; a successful owner
    /// recovery or later independent Service evidence rearms one coalesced tick.
    pub fn rearm_deferred_dirty_after_owner(&mut self, myself: &ActorRef<Message<W, P>>) {
        if self.runtime.dirty
            && self
                .mailbox
                .owner_followup_allowed(&self.runtime, &self.startup_recovery_pending)
        {
            self.mark_runtime_dirty(myself);
        }
    }

    pub async fn follow_service(&mut self) {
        if self.runtime.closing() {
            return;
        }
        if super::dispatch::follow_service(
            &mut self.mailbox,
            &mut self.runtime,
            &self.startup_recovery_pending,
            self.workflow
                .as_ref()
                .map(|workflow| (workflow.progress(), workflow.lifecycle())),
            #[cfg(any(test, feature = "test-support"))]
            self.service.as_ref(),
        )
        .await
        {
            self.publish_maintenance();
        }
    }

    pub fn reject(&mut self, request: Request<Command<P>>, error: anyhow::Error) {
        let mut request = request;
        if matches!(&request.command, Command::ServiceEndpointDown(..)) {
            self.service_recovery_inflight = false;
        }
        W::reject_workflow_command(&mut request.command, &error);
        if let Command::ReplaceCoreBinary(artifact, _) = &request.command {
            let message = error.to_string();
            super::worker::finish_binary_progress(artifact.progress.as_ref(), Some(&message));
        }
        self.mailbox.settle(request.response, Err(error));
    }

    pub fn reject_pending(&mut self, myself: &ActorRef<Message<W, P>>) {
        if self.mailbox.uncertain && !self.mailbox.shutting_down {
            self.runtime.dirty = false;
        }
        let workflow = self.workflow.as_ref();
        let refused = self.mailbox.drain_refused(request_kind, |command| {
            workflow.is_none_or(|workflow| {
                !workflow.progress().has_unresolved_attempt()
                    || workflow.recovery_command_allowed(command)
                    || matches!(command, Command::Shutdown)
            })
        });
        for (request, reason) in refused {
            if matches!(
                reason,
                AdmissionFailure::StartupUnproven | AdmissionFailure::ApplicationRecovery
            ) {
                if let Some(digest) = request.deferred_retry.as_deref() {
                    self.reschedule_deferred_retry(myself, digest, Duration::from_secs(5));
                }
            }
            self.reject(request, anyhow::anyhow!(reason.message()));
        }
    }

    pub fn close(&mut self) {
        self.runtime.closing_token.cancel();
        self.runtime.sync_health_check(self.service.as_ref());
        self.timers.cancel();
        self.runtime.checked.clear();
        self.runtime.clear_dirty();
        for request in self.mailbox.close() {
            self.reject(
                request,
                anyhow::anyhow!(AdmissionFailure::Closing.message()),
            );
        }
        self.mailbox.publish();
    }

    pub fn push_background(&mut self, command: Command<P>) {
        self.mailbox.push_background(command);
    }

    pub fn drive(&mut self, myself: &ActorRef<Message<W, P>>) {
        if self.mailbox.active.is_some() {
            self.mailbox.publish();
            return;
        }
        self.reject_pending(myself);
        let Some(request) = self.mailbox.take_next(|| Command::Shutdown) else {
            self.mailbox.publish();
            return;
        };

        let storage_revision = match &request.command {
            Command::ScriptStorageCommitted { revision } => Some(*revision),
            _ => None,
        };
        let request = match self.mailbox.admit_round(&mut self.runtime, request) {
            RoundAdmission::Run(request) => request,
            RoundAdmission::Rejected(request, error) => {
                self.reject(request, error);
                self.drive(myself);
                return;
            }
            RoundAdmission::Skipped => {
                // Stopped intent settles a source without launching a worker.
                if let Some(revision) = storage_revision {
                    self.reconciler.send_modify(|status| {
                        status.seen.observe_script_storage(revision);
                    });
                }
                self.drive(myself);
                return;
            }
        };

        let Some(workflow) = self.workflow.take() else {
            tracing::error!("core lifecycle workflow missing without an active operation");
            self.reject(
                request,
                anyhow::anyhow!("core lifecycle workflow unavailable"),
            );
            self.mailbox.publish();
            return;
        };

        if let Err(error) = workflow.admit_workflow_command(&request.command) {
            self.workflow = Some(workflow);
            self.reject(request, error);
            self.mailbox.publish();
            return;
        }

        {
            let mut progress = workflow.lifecycle().as_ref().progress.lock();
            progress.run = Some(self.runtime.run_intent);
            progress.binary_restart = false;
        }
        #[cfg(any(test, feature = "test-support"))]
        let publish_legacy_service = self.publishes_legacy_service_status();
        #[cfg(any(test, feature = "test-support"))]
        let service_status = &self.service_status;
        let intent_store = self.intent_store.clone();
        let uncertain = self.mailbox.uncertain;
        self.mailbox.launch_round(
            myself,
            workflow,
            request,
            &self.runtime,
            &self.reconciler,
            #[cfg(any(test, feature = "test-support"))]
            publish_legacy_service,
            #[cfg(any(test, feature = "test-support"))]
            |phase| {
                if publish_legacy_service && let Some(watch) = service_status {
                    watch.publish_phase(phase);
                }
            },
            move |mut completion, trigger| async move {
                completion
                    .confirm_intent::<P>(trigger, uncertain, intent_store.as_ref())
                    .await;
                Message::Completed { completion }
            },
        );
    }
}
