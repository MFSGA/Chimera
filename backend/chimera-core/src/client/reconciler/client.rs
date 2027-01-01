//! Shared mailbox protocol and actor client state for the single reconciler.
#[cfg(any(test, feature = "test-support"))]
use super::committed::SourceVersions;
use super::{
    checked::CheckedRuntimeCandidate,
    committed::SourceDomain,
    mailbox::{CoreLifecycleStatus, Request, Response},
    startup_policy::StartupReport,
    status::ReconcilerStatus,
    worker::{CALL_WAIT, WorkerCompletion},
};
use crate::{
    actor_v2::service_status::ServiceHostStatus,
    client::{
        app_lifecycle::CompletedLifecycleOperation,
        core_lifecycle::{
            command::Command,
            ports::{CoreLifecyclePort, PreparedRuntime, ServiceLifecyclePort},
            status::CoreStatusSnapshot,
        },
    },
};
use chimera_contracts::runtime_error::RuntimeError;
use ractor::{ActorRef, RpcReplyPort, rpc::CallResult};
use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

pub enum Message<W, P> {
    /// Pinned ref RuntimeReconciler::Message::Checked, kept in the existing
    /// single CoreLifecycle mailbox until its prepared-apply path is ported.
    Checked {
        // A fresh ownership plan needs admission but must leave no
        // transferable proposal for the previous owner.
        checked: Option<CheckedRuntimeCandidate>,
        reply: RpcReplyPort<Result<(), Arc<chimera_contracts::runtime_error::RuntimeError>>>,
    },
    /// A checked candidate was never persisted; revoke its domain before
    /// the next durable SourceCommitted can consume stale uncommitted bytes.
    AbortChecked {
        domain: SourceDomain,
        request: Option<String>,
    },
    /// Install the single production ref CandidateCheck on the existing
    /// lifecycle workflow before any Application source mutation can run.
    InstallCandidateGate {
        gate: Arc<crate::client::reconciler::check::CandidateCheck>,
        reply: RpcReplyPort<anyhow::Result<()>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    ConnectApplicationWorkflow {
        workflow: W,
        reply: RpcReplyPort<anyhow::Result<()>>,
        registered: Option<tokio::sync::oneshot::Sender<()>>,
    },
    Request(Request<Command<P>>),
    Completed {
        completion: WorkerCompletion<W>,
    },
    #[cfg(any(test, feature = "test-support"))]
    ProbeService {
        reply: RpcReplyPort<anyhow::Result<ServiceHostStatus>>,
    },
    #[cfg(feature = "test-support")]
    ObserveService {
        info: chimera_ipc::types::StatusInfo<'static>,
    },
    ServiceReadiness,
    #[cfg(feature = "test-support")]
    ServiceProbeFailed,
    ServiceRecoveryTick,
    #[cfg(any(test, feature = "test-support"))]
    ServiceRecoveryLeaseFailed,
    RecoverCore,
    /// Ref RuntimeGate::committed: observe the durable source version.
    /// Profiles requests run a latest-target reconciliation here, while
    /// already-applied legacy domains may only record their source version.
    SourceCommitted {
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        reconcile_requested: bool,
        /// The caller already observed a ref Service generation / owner that
        /// requires Startup recovery. Retain the durable runtime intent while
        /// that single owner is being re-established.
        startup_recovery_required: bool,
    },
    /// Ref RuntimeGate::committed for an already Checked product. Unlike the
    /// old SourceCommitted route, this must NEVER schedule an independent
    /// legacy build for a candidate it successfully consumes.
    CheckedSourceCommitted {
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        request: Option<String>,
    },
    RuntimeDirty,
    DirtyTick,
    /// A committed checked value can only be dispatched from the sole Owner
    /// mailbox after observing the matching source version. Not connected to
    /// the production Source Gate until the authoritative latest-target read
    /// is also integrated.
    ApplyCheckedCommitted {
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        target: String,
        authority: Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>,
        reply: RpcReplyPort<anyhow::Result<()>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    ReadSourceVersionsForTest {
        reply: RpcReplyPort<SourceVersions>,
    },
    #[cfg(any(test, feature = "test-support"))]
    ReadCheckedForTest {
        reply: RpcReplyPort<Option<(Option<String>, String, Vec<u8>)>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    ReadAppliedSelectionForTest {
        reply: RpcReplyPort<Option<crate::client::reconciler::committed::Selection>>,
    },
    StartupRecoveryFinished {
        succeeded: bool,
    },
    StartupRetryDue {
        identity: String,
    },
    #[cfg(any(test, feature = "test-support"))]
    StartupRetryLeaseFailed {
        identity: String,
        reason: String,
        observer: Option<tokio::sync::oneshot::Sender<()>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    ArmStartupRetryLeaseFailureObserver {
        observer: tokio::sync::oneshot::Sender<()>,
        reply: RpcReplyPort<anyhow::Result<()>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    ReadStartupRetryScheduleForTest {
        reply: RpcReplyPort<Option<(String, tokio::time::Instant)>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    SeedUnresolvedApplicationAttemptForTest {
        reply: RpcReplyPort<anyhow::Result<chimera_core_manager::OperationId>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    SeedUnresolvedSourceDecisionForTest {
        decision: crate::state::DecisionHandle,
        reply: RpcReplyPort<anyhow::Result<chimera_core_manager::OperationId>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    SeedUnresolvedAttemptWithDeferredRetryForTest {
        decision: crate::state::DecisionHandle,
        reply: RpcReplyPort<anyhow::Result<(chimera_core_manager::OperationId, String)>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    SeedUnresolvedCommittedTargetForTest {
        decision: crate::state::DecisionHandle,
        reply: RpcReplyPort<anyhow::Result<chimera_core_manager::OperationId>>,
    },
    #[cfg(any(test, feature = "test-support"))]
    ReadApplicationRecoveryStateForTest {
        reply: RpcReplyPort<(
            Option<(chimera_core_manager::OperationId, bool)>,
            Option<(String, tokio::time::Instant)>,
            Option<(u8, u32)>,
        )>,
    },
    DeferredRetry {
        digest: String,
    },
    ReadStartupReport {
        reply: RpcReplyPort<Option<StartupReport>>,
    },
}

pub struct ActorClient<W, P> {
    pub handoff: Arc<tokio::sync::RwLock<()>>,
    pub actor_ref: ActorRef<Message<W, P>>,
    pub status: tokio::sync::watch::Receiver<CoreLifecycleStatus>,
    pub reconciler: tokio::sync::watch::Receiver<ReconcilerStatus>,
    #[cfg(any(test, feature = "test-support"))]
    pub service_status: Option<tokio::sync::watch::Receiver<ServiceHostStatus>>,
    pub service: Arc<dyn ServiceLifecyclePort>,
    pub core: Arc<dyn CoreLifecyclePort>,
    pub ports: Option<Arc<crate::client::ports::SessionPortResolver>>,
    pub ownership: crate::client::core_lifecycle::SharedOwnership,
    pub service_failed_generation: tokio::sync::watch::Receiver<Option<u64>>,
    pub startup_recovery_pending: Arc<AtomicBool>,
    /// The source verifier comes only from the composition root's
    /// committed Application, Clash and Profiles snapshots plus files.
    pub source_authority:
        Option<Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>>,
}

/// Ref-style spawn dependency bundle. The desktop supplies the composed
/// workflow and ownership evidence; the shared actor creates its own handle,
/// watches and recovery tasks.
pub struct SpawnArgs<'a, W> {
    pub workflow: W,
    pub host: super::actor_state::HostHooks,
    #[cfg(any(test, feature = "test-support"))]
    pub service_status: Option<crate::actor_v2::service_status::ServiceHostWatch>,
    pub shutdown: tokio_util::sync::CancellationToken,
    pub tasks: &'a tokio_util::task::TaskTracker,
    pub observe_service: bool,
}

impl<W: super::actor_state::MailboxWorkflow<P>, P: Send + 'static> ActorClient<W, P> {
    pub async fn spawn(
        args: SpawnArgs<'_, W>,
        project_service: impl Fn(
            &crate::actor_v2::service_router::ServiceHostStatus,
        ) -> ServiceHostStatus
        + Send
        + 'static,
    ) -> anyhow::Result<Self> {
        use ractor::Actor;
        let SpawnArgs {
            workflow,
            host,
            #[cfg(any(test, feature = "test-support"))]
            service_status,
            shutdown,
            tasks,
            observe_service,
        } = args;
        let lifecycle = workflow.lifecycle().as_ref();
        let handoff = lifecycle.handoff.clone();
        let application = lifecycle.application.clone();
        let core = lifecycle.core.clone();
        let service = lifecycle.service.clone();
        let source_authority = lifecycle.source_authority.clone();
        let ownership = lifecycle.ownership();
        let service_failed_generation = lifecycle.service_failures();
        let ports = lifecycle.ports.clone();
        let recovery_notify = lifecycle
            .runtime_host
            .as_ref()
            .map(|host| host.recovery_notify());
        #[cfg(any(test, feature = "test-support"))]
        let recovery_notify = recovery_notify.or_else(|| core.recovery_notify());
        let service_actor_updates = observe_service
            .then(|| service.actor_status_updates())
            .flatten();
        #[cfg(any(test, feature = "test-support"))]
        let service_status_rx = service_status.as_ref().map(|watch| watch.subscribe());
        #[cfg(not(any(test, feature = "test-support")))]
        let has_service = service_actor_updates.is_some();
        #[cfg(any(test, feature = "test-support"))]
        let has_service = service_actor_updates.is_some() || service_status_rx.is_some();
        anyhow::ensure!(
            !observe_service || has_service,
            "Service readiness observer has no status source"
        );
        let ownership_signal = ownership.clone();
        let startup_recovery_pending = Arc::new(AtomicBool::new(false));
        let (status_tx, status) = tokio::sync::watch::channel(CoreLifecycleStatus::default());
        let (reconciler_tx, reconciler) = tokio::sync::watch::channel(ReconcilerStatus::default());
        let (actor_ref, _handle) = Actor::spawn(
            None,
            super::actor::RuntimeReconcilerActor::<W, P>::new(),
            super::actor::RuntimeReconcilerArgs {
                application: application.clone(),
                schedule_ticks: observe_service,
                closing_token: shutdown.child_token(),
                intent_store: Arc::new(
                    crate::client::core_run_intent::ApplicationCoreRunIntentStore::new(application),
                ),
                reconciler: reconciler_tx,
                workflow,
                host,
                status: status_tx,
                #[cfg(any(test, feature = "test-support"))]
                service_status,
                service: service.clone(),
                source_authority: source_authority.clone(),
                ownership: ownership.clone(),
                startup_recovery_pending: startup_recovery_pending.clone(),
            },
        )
        .await?;
        if let Some(recovery_notify) = recovery_notify {
            let recovery_actor = actor_ref.clone();
            let recovery_shutdown = shutdown.child_token();
            tasks.spawn(async move {
                loop {
                    tokio::select! {
                        _ = recovery_shutdown.cancelled() => break,
                        _ = recovery_notify.notified() => {
                            if recovery_actor.cast(Message::RecoverCore).is_err() {
                                break;
                            }
                        }
                    }
                }
            });
        }
        let service_followup_actor = actor_ref.clone();
        let client = Self {
            handoff,
            actor_ref,
            status,
            reconciler,
            #[cfg(any(test, feature = "test-support"))]
            service_status: service_status_rx.clone(),
            service,
            core,
            ports,
            ownership,
            service_failed_generation,
            startup_recovery_pending,
            source_authority,
        };
        if observe_service {
            let recovery_client = client.clone();
            let recovery_shutdown = shutdown.child_token();
            tasks.spawn(super::service_observer::observe_service(
                service_actor_updates,
                #[cfg(any(test, feature = "test-support"))]
                service_status_rx,
                ownership_signal,
                recovery_shutdown,
                project_service,
                move || {
                    service_followup_actor
                        .cast(Message::ServiceReadiness)
                        .is_ok()
                },
                move || {
                    if recovery_client.startup_recovery_needed() {
                        recovery_client.request_startup_recovery();
                    }
                },
            ));
        }
        Ok(client)
    }
}

fn completed_from_startup_report(report: StartupReport) -> CompletedLifecycleOperation {
    let result = report
        .outcome
        .failure_reason()
        .map_or(Ok(()), |reason| Err(anyhow::anyhow!(reason.to_owned())));
    CompletedLifecycleOperation { result, report }
}

impl<W: Send + 'static, P: Send + 'static> ActorClient<W, P> {
    pub fn checked_inbox(&self) -> anyhow::Result<Arc<dyn super::check::CheckedCandidatePort>> {
        Ok(Arc::new(self.clone()))
    }

    pub async fn execute(&self, command: Command<P>) -> anyhow::Result<()> {
        self.submit_as(Self::operation_id(&command), command).await
    }
    pub async fn install_candidate_gate(
        &self,
        gate: Arc<crate::client::reconciler::check::CandidateCheck>,
    ) -> anyhow::Result<()> {
        let Self { actor_ref, .. } = self;

        match actor_ref
            .call(
                |reply| Message::InstallCandidateGate { gate, reply },
                Some(CALL_WAIT),
            )
            .await?
        {
            CallResult::Success(result) => result,
            CallResult::Timeout => anyhow::bail!("candidate gate installation timed out"),
            CallResult::SenderError => {
                anyhow::bail!("candidate gate installation reply dropped")
            }
        }
    }

    pub async fn execute_with_timeout(
        &self,
        command: Command<P>,
        timeout: Duration,
    ) -> anyhow::Result<()> {
        self.call_with_timeout(Self::operation_id(&command), command, Some(timeout))
            .await
    }

    fn operation_id(command: &Command<P>) -> chimera_core_manager::OperationId {
        match command {
            Command::StartupReconcile { operation_id, .. }
            | Command::RecoverStartup { operation_id, .. }
            | Command::RetryStartup { operation_id, .. }
            | Command::FollowService { operation_id, .. } => *operation_id,
            _ => chimera_core_manager::OperationId::generate(),
        }
    }

    // The compatibility mailbox replies once the operation finishes. An
    // explicit RPC also needs the observed outcome for that very operation.
    pub(super) async fn execute_core_intent(
        &self,
        id: chimera_core_manager::OperationId,
        intent: super::plan::RunIntent,
    ) -> anyhow::Result<()> {
        let (command, expected) = match intent {
            super::plan::RunIntent::Running => (Command::StartCore, "Converged"),
            super::plan::RunIntent::Stopped => (Command::StopCore, "Inactive"),
        };
        self.submit_as(id, command).await?;
        let status = self.reconciler_status();
        let Some(record) = status.recent.iter().find(|round| round.operation_id == id) else {
            anyhow::bail!("core lifecycle operation {id} has no terminal observation")
        };
        if let Some(cause) = &record.cause {
            return Err(anyhow::Error::new(cause.clone()));
        }
        anyhow::ensure!(
            record.conclusion == expected,
            "core lifecycle operation {id} did not reach {expected}"
        );
        Ok(())
    }

    pub(super) async fn submit_as(
        &self,
        id: chimera_core_manager::OperationId,
        command: Command<P>,
    ) -> anyhow::Result<()> {
        self.call_with_timeout(id, command, None).await
    }
    async fn call_with_timeout(
        &self,
        id: chimera_core_manager::OperationId,
        command: Command<P>,
        timeout: Option<Duration>,
    ) -> anyhow::Result<()> {
        self.request(id, command, timeout).await?
    }

    async fn request(
        &self,
        id: chimera_core_manager::OperationId,
        command: Command<P>,
        timeout: Option<Duration>,
    ) -> anyhow::Result<anyhow::Result<()>> {
        let Self { actor_ref, .. } = self;
        match actor_ref
            .call(
                |reply| {
                    Message::Request(Request {
                        command,
                        response: Response {
                            id,
                            reply: Some(reply),
                        },
                        deferred_retry: None,
                    })
                },
                timeout,
            )
            .await
        {
            Ok(CallResult::Success(result)) => Ok(result),
            Ok(CallResult::Timeout) => anyhow::bail!(
                "core lifecycle operation {id} timed out; it may still be queued or running; inspect get_core_lifecycle_status before retrying"
            ),
            Err(ractor::MessagingErr::SendErr(Message::Request(Request { command, .. }))) => {
                let error = chimera_contracts::runtime_error::RuntimeError::ShuttingDown;
                if let Command::ReplaceCoreBinary(artifact, _) = command {
                    super::worker::finish_binary_progress(
                        artifact.progress.as_ref(),
                        Some(&error.to_string()),
                    );
                }
                Err(error.into())
            }
            _ => Err(
                chimera_contracts::runtime_error::RuntimeError::OwnerUnresponsive {
                    operation_id: id.to_string(),
                }
                .into(),
            ),
        }
    }

    pub async fn cached_startup_report(&self) -> anyhow::Result<Option<StartupReport>> {
        let Self { actor_ref, .. } = self;

        match actor_ref
            .call(
                |reply| Message::ReadStartupReport { reply },
                Some(CALL_WAIT),
            )
            .await?
        {
            CallResult::Success(report) => Ok(report),
            CallResult::Timeout => anyhow::bail!("startup report query timed out"),
            CallResult::SenderError => {
                anyhow::bail!("startup report query reply was dropped")
            }
        }
    }

    pub async fn startup_reconcile_with_timeout(
        &self,
        timeout: Option<Duration>,
    ) -> anyhow::Result<CompletedLifecycleOperation> {
        self.startup_as(chimera_core_manager::OperationId::generate(), timeout)
            .await
    }

    async fn cache_unsettled_report(
        &self,
        operation_id: chimera_core_manager::OperationId,
        reason: String,
        timeout: Option<Duration>,
    ) -> anyhow::Result<StartupReport> {
        // The worker records the failure and returns it as the inner result.
        // Transport failures still propagate without claiming a cached report.
        let result = self
            .request(
                chimera_core_manager::OperationId::generate(),
                Command::CacheStartupUnsettled {
                    operation_id,
                    reason,
                },
                timeout,
            )
            .await?;
        self.cached_startup_report().await?.ok_or_else(|| {
            result
                .err()
                .unwrap_or_else(|| anyhow::anyhow!("startup failure report was not cached"))
        })
    }

    pub(super) async fn startup_as(
        &self,
        id: chimera_core_manager::OperationId,
        timeout: Option<Duration>,
    ) -> anyhow::Result<CompletedLifecycleOperation> {
        if let Some(report) = self.cached_startup_report().await? {
            return Ok(completed_from_startup_report(report));
        }
        let operation_id = id;
        #[cfg(any(test, feature = "test-support"))]
        let transition = match self.service.fixture_transition(false).await {
            Ok(transition) => transition,
            Err(error) => {
                let reason = format!("could not acquire the Service transition lease: {error:#}");
                return self
                    .cache_unsettled_report(operation_id, reason, timeout)
                    .await
                    .map(completed_from_startup_report);
            }
        };
        #[cfg(any(test, feature = "test-support"))]
        if let Some(report) = self.cached_startup_report().await? {
            return Ok(completed_from_startup_report(report));
        }
        let result = self
            .request(
                id,
                Command::StartupReconcile {
                    operation_id,
                    #[cfg(any(test, feature = "test-support"))]
                    transition,
                },
                timeout,
            )
            .await?;
        let report = match self.cached_startup_report().await? {
            Some(report) => report,
            None => {
                let reason = result
                    .as_ref()
                    .err()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "startup lifecycle completed without a report".into());
                return self
                    .cache_unsettled_report(operation_id, reason, Some(CALL_WAIT))
                    .await
                    .map(completed_from_startup_report);
            }
        };
        Ok(CompletedLifecycleOperation { result, report })
    }

    pub fn startup_recovery_needed(&self) -> bool {
        let Self {
            ownership,
            service_failed_generation,
            #[cfg(any(test, feature = "test-support"))]
            service_status,
            service,
            core,
            ..
        } = self;
        super::service_observer::startup_recovery_needed(
            core.as_ref(),
            service.as_ref(),
            ownership,
            *service_failed_generation.borrow(),
            #[cfg(any(test, feature = "test-support"))]
            service_status.as_ref(),
        )
    }

    pub fn runtime_preparation_session(
        &self,
    ) -> Option<crate::client::ports::RuntimePreparationSession> {
        Some(crate::client::ports::RuntimePreparationSession {
            ports: self.ports.clone()?,
        })
    }

    pub fn snapshot_store(&self) -> Option<crate::client::runtime::RuntimeSnapshotStore> {
        Some(self.ports.as_ref()?.runtime())
    }

    pub fn runtime(&self) -> crate::client::runtime::RuntimeLifecycleState {
        self.snapshot_store()
            .map(|store| store.read())
            .unwrap_or_default()
    }

    pub fn status(&self) -> CoreLifecycleStatus {
        self.status.borrow().clone()
    }

    pub fn reconciler_status(&self) -> ReconcilerStatus {
        let Self { reconciler, .. } = self;
        reconciler.borrow().clone()
    }

    pub async fn checked_candidate_inner(
        &self,
        domain: SourceDomain,
        prepared: PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
        request: Option<String>,
        interrupt_mode: bool,
    ) -> Result<(), Arc<chimera_contracts::runtime_error::RuntimeError>> {
        self.admit_checked_inner(Some(CheckedRuntimeCandidate {
            domain,
            request,
            interrupt_mode,
            prepared,
            core_spec,
        }))
        .await
    }

    pub(super) async fn admit_checked_inner(
        &self,
        checked: Option<CheckedRuntimeCandidate>,
    ) -> Result<(), Arc<RuntimeError>> {
        let Self { actor_ref, .. } = self;

        let operation_id = chimera_core_manager::OperationId::generate();
        match actor_ref
            .call(|reply| Message::Checked { checked, reply }, None)
            .await
        {
            Ok(CallResult::Success(result)) => result,
            // The message never entered the Actor, so no candidate
            // could have been accepted.
            Err(ractor::MessagingErr::SendErr(Message::Checked { .. })) => {
                Err(Arc::new(RuntimeError::ShuttingDown))
            }
            // A delivered request without an ACK may have been
            // accepted. Do not turn an uncertain ownership outcome
            // into a definitely closed owner.
            _ => Err(Arc::new(RuntimeError::OwnerUnresponsive {
                operation_id: operation_id.to_string(),
            })),
        }
    }

    pub fn abort_checked_inner(&self, domain: SourceDomain, request: Option<String>) {
        let Self { actor_ref, .. } = self;

        if actor_ref
            .cast(Message::AbortChecked { domain, request })
            .is_err()
        {
            tracing::debug!(?domain, "checked abort skipped: Core owner is unavailable");
        }
    }

    pub fn checked_source_committed_inner(
        &self,
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        request: Option<String>,
    ) {
        let Self { actor_ref, .. } = self;

        if actor_ref
            .cast(Message::CheckedSourceCommitted {
                domain,
                version,
                request,
            })
            .is_err()
        {
            tracing::warn!(
                ?domain,
                %version,
                "checked source notice could not reach Core owner"
            );
        }
    }

    pub fn service_status(&self) -> ServiceHostStatus {
        let status = self.service.actor_status();
        #[cfg(any(test, feature = "test-support"))]
        let status = status.or_else(|| self.service_status.as_ref().map(|rx| rx.borrow().clone()));
        status.unwrap_or_else(ServiceHostStatus::probing)
    }

    pub async fn recover_startup(&self) -> anyhow::Result<()> {
        self.recover_startup_as(chimera_core_manager::OperationId::generate())
            .await
    }

    pub(super) async fn recover_startup_as(
        &self,
        operation_id: chimera_core_manager::OperationId,
    ) -> anyhow::Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        let Self { service, .. } = self;

        #[cfg(any(test, feature = "test-support"))]
        let transition = service.fixture_transition(false).await?;
        self.execute(Command::RecoverStartup {
            operation_id,
            #[cfg(any(test, feature = "test-support"))]
            transition,
        })
        .await
    }

    pub async fn core_status(&self) -> anyhow::Result<CoreStatusSnapshot> {
        let Self { core, .. } = self;
        core.status().await
    }

    pub async fn submit_checked_with_authority(
        &self,
        domain: SourceDomain,
        version: u64,
        target: String,
        authority: Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>,
    ) -> anyhow::Result<()> {
        let actor_ref = &self.actor_ref;
        match actor_ref
            .call(
                |reply| Message::ApplyCheckedCommitted {
                    domain,
                    version: chimera_state_engine::Version::new(version),
                    target,
                    authority,
                    reply,
                },
                Some(CALL_WAIT),
            )
            .await?
        {
            CallResult::Success(result) => result,
            CallResult::Timeout => anyhow::bail!("checked runtime apply outcome is unknown"),
            CallResult::SenderError => {
                anyhow::bail!("checked runtime apply reply was dropped; outcome unknown")
            }
        }
    }

    pub fn subscribe_reconciler(&self) -> tokio::sync::watch::Receiver<ReconcilerStatus> {
        self.reconciler.clone()
    }

    pub async fn settled(&self, domain: SourceDomain, version: u64) -> ReconcilerStatus {
        super::status::settled(self.subscribe_reconciler(), domain, version).await
    }

    pub async fn apply_checked_committed(
        &self,
        domain: SourceDomain,
        version: u64,
        target: String,
    ) -> anyhow::Result<()> {
        let authority = self
            .source_authority
            .clone()
            .ok_or_else(|| anyhow::anyhow!("authoritative source verification is not connected"))?;
        self.submit_checked_with_authority(domain, version, target, authority)
            .await
    }

    /// Preserve the Service-generation fence before notifying durable source
    /// commits. Source publication does not prove an established Core owner.
    pub fn source_committed(
        &self,
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        reconcile_requested: bool,
    ) {
        let recover_startup = reconcile_requested && self.startup_recovery_needed();
        if recover_startup {
            self.request_startup_recovery();
        }
        if self
            .actor_ref
            .cast(Message::SourceCommitted {
                domain,
                version,
                reconcile_requested,
                startup_recovery_required: recover_startup,
            })
            .is_err()
        {
            tracing::warn!(
                ?domain,
                %version,
                "failed to notify lifecycle of source commit"
            );
        }
    }

    pub fn request_runtime_rebuild(&self) {
        // A withdrawn ownership proof can also mean a latched worker panic.
        // Let the mailbox distinguish that case from recoverable startup.
        if !self.ownership.needs_recovery() && self.startup_recovery_needed() {
            self.request_startup_recovery();
            return;
        }
        if self.actor_ref.cast(Message::RuntimeDirty).is_err() {
            tracing::warn!("failed to enqueue background runtime rebuild");
        }
    }

    pub fn request_startup_recovery(&self) {
        let client = self.clone();
        super::worker::schedule_startup_recovery(
            self.actor_ref.clone(),
            #[cfg(any(test, feature = "test-support"))]
            self.service.clone(),
            self.startup_recovery_pending.clone(),
            move || client.startup_recovery_needed(),
            Message::Request,
            |succeeded| Message::StartupRecoveryFinished { succeeded },
        );
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn request_service_endpoint_down_if(
        &self,
        still_current: impl Fn() -> bool + Send + 'static,
    ) {
        super::worker::request_service_endpoint_down_if(
            self.actor_ref.clone(),
            self.service.clone(),
            still_current,
            |lease| Command::ServiceEndpointDown(Some(lease)),
            Message::Request,
        )
        .await;
    }

    /// The native ServiceActor is still the sole production status publisher.
    #[cfg(feature = "test-support")]
    pub fn observe_service_status(&self, info: chimera_ipc::types::StatusInfo<'static>) {
        if self.service.actor_status().is_none()
            && self
                .actor_ref
                .cast(Message::ObserveService { info })
                .is_err()
        {
            tracing::debug!("failed to publish legacy service status observation");
        }
    }

    #[cfg(feature = "test-support")]
    pub fn observe_service_probe_failure(&self) {
        if self.service.actor_status().is_none()
            && self.actor_ref.cast(Message::ServiceProbeFailed).is_err()
        {
            tracing::debug!("failed to publish legacy service probe failure");
        }
    }

    pub async fn execute_service_command(
        &self,
        operation: crate::client::core_lifecycle::ServiceOperation,
    ) -> anyhow::Result<()> {
        self.service_as(chimera_core_manager::OperationId::generate(), operation)
            .await
    }
    pub(super) async fn service_as(
        &self,
        id: chimera_core_manager::OperationId,
        operation: crate::client::core_lifecycle::ServiceOperation,
    ) -> anyhow::Result<()> {
        let _lease = self
            .handoff
            .clone()
            .try_read_owned()
            .map_err(|_| chimera_contracts::core_compat::BlockReason::Busy)?;
        #[cfg(any(test, feature = "test-support"))]
        let transition = self.service.fixture_transition(false).await?;
        self.submit_as(
            id,
            Command::Service {
                _lease: Arc::new(_lease),
                operation,
                #[cfg(any(test, feature = "test-support"))]
                transition,
            },
        )
        .await
    }

    pub async fn interrupt_connections(
        &self,
    ) -> anyhow::Result<Option<chimera_contracts::runtime::Degradation>> {
        self.interrupt_as(chimera_core_manager::OperationId::generate())
            .await
    }
    pub(super) async fn interrupt_as(
        &self,
        id: chimera_core_manager::OperationId,
    ) -> anyhow::Result<Option<chimera_contracts::runtime::Degradation>> {
        let (reply, settled) = tokio::sync::oneshot::channel();
        self.submit_as(id, Command::InterruptConnections { reply })
            .await?;
        settled
            .await
            .map_err(|_| anyhow::anyhow!("connection interruption result was not delivered"))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn patch_application_config(
        &self,
        patch: chimera_config::application::ChimeraAppConfigPatch,
    ) -> anyhow::Result<crate::client::core_lifecycle::command::ApplicationPatchResult> {
        let (degradations, settled) = tokio::sync::oneshot::channel();
        self.execute(Command::PatchApplicationConfig {
            patch,
            service_connected: false,
            degradations,
            runtime_converged: Arc::new(AtomicBool::new(true)),
        })
        .await?;
        settled
            .await
            .map_err(|_| anyhow::anyhow!("application runtime result was not delivered"))
    }
}

#[cfg(not(feature = "test-support"))]
impl super::composition::NativeReconcilerClient {
    pub fn shared_handle(&self) -> Arc<super::facade::Handle> {
        Arc::new(self.clone())
    }
}
#[cfg(feature = "test-support")]
#[cfg(not(any(target_os = "android", target_os = "ios")))]
type NativeProxyHandle = crate::client::system_proxy::SystemProxyClient;
#[cfg(feature = "test-support")]
#[cfg(any(target_os = "android", target_os = "ios"))]
type NativeProxyHandle = ();

#[cfg(feature = "test-support")]
impl<W: Send + 'static> ActorClient<W, NativeProxyHandle> {
    pub fn shared_handle(&self) -> Arc<dyn super::facade::RuntimeReconciler> {
        Arc::new(self.clone())
    }
}

impl<W: Send + 'static, P: Send + 'static> Clone for ActorClient<W, P> {
    fn clone(&self) -> Self {
        Self {
            handoff: self.handoff.clone(),
            actor_ref: self.actor_ref.clone(),
            status: self.status.clone(),
            reconciler: self.reconciler.clone(),
            #[cfg(any(test, feature = "test-support"))]
            service_status: self.service_status.clone(),
            service: self.service.clone(),
            core: self.core.clone(),
            ports: self.ports.clone(),
            ownership: self.ownership.clone(),
            service_failed_generation: self.service_failed_generation.clone(),
            startup_recovery_pending: self.startup_recovery_pending.clone(),
            source_authority: self.source_authority.clone(),
        }
    }
}
