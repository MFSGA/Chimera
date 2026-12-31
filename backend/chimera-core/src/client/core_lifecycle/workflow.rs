//! Ref lifecycle decisions shared by the desktop owner and Core adapters.
use crate::actor_v2::{endpoint::ExecutionHost, service_policy::ServicePhase};
use chimera_core_manager::CoreKind;

#[cfg(any(test, feature = "test-support"))]
use super::ports::FixtureTransition;
use super::ports::{BinaryInstaller, CoreLifecyclePort, ServiceLifecyclePort};
#[cfg(any(test, feature = "test-support"))]
use crate::actor_v2::service_status::ServiceHostStatus;
use crate::client::reconciler::{
    service_evidence::ServiceEvidence, state::RuntimeProgress, worker::WorkerTerminal,
};
use chimera_config::application::ChimeraAppConfig;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

pub struct CoreLifecycleWorkflow {
    pub application: crate::client::application::ApplicationClient,
    pub clash: crate::client::clash_config::ClashConfigClient,
    pub profiles: Option<crate::state::StateSnapshot<chimera_config::profile::Profiles>>,
    pub content_reader: Option<crate::state::mutation::ProfileContentReader>,
    /// Installed once by the production Client after the canonical Core
    /// session and Profiles gate have been assembled. Owned by the workflow,
    /// shared through its single handle.
    pub checked_gate: std::sync::OnceLock<Arc<crate::client::reconciler::check::CandidateCheck>>,
    /// Ref's applied selection and last target/host attempt share a single
    /// runtime-progress owner. Only the current Core worker may record them,
    /// and the Actor retains final Conclusion/source-version authority.
    pub progress: parking_lot::Mutex<RuntimeProgress>,
    /// The exact read-only source authority already used by Checked Apply.
    /// Ordinary startup/reconcile may adopt selection only when an active
    /// Core receipt and this authority agree on the full committed target.
    pub source_authority:
        Option<Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>>,
    pub core: Arc<dyn CoreLifecyclePort>,
    operations: Option<(
        Arc<crate::actor_v2::local_operations::LocalOperationRegistry>,
        Arc<AtomicBool>,
    )>,
    pub(in crate::client) runtime_host:
        Option<Arc<crate::actor_v2::local_runtime::LocalRuntimeHost>>,
    pub(super) router: Option<crate::actor_v2::CoreClient>,
    pub(in crate::client) shared_core: Option<super::ports::SharedCore>,
    pub(in crate::client) candidates: Option<crate::client::reconciler::apply::CandidateContext>,
    runtime: Option<RuntimeSnapshotStore>,
    pub(in crate::client) ports: Option<Arc<crate::client::ports::SessionPortResolver>>,
    pub installer: Arc<dyn BinaryInstaller>,
    pub service: Arc<dyn ServiceLifecyclePort>,
    startup_owner_unproven: Arc<AtomicBool>,
    service_failed: watch::Sender<Option<u64>>,
    #[cfg(any(test, feature = "test-support"))]
    pub service_status: Option<watch::Receiver<ServiceHostStatus>>,
    pub(in crate::client) handoff: Arc<tokio::sync::RwLock<()>>,
    pub recovery: parking_lot::Mutex<ServiceRecovery>,
    pub closing: CancellationToken,
    pub(in crate::client) profiles_dir:
        Arc<dyn Fn() -> anyhow::Result<std::path::PathBuf> + Send + Sync>,
    pub(in crate::client) allow_legacy_fixture: bool,
}

use super::ServiceOperation;

use crate::client::runtime::{
    CandidateFile, RuntimeApplyReceipt, RuntimeSnapshot, RuntimeSnapshotStore,
};
/// A terminal Core command may have restored its old revision, or its reply
/// may have become unobservable. Neither case is an AppliedCandidate.
#[derive(Debug, Clone)]
pub enum RuntimeSubmission {
    Applied(super::ports::PreparedCoreSettlement),
    RolledBack(chimera_ipc::api::core::v2::ReconcileOutcomeInfo),
    Unknown(chimera_core_manager::CoreError),
    NotSubmitted(chimera_core_manager::CoreError),
    Unchanged(chimera_core_manager::CoreError),
}

impl RuntimeSubmission {
    /// Only attach a report if the same host and controller still confirm this
    /// submission. Effective configuration is optional diagnostic evidence.
    pub async fn observe_applied(
        mut self,
        router: &crate::actor_v2::CoreClient,
        owner: (ExecutionHost, u64),
        runtime: &RuntimeSnapshotStore,
    ) -> Self {
        let Self::Applied(settlement) = &mut self else {
            return self;
        };
        if let (Some(receipt), Some(outcome)) = (&settlement.confirmed, &settlement.outcome)
            && let Ok(status) = router.refresh_status().await
            && status.host == owner.0
            && status.generation == owner.1
            && receipt.confirms_projection(&status)
        {
            let effective_config = router
                .effective_config()
                .await
                .ok()
                .flatten()
                .filter(|snapshot| snapshot.revision == outcome.revision);
            let Some(applied) = receipt.applied_binding() else {
                return self;
            };
            let status = router.status();
            if (status.host, status.generation) != owner || !receipt.confirms_projection(&status) {
                return self;
            }
            let effective_config = effective_config.filter(|effective| {
                receipt
                    .instance_id
                    .as_ref()
                    .is_none_or(|id| id == &effective.instance_id)
            });
            if let Some(effective) = effective_config.clone()
                && let Some(snapshot) = runtime.bound_snapshot(receipt)
            {
                match snapshot.with_effective_config(effective, applied.host, applied.generation) {
                    Ok(view) => {
                        runtime.record_effective_inspection(receipt, Arc::new(view));
                    }
                    Err(error) => {
                        tracing::warn!("effective config inspection unavailable: {error}")
                    }
                }
            }
            if runtime.bound_snapshot(receipt).is_none() {
                return self;
            }
            settlement.report = Some(Box::new(crate::actor_v2::facade::ReconcileReport {
                applied,
                effective_config,
                output: chimera_ipc::api::core::v2::OperationOutputInfo::Reconciled(
                    outcome.clone(),
                ),
                status,
            }));
        }
        self
    }
}

impl CoreLifecycleWorkflow {
    /// Bind the exact build once for checked, staged and restored submissions.
    /// A late effective-config observation cannot delay the confirmed receipt.
    pub(crate) fn record_confirmed_apply(
        runtime: &RuntimeSnapshotStore,
        snapshot: &Arc<RuntimeSnapshot>,
        mut receipt: RuntimeApplyReceipt,
    ) -> Arc<RuntimeApplyReceipt> {
        receipt.artifact = Some(snapshot.clone());
        let receipt = Arc::new(receipt);
        runtime.record_confirmed_apply(receipt.clone());
        receipt
    }

    pub(in crate::client) async fn submit_runtime(
        &self,
        prepared: super::ports::PreparedRuntime,
        spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<RuntimeSubmission> {
        let baseline = self
            .runtime
            .as_ref()
            .and_then(|store| Some((store, store.last_confirmed_runtime_receipt()?)));
        let result = self.reconcile_prepared_submission(prepared, spec).await;
        // The new instance may already own the same port numbers. Neither a
        // lost reply nor an unobservable terminal proves the old binding.
        if (matches!(result, Ok(RuntimeSubmission::Unknown(_)))
            || result.is_err() && self.outcome_uncertain())
            && let Some((store, receipt)) = baseline
        {
            store.invalidate_if_current(&receipt);
        }
        result
    }

    async fn reconcile_prepared_submission(
        &self,
        prepared: super::ports::PreparedRuntime,
        spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<RuntimeSubmission> {
        use crate::actor_v2::{EndpointConnectivity, facade::ReconcileResult};
        use anyhow::Context;
        use chimera_ipc::api::core::v2::OperationOutputInfo;
        let (Some(host), Some(router), Some(core), Some((operations, uncertain))) = (
            &self.runtime_host,
            &self.router,
            &self.shared_core,
            self.operations.as_ref(),
        ) else {
            #[cfg(any(test, feature = "test-support"))]
            return self
                .core
                .reconcile_prepared_submission(prepared, spec)
                .await;
            #[cfg(not(any(test, feature = "test-support")))]
            anyhow::bail!("prepared runtime requires the shared Core owner")
        };
        let expected = match router.refresh_status().await {
            Ok(status) => status,
            Err(error) => return Ok(RuntimeSubmission::NotSubmitted(error)),
        };
        let selected = match host.run_type() {
            super::status::RunType::Normal => ExecutionHost::Local,
            super::status::RunType::Service => ExecutionHost::Service,
            super::status::RunType::Elevated => {
                anyhow::bail!("elevated core execution is not implemented")
            }
        };
        anyhow::ensure!(
            matches!(expected.connectivity, EndpointConnectivity::Connected),
            "prepared runtime host is disconnected"
        );
        host.validate_prepared_runtime(&prepared, &spec, expected.host, selected)?;
        if expected.snapshot.is_none() {
            return Ok(RuntimeSubmission::NotSubmitted(
                chimera_core_manager::CoreError::new(
                    chimera_core_manager::CoreErrorKind::BackendUnavailable,
                    "prepared runtime requires an authoritative Core status snapshot",
                    false,
                ),
            ));
        }
        let (send, receive) = tokio::sync::oneshot::channel();
        let owner = (expected.host, expected.generation);
        let runtime = self.runtime.as_ref().context("missing runtime session")?;
        let core = core.clone();
        let local = host.clone();
        let fence = uncertain.clone();
        operations
            .run(
                uncertain,
                || self.outcome_uncertain(),
                || host.invalidate_ports(),
                "checked runtime reconcile",
                async move {
                    let mut core = core.lock().await;
                    let result = core
                        .reconcile_terminal(&prepared.intent, spec.clone(), &expected)
                        .await?;
                    let verdict = match result {
                        ReconcileResult::NotSubmitted(error) => {
                            RuntimeSubmission::NotSubmitted(error)
                        }
                        ReconcileResult::Unchanged(error) => RuntimeSubmission::Unchanged(error),
                        ReconcileResult::RolledBack(report) => {
                            let OperationOutputInfo::Reconciled(outcome) = report.output else {
                                anyhow::bail!("rollback missing reconcile report")
                            };
                            RuntimeSubmission::RolledBack(outcome)
                        }
                        ReconcileResult::Unknown(unknown) => {
                            RuntimeSubmission::Unknown(unknown.error)
                        }
                        ReconcileResult::Reconciled(report) => {
                            let status = core.refresh_status().await;
                            let proof = (|| -> anyhow::Result<_> {
                                let status = status?;
                                anyhow::ensure!(
                                    (status.host, status.generation) == owner
                                        && matches!(
                                            status.connectivity,
                                            EndpointConnectivity::Connected
                                        ),
                                    "runtime owner changed after apply"
                                );
                                let observed = status.snapshot.context("missing applied status")?;
                                let revision =
                                    crate::actor_v2::local_runtime::confirmed_applied_revision(
                                        status.host,
                                        &observed,
                                        &report.applied.revision,
                                        &spec,
                                    )?;
                                Ok((revision, observed.instance_id))
                            })();
                            match proof {
                                Ok((revision, instance_id)) => {
                                    let OperationOutputInfo::Reconciled(outcome) = report.output
                                    else {
                                        anyhow::bail!("apply missing reconcile report")
                                    };
                                    let verdict = local
                                        .accept_prepared_runtime(
                                            &prepared,
                                            spec,
                                            owner,
                                            revision,
                                            instance_id,
                                            outcome,
                                            None,
                                        )
                                        .await?;
                                    let _ = send.send(verdict);
                                    return Ok(());
                                }
                                Err(error) => RuntimeSubmission::Unknown(
                                    chimera_core_manager::CoreError::new(
                                        chimera_core_manager::CoreErrorKind::RevisionConflict,
                                        error.to_string(),
                                        false,
                                    ),
                                ),
                            }
                        }
                    };
                    if matches!(verdict, RuntimeSubmission::Unknown(_)) {
                        // Registry tasks outlive a cancelled waiter.
                        fence.store(true, Ordering::Release);
                        local.invalidate_ports();
                    }
                    let _ = send.send(verdict);
                    Ok(())
                },
            )
            .await?;
        let Ok(verdict) = receive.await else {
            host.invalidate_ports();
            uncertain.store(true, Ordering::Release);
            anyhow::bail!("prepared Core applied, but its settlement receipt was lost");
        };

        let verdict = verdict.observe_applied(router, owner, runtime).await;
        if let RuntimeSubmission::Applied(settlement) = &verdict
            && settlement.report.is_none()
        {
            if let Some(receipt) = &settlement.confirmed
                && runtime.invalidate_if_current(receipt)
            {
                uncertain.store(true, Ordering::Release);
            }
            return Ok(RuntimeSubmission::Unknown(
                chimera_core_manager::CoreError::new(
                    chimera_core_manager::CoreErrorKind::RevisionConflict,
                    "prepared Core ownership changed before observation",
                    false,
                ),
            ));
        }
        Ok(verdict)
    }

    /// One publication owner for Checked Apply, Profile Confirm and recovery.
    /// The caller holds the existing serialized lower-host operation boundary.
    /// Publication failure leaves the confirmed receipt intact for Retry.
    pub(crate) async fn publish_applied_product(
        runtime: &RuntimeSnapshotStore,
        preparation: &crate::client::runtime_build::RuntimeBuildService,
        candidate: Option<CandidateFile>,
        receipt: &Arc<RuntimeApplyReceipt>,
        product: Arc<RuntimeSnapshot>,
    ) -> anyhow::Result<()> {
        use crate::client::reconciler::ports::RuntimeBuildPort;
        runtime.ensure_confirmed_product(receipt, &product)?;
        if let Some(file) = &candidate {
            anyhow::ensure!(
                file.read_verified().await?.as_slice() == product.product_bytes(),
                "staged runtime product differs from the accepted Core product"
            );
            runtime.ensure_confirmed_product(receipt, &product)?;
        }
        let published = preparation.publish(&product).await;
        if let Some(file) = candidate
            && let Err(error) = file.cleanup().await
        {
            tracing::warn!(%error, "failed to clean a runtime publication candidate");
        }
        published?;
        anyhow::ensure!(
            tokio::fs::read(preparation.paths.product())
                .await?
                .as_slice()
                == product.product_bytes(),
            "promoted runtime product differs from the confirmed runtime receipt"
        );
        runtime.generated_confirmed(receipt, product)
    }

    pub(super) async fn refresh_status(
        &self,
    ) -> anyhow::Result<Option<crate::actor_v2::CoreStatusProjection>> {
        let Some(router) = &self.router else {
            return Ok(None);
        };
        router
            .refresh_status()
            .await
            .map(Some)
            .map_err(|error| {
                Arc::new(
                    chimera_contracts::runtime_error::RuntimeError::RefreshStatus {
                        failure: crate::client::runtime_error::core_failure(error),
                    },
                )
            })
            .map_err(Into::into)
    }

    /// The reconciler owns the complete daemon action. Never hold the facade
    /// mutex while reconciling the follow-up runtime on the same owner.
    pub(super) async fn execute(
        &self,
        operation_id: chimera_core_manager::OperationId,
        command: ServiceOperation,
        #[cfg(any(test, feature = "test-support"))] transition: &mut FixtureTransition,
    ) -> anyhow::Result<()> {
        let service_generation = self
            .router
            .as_ref()
            .map(|router| router.status())
            .filter(|status| status.host == ExecutionHost::Service)
            .map(|status| status.generation);
        if let Some(owner) = &self.shared_core {
            anyhow::ensure!(
                self.startup_service_command_settled().await && !self.outcome_uncertain(),
                "a previous Core or Service action is unresolved"
            );
            self.execute_service(&mut *owner.lock().await, command)
                .await?;
        } else {
            #[cfg(not(any(test, feature = "test-support")))]
            anyhow::bail!("Service command requires the shared Core owner");
            #[cfg(any(test, feature = "test-support"))]
            self.execute_fixture_service(
                command,
                transition
                    .as_deref_mut()
                    .ok_or_else(|| anyhow::anyhow!("missing fixture transition"))?,
            )
            .await?;
        }
        match command {
            ServiceOperation::Start | ServiceOperation::Restart => {
                self.after_service_start(
                    operation_id,
                    #[cfg(any(test, feature = "test-support"))]
                    transition,
                )
                .await
            }
            ServiceOperation::Stop | ServiceOperation::Uninstall => {
                self.after_service_stop(
                    operation_id,
                    service_generation,
                    #[cfg(any(test, feature = "test-support"))]
                    transition,
                )
                .await
            }
            ServiceOperation::Install | ServiceOperation::Update => Ok(()),
        }
    }

    pub(super) async fn execute_service(
        &self,
        core: &mut crate::actor_v2::facade::CoreFacade,
        command: ServiceOperation,
    ) -> Result<(), chimera_contracts::runtime_error::RuntimeError> {
        use crate::client::runtime_error;
        use chimera_contracts::runtime_error::{
            InstallServiceSnafu, RestartServiceSnafu, ServiceHostsCoreSnafu, StartServiceSnafu,
            StopServiceSnafu, UninstallServiceSnafu, UpdateServiceSnafu,
        };
        use snafu::{ResultExt as _, ensure};
        match command {
            ServiceOperation::Install => {
                core.install_service()
                    .await
                    .map_err(runtime_error::core_failure)
                    .context(InstallServiceSnafu)?;
                Ok(())
            }
            ServiceOperation::Start => {
                core.start_service()
                    .await
                    .map_err(runtime_error::core_failure)
                    .context(StartServiceSnafu)?;
                self.recovery.lock().rearm();
                Ok(())
            }
            ServiceOperation::Stop => {
                self.recovery.lock().suppress();
                core.stop_service()
                    .await
                    .map_err(runtime_error::core_failure)
                    .context(StopServiceSnafu)?;
                Ok(())
            }
            ServiceOperation::Restart => {
                core.stop_service()
                    .await
                    .map_err(runtime_error::core_failure)
                    .context(RestartServiceSnafu)?;
                core.start_service()
                    .await
                    .map_err(runtime_error::core_failure)
                    .context(RestartServiceSnafu)?;
                self.recovery.lock().rearm();
                Ok(())
            }
            ServiceOperation::Update => {
                ensure!(
                    core.core_status().host != ExecutionHost::Service,
                    ServiceHostsCoreSnafu
                );
                core.update_service()
                    .await
                    .map_err(runtime_error::core_failure)
                    .context(UpdateServiceSnafu)?;
                self.recovery.lock().rearm();
                Ok(())
            }
            ServiceOperation::Uninstall => {
                ensure!(
                    core.core_status().host != ExecutionHost::Service,
                    ServiceHostsCoreSnafu
                );
                // Past the ownership guard the intent is committed, so a
                // half-finished uninstall still suppresses recovery. A refusal
                // above changed nothing and must leave the policy alone.
                self.recovery.lock().suppress();
                core.uninstall_service()
                    .await
                    .map_err(runtime_error::core_failure)
                    .context(UninstallServiceSnafu)?;
                Ok(())
            }
        }
    }
}

impl CoreLifecycleWorkflow {
    pub fn new(
        application: crate::client::application::ApplicationClient,
        clash: crate::client::clash_config::ClashConfigClient,
        profiles: Option<crate::state::StateSnapshot<chimera_config::profile::Profiles>>,
        core: Arc<dyn CoreLifecyclePort>,
        installer: Arc<dyn BinaryInstaller>,
        service: Arc<dyn ServiceLifecyclePort>,
    ) -> Self {
        let runtime_host = core.runtime_host();
        let candidates = runtime_host
            .as_ref()
            .and_then(|host| host.candidate_context());
        let session = runtime_host.as_ref().map(|host| host.preparation_session());
        #[cfg(any(test, feature = "test-support"))]
        let (session, candidates) = if runtime_host.is_none() {
            (core.runtime_preparation_session(), core.candidate_context())
        } else {
            (session, candidates)
        };
        Self {
            application,
            clash,
            profiles,
            content_reader: None,
            checked_gate: std::sync::OnceLock::new(),
            progress: parking_lot::Mutex::new(RuntimeProgress::default()),
            source_authority: None,
            runtime_host,
            operations: core.local_operations(),
            router: core.core_router(),
            shared_core: core.shared_core(),
            candidates,
            runtime: session.as_ref().map(|session| session.snapshot_store()),
            ports: session.map(|session| session.ports),
            core,
            installer,
            service,
            startup_owner_unproven: Arc::new(AtomicBool::new(false)),
            service_failed: watch::Sender::new(None),
            #[cfg(any(test, feature = "test-support"))]
            service_status: None,
            handoff: Default::default(),
            recovery: parking_lot::Mutex::new(ServiceRecovery::default()),
            closing: CancellationToken::new(),
            profiles_dir: Arc::new(|| anyhow::bail!("managed profile directory is not installed")),
            allow_legacy_fixture: false,
        }
    }
    pub fn with_host_inputs(
        mut self,
        profiles_dir: impl Fn() -> anyhow::Result<std::path::PathBuf> + Send + Sync + 'static,
    ) -> Self {
        self.profiles_dir = Arc::new(profiles_dir);
        self
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn with_legacy_fixture(mut self) -> Self {
        self.allow_legacy_fixture = true;
        self
    }

    pub fn with_shutdown(mut self, shutdown: CancellationToken) -> Self {
        self.closing = shutdown;
        self
    }

    pub fn with_profile_content_reader(
        mut self,
        reader: Option<crate::state::mutation::ProfileContentReader>,
    ) -> Self {
        self.content_reader = reader;
        self
    }

    pub fn with_source_authority(
        mut self,
        authority: Option<Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>>,
    ) -> Self {
        self.source_authority = authority;
        self
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn with_service_status(
        mut self,
        service_status: watch::Receiver<ServiceHostStatus>,
    ) -> Self {
        self.service_status = Some(service_status);
        self
    }

    pub fn install_checked_gate(
        &self,
        gate: Arc<crate::client::reconciler::check::CandidateCheck>,
    ) -> anyhow::Result<()> {
        self.checked_gate
            .set(gate)
            .map_err(|_| anyhow::anyhow!("production candidate gate already installed"))
    }

    pub fn invalidate_applied_selection(&self) {
        self.progress.lock().invalidate_selection();
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn take_checked_connection_effect(
        &self,
    ) -> Option<crate::client::reconciler::apply::CheckedConnectionEffect> {
        self.progress.lock().terminal.connection_effect.take()
    }

    pub fn take_terminal(&self) -> WorkerTerminal {
        std::mem::take(&mut self.progress.lock().terminal)
    }

    pub(in crate::client) fn mark_owner_unproven(&self) {
        self.startup_owner_unproven.store(true, Ordering::Release);
    }

    pub(in crate::client) fn mark_owner_proven(&self) {
        self.startup_owner_unproven.store(false, Ordering::Release);
    }

    pub(in crate::client) async fn active_runtime_receipt(
        &self,
    ) -> anyhow::Result<Option<Arc<crate::client::runtime::RuntimeApplyReceipt>>> {
        if let (Some(runtime), Some(router)) = (&self.runtime_host, self.router.as_ref()) {
            return runtime.active_runtime_receipt(router).await;
        }
        #[cfg(any(test, feature = "test-support"))]
        return self.core.active_runtime_receipt().await;
        #[cfg(not(any(test, feature = "test-support")))]
        Ok(None)
    }
    pub(in crate::client) async fn observe_runtime_baseline(
        &self,
    ) -> anyhow::Result<crate::client::reconciler::workflow_mutation::KnownRuntimeState> {
        if let (Some(runtime), Some(router)) = (&self.runtime_host, self.router.as_ref()) {
            return runtime.observe_runtime_baseline(router).await;
        }
        #[cfg(any(test, feature = "test-support"))]
        return self.core.observe_runtime_baseline().await;
        #[cfg(not(any(test, feature = "test-support")))]
        anyhow::bail!("runtime baseline requires a connected Core owner")
    }
    pub fn startup_owner_unproven_handle(&self) -> Arc<AtomicBool> {
        self.startup_owner_unproven.clone()
    }

    pub fn startup_owner_unproven(&self) -> bool {
        self.startup_owner_unproven.load(Ordering::Acquire)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn probe_service(&self) -> anyhow::Result<chimera_ipc::types::StatusInfo<'static>> {
        self.service.probe().await
    }

    pub async fn effect_port_binding(
        &self,
    ) -> Option<chimera_config::runtime::executor::ResolvedPortBindings> {
        let receipt = match self.active_runtime_receipt().await {
            Ok(receipt) => receipt,
            Err(error) => {
                tracing::debug!(%error, "no active runtime receipt is available after lifecycle work");
                return None;
            }
        };
        crate::client::application_operations::resolved_effect_port_binding(receipt.as_deref())
    }

    pub fn convergence_profiles_version(&self) -> Option<u64> {
        self.profiles
            .as_ref()
            .map(|profiles| *profiles.load().version.as_ref())
    }

    pub fn stage_prepared_outcome(
        &self,
        outcome: Option<crate::client::reconciler::mutation::ApplyOutcome>,
    ) {
        self.progress.lock().terminal.prepared = outcome;
    }

    pub fn canonical_convergence_session(&self) -> bool {
        self.profiles.is_some() && self.checked_gate.get().is_some()
    }

    pub fn outcome_uncertain(&self) -> bool {
        let (Some(shared), Some((_, uncertain)), Some(host)) = (
            &self.shared_core,
            self.operations.as_ref(),
            &self.runtime_host,
        ) else {
            return self.core.outcome_uncertain();
        };
        uncertain.load(Ordering::Acquire)
            || shared
                .try_lock()
                .map_or(true, |core| core.pending_action().is_some())
            || host.outcome_uncertain()
    }

    /// Observe the selected endpoint through the same actor that executes
    /// the next command. A missing or transitional state cannot prove Stop.
    pub(in crate::client) async fn core_status(
        &self,
    ) -> anyhow::Result<super::status::CoreStatusSnapshot> {
        let Some(status) = self.refresh_status().await? else {
            #[cfg(any(test, feature = "test-support"))]
            return self.core.status().await;
            #[cfg(not(any(test, feature = "test-support")))]
            anyhow::bail!("Core router is unavailable");
        };
        super::status::CoreStatusSnapshot::from_projection(status)
    }

    pub fn pending_runtime_product_target(&self) -> Option<String> {
        #[cfg(any(test, feature = "test-support"))]
        if self.runtime.is_none() {
            return self.core.pending_runtime_product_target();
        }
        self.runtime
            .as_ref()?
            .pending_confirmed_product()?
            .0
            .target
            .clone()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn service_restart_policy(
        &self,
    ) -> crate::actor_v2::service_policy::ServiceRestartPolicySnapshot {
        self.service.restart_policy()
    }

    pub fn service_usable(&self, phase: ServicePhase, generation: u64) -> Option<bool> {
        service_usable(phase, generation, *self.service_failed.borrow())
    }

    pub fn service_usable_now(&self) -> Option<bool> {
        let status = self.service.actor_status()?;
        if matches!(
            ServiceEvidence::from_status(&status),
            ServiceEvidence::ForeignCore { .. }
        ) {
            return Some(false);
        }
        self.service_usable(status.phase, status.ready_generation)
    }

    pub(in crate::client) fn service_failures(&self) -> watch::Receiver<Option<u64>> {
        self.service_failed.subscribe()
    }

    pub(in crate::client) fn record_service_failure(&self, generation: Option<u64>) {
        self.service_failed.send_replace(generation);
    }

    pub(in crate::client) fn desired_host(
        &self,
        application: &chimera_config::application::ChimeraAppConfig,
        service: &ServiceEvidence,
        generation: u64,
        owner: ExecutionHost,
    ) -> ExecutionHost {
        crate::client::reconciler::workflow::desired_host(
            application,
            service,
            self.service_usable(service.phase(), generation),
            owner,
        )
    }

    fn follow_host(&self, host: ExecutionHost) {
        // The runtime host invalidates the old port binding as part of
        // select_execution_host. An observer can run after the new apply.
        self.recovery.lock().follow_host(host);
    }

    pub async fn refresh_service_recovery_host(&self) {
        if let Some(core) = &self.router {
            self.follow_host(core.status().host);
            return;
        }
        #[cfg(any(test, feature = "test-support"))]
        if let Ok(status) = self.core_status().await {
            self.follow_host(if status.run_type == super::status::RunType::Service {
                ExecutionHost::Service
            } else {
                ExecutionHost::Local
            });
        }
    }

    pub(super) fn recovery_incomplete(&self) -> bool {
        use crate::actor_v2::EndpointConnectivity;
        self.router.as_ref().is_some_and(|core| {
            matches!(
                core.status().connectivity,
                EndpointConnectivity::Degraded {
                    desired: ExecutionHost::Service,
                    ..
                }
            )
        })
    }

    pub(in crate::client) fn recovery_armed(&self) -> bool {
        self.recovery.lock().armed()
    }

    pub fn recovery_due(&self) -> bool {
        self.shared_core.is_some()
            && self
                .recovery
                .lock()
                .due(self.recovery_incomplete(), self.closing.is_cancelled())
    }

    pub fn service_recovery_blocks_handoff(&self) -> bool {
        self.recovery_armed() && self.recovery_incomplete()
    }

    pub async fn settle_service_recovery_action(&self) -> bool {
        let Some(core) = &self.shared_core else {
            return true;
        };
        if let Err(reason) = core.lock().await.consume_settled_action().await {
            tracing::debug!(%reason, "Service endpoint recovery deferred until the previous Core action settles");
            return false;
        }
        true
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn report_service_endpoint_down(
        &self,
        transition: &mut FixtureTransition,
    ) -> anyhow::Result<bool> {
        if self.shared_core.is_none() {
            self.service
                .report_endpoint_down(
                    transition
                        .as_deref_mut()
                        .ok_or_else(|| anyhow::anyhow!("missing fixture transition"))?,
                )
                .await?;
            return Ok(false);
        }
        self.recover_service_endpoint().await
    }

    pub(super) async fn recover_service_endpoint(&self) -> anyhow::Result<bool> {
        if !self.recovery_due() {
            return Ok(false);
        }
        let Some(core) = &self.shared_core else {
            return Ok(false);
        };
        // A Windows TUN preflight or update handoff has exclusive ownership.
        // A skipped tick must not consume an attempt or start a stopped daemon.
        let Ok(_reservation) = self.handoff.try_read() else {
            return Ok(false);
        };
        // Recheck after acquiring the only owner. Queued ticks cannot spend
        // another attempt while a preceding recovery is completing.
        let mut core = core.lock().await;
        if let Err(reason) = core.consume_settled_action().await {
            tracing::debug!(%reason, "Service endpoint recovery deferred until the previous Core action settles");
            return Ok(false);
        }
        if !self
            .recovery
            .lock()
            .begin(self.recovery_incomplete(), self.closing.is_cancelled())
        {
            return Ok(false);
        }
        let result = core.recover_service_endpoint(&self.closing).await;
        self.finish_service_recovery(result.as_ref().err());
        result?;
        Ok(!self.closing.is_cancelled())
    }

    fn finish_service_recovery(&self, error: Option<&chimera_core_manager::CoreError>) {
        self.recovery.lock().finish_attempt(
            error.is_some_and(|error| !error.retryable),
            self.recovery_incomplete(),
        );
    }

    pub async fn try_release_service_owner(&self) -> Result<ServiceEvidence, String> {
        #[cfg(any(test, feature = "test-support"))]
        let _transition = self
            .service
            .fixture_transition(true)
            .await
            .map_err(|error| {
                format!("could not acquire the Service transition lease: {error:#}")
            })?;
        let result = self.release_service_owner().await;
        self.refresh_service_recovery_host().await;
        result
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn try_begin_service_transition(&self) -> anyhow::Result<FixtureTransition> {
        self.service.fixture_transition(true).await
    }

    pub async fn startup_service_command_settled(&self) -> bool {
        self.settle_service_recovery_action().await && self.service.command_settled().await
    }

    pub(in crate::client) async fn select_local_after_confirmed_service_release(
        &self,
        stopped_service: Option<u64>,
    ) -> anyhow::Result<()> {
        let (Some(runtime), Some(router), Some((operations, uncertain))) = (
            self.runtime_host.clone(),
            self.router.clone(),
            self.operations.as_ref(),
        ) else {
            #[cfg(any(test, feature = "test-support"))]
            return self
                .core
                .select_local_after_confirmed_service_release()
                .await;
            #[cfg(not(any(test, feature = "test-support")))]
            anyhow::bail!("Core host missing after Service release");
        };
        operations
            .run(
                uncertain,
                || self.outcome_uncertain(),
                || {
                    if let Some(ports) = &self.ports {
                        ports.invalidate();
                    }
                },
                "confirmed Service release to Local selection",
                async move {
                    let target = Arc::new(runtime.local_endpoint());
                    runtime.begin_execution_transition(ExecutionHost::Local);
                    router
                        .change_host_observed(target, true, stopped_service)
                        .await?;
                    runtime.select_execution_host(ExecutionHost::Local)
                },
            )
            .await?;
        self.follow_host(ExecutionHost::Local);
        Ok(())
    }

    pub async fn adopt_ready_service(&self) -> anyhow::Result<()> {
        self.move_execution_host(ExecutionHost::Service, false)
            .await
    }

    pub async fn move_execution_host(
        &self,
        host: ExecutionHost,
        converge: bool,
    ) -> anyhow::Result<()> {
        let (Some(shared), Some(local_runtime), Some((operations, uncertain))) = (
            self.shared_core.clone(),
            self.runtime_host.clone(),
            self.operations.as_ref(),
        ) else {
            #[cfg(any(test, feature = "test-support"))]
            {
                self.core.move_execution_host(host, converge).await?;
                self.follow_host(host);
                return Ok(());
            }
            #[cfg(not(any(test, feature = "test-support")))]
            anyhow::bail!("Core execution host is unavailable");
        };
        operations
            .run(
                uncertain,
                || self.outcome_uncertain(),
                || {
                    if let Some(ports) = &self.ports {
                        ports.invalidate();
                    }
                },
                "startup execution host selection",
                async move {
                    let mut core = shared.lock().await;
                    core.consume_settled_action()
                        .await
                        .map_err(anyhow::Error::msg)?;
                    let began = local_runtime.begin_execution_transition(host);
                    let report = if host == ExecutionHost::Service && !converge {
                        core.adopt_service_host().await
                    } else {
                        core.change_execution_host(host).await
                    };
                    if let Err(failure) = report {
                        if began && !failure.handoff_started {
                            local_runtime.cancel_execution_transition();
                        }
                        return Err(failure.error.into());
                    }
                    local_runtime.select_execution_host(host)
                },
            )
            .await?;
        self.follow_host(host);
        Ok(())
    }

    pub(in crate::client) async fn retire_unreceipted(&self) -> anyhow::Result<()> {
        let stopped = self.core.stop().await;
        if let Some(ports) = &self.ports {
            ports.invalidate();
        }
        stopped
    }

    pub async fn validate_profile_runtime(
        &self,
        inputs: crate::client::reconciler::inputs::RuntimeInputs,
    ) -> anyhow::Result<crate::client::reconciler::workflow_mutation::CheckRecord> {
        // A Stopped Profile TCC must validate the same exact strict product
        // that a later running Try would submit. It is read-only: no Core
        // operation, no Checked inbox entry and no source mutation.
        if let Some(gate) = self.checked_gate.get()
            && self.ports.is_some()
        {
            return gate.validate_stopped_profile_tcc(inputs).await;
        }
        Err(crate::client::reconciler::workflow_mutation::RuntimeCheckFailure::candidate_unavailable(
            "Stopped Profile validation requires the installed Core-owned RuntimeGate and preparation session",
        ).into())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn prepare_profile_runtime(
        &self,
        inputs: crate::client::reconciler::inputs::RuntimeInputs,
        operation_id: &chimera_core_manager::OperationId,
        service_connected: impl FnOnce() -> bool + Send,
    ) -> anyhow::Result<(
        crate::client::reconciler::workflow_mutation::AppliedCandidate,
        crate::client::reconciler::workflow_mutation::CheckRecord,
    )> {
        // Running Profile TCC cannot safely apply an independently generated
        // YAML/port/IPC revision. Only the live Core-owned ref CandidateCheck
        // may create the precommit product; compatibility ports fail closed.
        let gate = self.checked_gate.get().ok_or_else(|| {
            anyhow::Error::new(
                crate::client::reconciler::workflow_mutation::RuntimeCheckFailure::
                    candidate_unavailable(
                        "Profile TCC requires the installed Core-owned strict candidate gate",
                    ),
            )
        })?;
        if self.ports.is_none() {
            return Err(crate::client::reconciler::workflow_mutation::RuntimeCheckFailure::
                candidate_unavailable(
                    "Profile TCC requires the active Core-owned runtime preparation session",
                )
                .into());
        }
        let run_type =
            super::status::RunType::classify(inputs.app.enable_service_mode, service_connected());
        let (prepared, core_spec) = gate.prepare_profile_tcc_candidate(inputs).await.map_err(
            crate::client::reconciler::workflow_mutation::RuntimeCheckFailure::from_preparation,
        )?;
        let snapshot = prepared.snapshot.clone();
        match self
            .core
            .prepare_profile_runtime_prepared(prepared, core_spec, run_type, operation_id.clone())
            .await
        {
            Ok(candidate) => Ok(candidate),
            Err(error) => Err(gate.keep_profile_failure(&snapshot, error).await),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn confirm_profile_runtime(
        &self,
        operation_id: &chimera_core_manager::OperationId,
        candidate: crate::client::reconciler::workflow_mutation::AppliedCandidate,
    ) -> anyhow::Result<()> {
        if let Some(host) = &self.runtime_host {
            return host.confirm_profile_runtime(operation_id, candidate).await;
        }
        self.core
            .confirm_profile_runtime(*operation_id, candidate)
            .await
    }

    pub async fn discard_profile_runtime(&self, operation_id: &chimera_core_manager::OperationId) {
        if let Some(host) = &self.runtime_host {
            return host.discard_profile_runtime(operation_id).await;
        }
        #[cfg(any(test, feature = "test-support"))]
        self.core.discard_profile_runtime(*operation_id).await
    }
}

/// Whether the application has proven which host owns the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ownership {
    /// Nothing rules out a second instance on the other host.
    Unproven,
    /// `host` owns the runtime, and the other host is proven not to hold one.
    Established { host: ExecutionHost },
}

/// The host the core should run on. `enable_service_mode` is a preference:
/// the core runs on the service host while the service is usable — the
/// daemon is `Ready` (installed, running and through the version gate) and has
/// not failed to run the core since — and locally once it is known not to
/// be, so an unusable service never leaves the user without a core (#5443).
/// While that cannot be told (`service` is `None`: a transition, or a probe
/// that failed) the core stays on `current`.
///
/// Every path that decides a host resolves it here: startup and explicit
/// starts from the phase their own probe just published, saves and retries
/// from the phase last published. None of them installs or starts the daemon
/// to make Service usable; only an explicit service action or switching
/// service mode on does.
pub(crate) fn effective_host(
    application: &ChimeraAppConfig,
    service: Option<bool>,
    current: ExecutionHost,
) -> ExecutionHost {
    match (application.enable_service_mode, service) {
        (true, Some(true)) => ExecutionHost::Service,
        (true, None) => current,
        _ => ExecutionHost::Local,
    }
}

/// A connection retry budget, separate from the OS daemon restart budget the
/// `ServiceActor` keeps: this one bounds IPC reconnections, that one bounds
/// elevated daemon starts, and a caller can exhaust either without touching
/// the other. Success does not re-arm it: repeated disconnects cannot create
/// a restart loop. Explicit Service selection/start re-arms recovery.
#[derive(Default)]
pub struct ServiceRecovery {
    attempts: u8,
    suppressed: bool,
    /// Ticks queue up behind a long attempt, so the first one after it would
    /// otherwise fire the next one immediately. This is what makes the
    /// interval a floor between attempts rather than between their starts.
    next_attempt: Option<tokio::time::Instant>,
    // Last observed host distinguishes repeated status notices from handoffs.
    owner: Option<ExecutionHost>,
}

/// The connection attempts allowed before explicit service selection re-arms recovery.
const RECOVERY_BUDGET: u8 = 3;

impl ServiceRecovery {
    /// Explicit service selection or start re-arms connection recovery.
    pub fn rearm(&mut self) {
        self.attempts = 0;
        self.suppressed = false;
        self.next_attempt = None;
    }

    /// A terminal connection failure pauses automatic reconnection.
    fn pause(&mut self) {
        self.suppressed = true;
    }

    /// Leaving the service host or explicitly stopping its daemon suppresses reconnection.
    pub fn suppress(&mut self) {
        self.suppressed = true;
    }

    pub fn armed(&self) -> bool {
        !self.suppressed && self.attempts < RECOVERY_BUDGET
    }

    pub fn follow_host(&mut self, host: ExecutionHost) {
        if self.owner == Some(host) {
            return;
        }
        self.owner = Some(host);
        match host {
            ExecutionHost::Service => self.rearm(),
            ExecutionHost::Local => self.suppress(),
        }
    }

    pub fn blocks_handoff(&self, endpoint_degraded: bool) -> bool {
        self.armed() && endpoint_degraded
    }

    pub fn due(&self, endpoint_degraded: bool, closing: bool) -> bool {
        self.blocks_handoff(endpoint_degraded)
            && !closing
            && self
                .next_attempt
                .is_none_or(|at| tokio::time::Instant::now() >= at)
    }

    /// Atomically consume one budget slot only when the selected endpoint
    /// still needs recovery. The caller holds its existing owner lock.
    pub fn begin(&mut self, endpoint_degraded: bool, closing: bool) -> bool {
        if !self.due(endpoint_degraded, closing) {
            return false;
        }
        self.attempts += 1;
        true
    }

    pub fn finish_attempt(&mut self, terminal_error: bool, endpoint_degraded: bool) {
        self.next_attempt = Some(tokio::time::Instant::now() + super::RECOVERY_INTERVAL);
        if terminal_error {
            self.pause();
        }
        if self.attempts >= RECOVERY_BUDGET && endpoint_degraded {
            tracing::warn!(
                "service endpoint recovery budget spent; explicitly select or start Service to re-arm"
            );
        }
    }
}

/// Whether the service host can run the core, given the daemon's `phase`
/// and the ready generation read with it: `None` while that cannot be
/// told.
pub fn service_usable(phase: ServicePhase, generation: u64, failed: Option<u64>) -> Option<bool> {
    phase
        .readiness()
        .map(|ready| ready && failed != Some(generation))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartIntent {
    Owed,
    NotOwed,
}

/// The selected executable is desired state, not a proof of what is running.
/// This is ref replace_binary's stop/restart decision, with the caller
/// supplying its authoritative stopped/active-kind evidence.
pub fn binary_replacement(
    not_proven_stopped: bool,
    applied_kind: Option<CoreKind>,
    target_kind: CoreKind,
) -> (bool, RestartIntent) {
    let needs_stop =
        not_proven_stopped && (applied_kind.is_none() || applied_kind == Some(target_kind));
    (
        needs_stop,
        if needs_stop {
            RestartIntent::Owed
        } else {
            RestartIntent::NotOwed
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_generation_does_not_convert_unknown_readiness_to_false() {
        assert_eq!(service_usable(ServicePhase::Ready, 0, None), Some(true));
        assert_eq!(service_usable(ServicePhase::Ready, 0, Some(0)), Some(false));
        assert_eq!(service_usable(ServicePhase::Unknown, 8, Some(8)), None);
        assert_eq!(service_usable(ServicePhase::Ready, 8, Some(8)), Some(false));
        assert_eq!(service_usable(ServicePhase::Ready, 9, Some(8)), Some(true));
    }

    #[test]
    fn ref_recovery_budget_does_not_rearm_on_same_host_or_success() {
        let mut recovery = ServiceRecovery::default();
        recovery.follow_host(ExecutionHost::Service);
        for _ in 0..RECOVERY_BUDGET {
            assert!(recovery.begin(true, false));
        }
        recovery.finish_attempt(false, false);
        recovery.follow_host(ExecutionHost::Service);
        assert!(!recovery.armed());
        recovery.rearm();
        assert!(recovery.armed());
        assert!(recovery.begin(true, false));
        recovery.finish_attempt(true, true);
        assert!(!recovery.armed());
    }

    #[test]
    fn replacement_stops_an_unknown_running_binary_but_not_an_unrelated_proven_one() {
        assert_eq!(
            binary_replacement(true, None, CoreKind::Mihomo),
            (true, RestartIntent::Owed)
        );
        assert_eq!(
            binary_replacement(true, Some(CoreKind::ClashRust), CoreKind::Mihomo),
            (false, RestartIntent::NotOwed)
        );
        assert_eq!(
            binary_replacement(false, None, CoreKind::Mihomo),
            (false, RestartIntent::NotOwed)
        );
    }
}
