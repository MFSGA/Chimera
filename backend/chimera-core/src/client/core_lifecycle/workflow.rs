//! Ref lifecycle decisions shared by the desktop owner and Core adapters.
use crate::actor_v2::{endpoint::ExecutionHost, service_policy::ServicePhase};
use chimera_core_manager::CoreKind;

use super::ports::{
    BinaryInstaller, CoreLifecyclePort, ServiceLifecyclePort, ServiceTransitionLease,
};
use crate::{
    actor_v2::service_status::ServiceHostStatus,
    client::reconciler::{
        apply::CheckedConnectionEffect, service_evidence::ServiceEvidence, state::RuntimeProgress,
        worker::WorkerTerminal,
    },
};
use chimera_config::application::ChimeraAppConfig;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct CoreLifecycleWorkflow {
    pub application: crate::client::application::ApplicationClient,
    pub clash: crate::client::clash_config::ClashConfigClient,
    pub profiles: Option<crate::state::StateSnapshot<chimera_config::profile::Profiles>>,
    pub content_reader: Option<crate::state::mutation::ProfileContentReader>,
    /// Installed once by the production Client after the canonical Core
    /// session and Profiles gate have been assembled. Shared by clones of
    /// the sole lifecycle workflow, not an independent runtime owner.
    pub checked_gate:
        Arc<std::sync::OnceLock<Arc<crate::client::reconciler::check::CandidateCheck>>>,
    /// Ref's applied selection and last target/host attempt share a single
    /// runtime-progress owner. Only the current Core worker may record them,
    /// and the Actor retains final Conclusion/source-version authority.
    pub progress: Arc<parking_lot::Mutex<RuntimeProgress>>,
    /// Worker-local evidence, taken together before transferring the terminal
    /// back to the sole Actor. No separate result/effect read at completion.
    terminal: Arc<parking_lot::Mutex<WorkerTerminal>>,
    /// The exact read-only source authority already used by Checked Apply.
    /// Ordinary startup/reconcile may adopt selection only when an active
    /// Core receipt and this authority agree on the full committed target.
    pub source_authority:
        Option<Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>>,
    pub core: Arc<dyn CoreLifecyclePort>,
    pub installer: Arc<dyn BinaryInstaller>,
    pub service: Arc<dyn ServiceLifecyclePort>,
    startup_owner_unproven: Arc<AtomicBool>,
    pub service_failed: Arc<AtomicU64>,
    pub service_status: Option<watch::Receiver<ServiceHostStatus>>,
    pub recovery: Arc<parking_lot::Mutex<ServiceRecovery>>,
    pub service_recovery_reconnected: Arc<AtomicBool>,
    pub closing: CancellationToken,
    pub(super) profiles_dir: Arc<dyn Fn() -> anyhow::Result<std::path::PathBuf> + Send + Sync>,
    pub(super) legacy_service_connected: fn() -> bool,
    pub(super) allow_legacy_fixture: bool,
}

use super::{ServiceOperation, executor::LifecycleHost};

use crate::client::runtime::{
    CandidateFile, RuntimeApplyReceipt, RuntimeSnapshot, RuntimeSnapshotStore, promote_candidate,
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
        report_endpoint: &dyn crate::actor_v2::endpoint::ControlEndpoint,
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
            let effective_config = report_endpoint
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
        core: &(impl CoreLifecyclePort + ?Sized),
        prepared: super::ports::PreparedRuntime,
        spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<RuntimeSubmission> {
        let baseline = core.runtime_preparation_session().and_then(|session| {
            let store = session.snapshot_store();
            Some((store.clone(), store.last_confirmed_runtime_receipt()?))
        });
        let result = core.reconcile_prepared_submission(prepared, spec).await;
        // The new instance may already own the same port numbers. Neither a
        // lost reply nor an unobservable terminal proves the old binding.
        if (matches!(result, Ok(RuntimeSubmission::Unknown(_)))
            || result.is_err() && core.outcome_uncertain())
            && let Some((store, receipt)) = baseline
        {
            store.invalidate_if_current(&receipt);
        }
        result
    }

    /// One publication owner for Checked Apply, Profile Confirm and recovery.
    /// The caller holds the existing serialized lower-host operation boundary.
    /// Publication failure leaves the confirmed receipt intact for Retry.
    pub async fn publish_applied_product(
        runtime: &RuntimeSnapshotStore,
        candidate: CandidateFile,
        path: impl AsRef<std::path::Path>,
        receipt: &Arc<RuntimeApplyReceipt>,
        product: Arc<RuntimeSnapshot>,
    ) -> anyhow::Result<()> {
        runtime.ensure_confirmed_product(receipt, &product)?;
        let bytes = candidate.read_verified().await?;
        anyhow::ensure!(
            bytes.as_slice() == product.product_bytes(),
            "staged runtime product differs from the accepted Core product"
        );
        runtime.ensure_confirmed_product(receipt, &product)?;
        let promoted = promote_candidate(&candidate, path).await;
        if let Err(error) = candidate.cleanup().await {
            tracing::warn!(%error, "failed to clean a runtime publication candidate");
        }
        anyhow::ensure!(
            promoted?.as_slice() == product.product_bytes(),
            "promoted runtime product differs from the confirmed runtime receipt"
        );
        runtime.generated_confirmed(receipt, product)
    }

    pub(super) async fn refresh_status(
        host: &(impl LifecycleHost + ?Sized),
    ) -> anyhow::Result<Option<crate::actor_v2::CoreStatusProjection>> {
        Ok(host.core().refresh_status().await.map_err(|error| {
            Arc::new(
                chimera_contracts::runtime_error::RuntimeError::RefreshStatus {
                    failure: crate::client::runtime_error::core_failure(error),
                },
            )
        })?)
    }

    // The desktop lease serializes daemon operations with the existing
    // service manager. Keep it alive through readiness and host confirmation.
    pub(super) async fn execute(
        host: &(impl LifecycleHost + ?Sized),
        operation_id: chimera_core_manager::OperationId,
        command: ServiceOperation,
        transition: &mut dyn ServiceTransitionLease,
    ) -> anyhow::Result<()> {
        if matches!(
            command,
            ServiceOperation::Update | ServiceOperation::Uninstall
        ) {
            let on_service = match Self::refresh_status(host).await? {
                Some(status) => status.host == ExecutionHost::Service,
                None => host.core().status().await?.run_type == super::status::RunType::Service,
            };
            anyhow::ensure!(
                !on_service,
                chimera_contracts::runtime_error::RuntimeError::ServiceHostsCore
            );
        }
        match command {
            ServiceOperation::Install => transition.install_daemon().await,
            ServiceOperation::Start(timeout) | ServiceOperation::Restart(timeout) => {
                super::service::start_service(
                    host,
                    operation_id,
                    transition,
                    matches!(command, ServiceOperation::Restart(_)),
                    timeout,
                )
                .await
            }
            ServiceOperation::Stop => {
                super::service::stop_service(host, operation_id, transition).await
            }
            ServiceOperation::Update => {
                transition.update_daemon().await?;
                host.service_recovery().lock().rearm();
                Ok(())
            }
            ServiceOperation::Uninstall => {
                super::service::uninstall_service(host, operation_id, transition).await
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
        Self {
            application,
            clash,
            profiles,
            content_reader: None,
            checked_gate: Arc::new(std::sync::OnceLock::new()),
            progress: Arc::new(parking_lot::Mutex::new(RuntimeProgress::default())),
            terminal: Arc::new(parking_lot::Mutex::new(WorkerTerminal::default())),
            source_authority: None,
            core,
            installer,
            service,
            startup_owner_unproven: Arc::new(AtomicBool::new(false)),
            service_failed: Arc::new(AtomicU64::new(0)),
            service_status: None,
            recovery: Arc::new(parking_lot::Mutex::new(ServiceRecovery::default())),
            service_recovery_reconnected: Arc::new(AtomicBool::new(false)),
            closing: CancellationToken::new(),
            profiles_dir: Arc::new(|| anyhow::bail!("managed profile directory is not installed")),
            legacy_service_connected: || false,
            allow_legacy_fixture: false,
        }
    }
    pub fn with_host_inputs(
        mut self,
        profiles_dir: impl Fn() -> anyhow::Result<std::path::PathBuf> + Send + Sync + 'static,
        legacy_service_connected: fn() -> bool,
    ) -> Self {
        self.profiles_dir = Arc::new(profiles_dir);
        self.legacy_service_connected = legacy_service_connected;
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
    pub fn take_checked_connection_effect(&self) -> Option<CheckedConnectionEffect> {
        self.terminal.lock().connection_effect.take()
    }

    pub fn take_terminal(&self) -> WorkerTerminal {
        std::mem::take(&mut *self.terminal.lock())
    }

    pub fn startup_owner_unproven_handle(&self) -> Arc<AtomicBool> {
        self.startup_owner_unproven.clone()
    }

    pub fn service_failed_generation_handle(&self) -> Arc<AtomicU64> {
        self.service_failed.clone()
    }

    pub fn startup_owner_unproven(&self) -> bool {
        self.startup_owner_unproven.load(Ordering::Acquire)
    }

    pub async fn probe_service(&self) -> anyhow::Result<chimera_ipc::types::StatusInfo<'static>> {
        self.service.probe().await
    }

    pub async fn effect_port_binding(
        &self,
    ) -> Option<chimera_config::runtime::executor::ResolvedPortBindings> {
        let receipt = match self.core.active_runtime_receipt().await {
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

    pub fn convergence_authority(
        &self,
    ) -> Option<&dyn crate::client::reconciler::authority::RuntimeSourceAuthority> {
        self.source_authority.as_deref()
    }

    pub fn convergence_candidate_check(
        &self,
    ) -> Option<&crate::client::reconciler::check::CandidateCheck> {
        self.checked_gate.get().map(Arc::as_ref)
    }

    pub fn stage_prepared_outcome(
        &self,
        outcome: Option<crate::client::reconciler::mutation::ApplyOutcome>,
    ) {
        self.terminal.lock().prepared = outcome;
    }

    pub fn stage_connection_effect(&self, effect: CheckedConnectionEffect) {
        self.terminal.lock().connection_effect = Some(effect);
    }

    pub fn convergence_core(&self) -> &dyn CoreLifecyclePort {
        self.core.as_ref()
    }

    pub fn convergence_progress(&self) -> &parking_lot::Mutex<RuntimeProgress> {
        self.progress.as_ref()
    }

    pub fn canonical_convergence_session(&self) -> bool {
        self.profiles.is_some() && self.checked_gate.get().is_some()
    }

    pub fn outcome_uncertain(&self) -> bool {
        self.core.outcome_uncertain()
    }

    pub fn pending_runtime_product_target(&self) -> Option<String> {
        self.core.pending_runtime_product_target()
    }

    pub fn service_restart_policy(
        &self,
    ) -> crate::actor_v2::service_policy::ServiceRestartPolicySnapshot {
        self.service.restart_policy()
    }

    pub fn follow_service_recovery_host(&self, host: ExecutionHost) {
        self.recovery.lock().follow_host(host);
    }

    pub async fn refresh_service_recovery_host(&self) {
        if let Ok(status) = self.core.status().await {
            self.follow_service_recovery_host(
                if status.run_type == super::status::RunType::Service {
                    ExecutionHost::Service
                } else {
                    ExecutionHost::Local
                },
            );
        }
    }

    fn recovery_incomplete(&self) -> bool {
        self.core.service_endpoint_degraded()
    }

    pub fn recovery_due(&self) -> bool {
        let incomplete = self.recovery_incomplete();
        self.core.service_endpoint_recovery_supported()
            && self
                .recovery
                .lock()
                .due(incomplete, self.closing.is_cancelled())
    }

    pub async fn service_endpoint_recovery_due(&self) -> bool {
        self.recovery_due() && self.settle_service_recovery_action().await && self.recovery_due()
    }

    pub fn service_recovery_blocks_handoff(&self) -> bool {
        let degraded = self.recovery_incomplete();
        self.recovery.lock().blocks_handoff(degraded)
    }

    pub fn take_service_recovery_reconnected(&self) -> bool {
        self.service_recovery_reconnected
            .swap(false, Ordering::AcqRel)
    }

    pub async fn settle_service_recovery_action(&self) -> bool {
        crate::client::core_lifecycle::service::settle_service_recovery_action(self.core.as_ref())
            .await
    }

    pub async fn report_service_endpoint_down(
        &self,
        transition: &mut dyn ServiceTransitionLease,
    ) -> anyhow::Result<bool> {
        if !self.core.service_endpoint_recovery_supported() {
            self.service.report_endpoint_down(transition).await?;
            return Ok(false);
        }
        self.recover_service_endpoint().await
    }

    async fn recover_service_endpoint(&self) -> anyhow::Result<bool> {
        if !self.service_endpoint_recovery_due().await {
            return Ok(false);
        }
        let degraded = self.recovery_incomplete();
        if !self
            .recovery
            .lock()
            .begin(degraded, self.closing.is_cancelled())
        {
            return Ok(false);
        }
        let result = self
            .core
            .recover_service_endpoint(&self.closing)
            .await
            .unwrap_or_else(|| {
                Err(chimera_core_manager::CoreError::new(
                    chimera_core_manager::CoreErrorKind::BackendUnavailable,
                    "the shared Core router does not support Service endpoint recovery",
                    true,
                ))
            });
        self.finish_service_recovery(result.as_ref().err());
        if let Err(error) = result {
            tracing::warn!(%error, "Service endpoint recovery attempt failed");
            return Err(error.into());
        }
        Ok(!self.closing.is_cancelled())
    }

    fn finish_service_recovery(&self, error: Option<&chimera_core_manager::CoreError>) {
        let degraded = self.recovery_incomplete();
        self.recovery.lock().finish_attempt(
            error.is_some(),
            error.is_some_and(|e| !e.retryable),
            degraded,
        );
    }

    pub async fn release_service_owner(&self) -> Result<ServiceEvidence, String> {
        crate::client::core_lifecycle::ownership::release_service_owner(self.core.as_ref(), || {
            self.service_evidence()
        })
        .await
    }

    pub async fn try_release_service_owner(&self) -> Result<ServiceEvidence, String> {
        let _transition = self.service.try_begin_transition().await.map_err(|error| {
            format!("could not acquire the Service transition lease: {error:#}")
        })?;
        let result = self.release_service_owner().await;
        self.refresh_service_recovery_host().await;
        result
    }

    pub async fn try_begin_service_transition(
        &self,
    ) -> anyhow::Result<Box<dyn ServiceTransitionLease>> {
        self.service.try_begin_transition().await
    }

    pub async fn service_evidence(&self) -> (ServiceEvidence, u64) {
        crate::client::core_lifecycle::service::service_evidence(
            self.service.as_ref(),
            self.service_status.as_ref(),
        )
        .await
    }

    /// A refused Service submission may have already applied its Core but
    /// failed *afterwards* while promoting RuntimeProduct. The startup owner
    /// may release Service only after a stable, non-synthetic Stopped state
    /// with no accepted Core receipt. This independent proof also protects
    /// other errors that arrived after a concurrent owner transition.
    pub async fn startup_service_refusal_stopped(&self) -> bool {
        crate::client::reconciler::proof::startup_service_refusal_stopped(self.core.as_ref()).await
    }

    pub async fn startup_service_command_settled(&self) -> bool {
        self.settle_service_recovery_action().await && self.service.command_settled().await
    }

    pub fn startup_failed_generation(&self) -> u64 {
        self.service_failed.load(Ordering::Acquire)
    }

    pub fn set_startup_failed_generation(&self, generation: u64) {
        self.service_failed.store(generation, Ordering::Release);
    }

    pub async fn startup_select_execution_host(
        &self,
        host: crate::actor_v2::endpoint::ExecutionHost,
    ) -> anyhow::Result<()> {
        self.move_execution_host(host, false).await
    }

    pub async fn adopt_ready_service(&self) -> anyhow::Result<()> {
        self.core.adopt_service_host().await?;
        self.follow_service_recovery_host(ExecutionHost::Service);
        Ok(())
    }

    pub async fn move_execution_host(
        &self,
        host: ExecutionHost,
        converge: bool,
    ) -> anyhow::Result<()> {
        if host == ExecutionHost::Service && !converge {
            return self.adopt_ready_service().await;
        }
        self.core.change_execution_host(host).await?;
        self.follow_service_recovery_host(host);
        Ok(())
    }

    pub(super) async fn retire_unreceipted(
        core: &(impl CoreLifecyclePort + ?Sized),
    ) -> anyhow::Result<()> {
        let stopped = core.stop().await;
        if let Some(session) = core.runtime_preparation_session() {
            session.ports.invalidate();
        }
        stopped
    }

    pub fn clear_round_effects(&self) {
        self.take_terminal();
    }

    pub async fn validate_profile_runtime(
        &self,
        inputs: crate::client::reconciler::inputs::RuntimeInputs,
    ) -> anyhow::Result<crate::client::reconciler::workflow_mutation::CheckRecord> {
        // A Stopped Profile TCC must validate the same exact strict product
        // that a later running Try would submit. It is read-only: no Core
        // operation, no Checked inbox entry and no source mutation.
        if let Some(gate) = self.checked_gate.get()
            && self.core.runtime_preparation_session().is_some()
        {
            return gate.validate_stopped_profile_tcc(inputs).await;
        }
        Err(crate::client::reconciler::workflow_mutation::RuntimeCheckFailure::candidate_unavailable(
            "Stopped Profile validation requires the installed Core-owned RuntimeGate and preparation session",
        ).into())
    }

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
        if self.core.runtime_preparation_session().is_none() {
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

    pub async fn confirm_profile_runtime(
        &self,
        operation_id: &chimera_core_manager::OperationId,
        candidate: crate::client::reconciler::workflow_mutation::AppliedCandidate,
    ) -> anyhow::Result<()> {
        self.core
            .confirm_profile_runtime(operation_id.clone(), candidate)
            .await?;
        Ok(())
    }

    pub async fn discard_profile_runtime(&self, operation_id: &chimera_core_manager::OperationId) {
        self.core
            .discard_profile_runtime(operation_id.clone())
            .await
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
    // Chimera observes host changes through a compatibility port.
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
        self.owner == Some(ExecutionHost::Service) && self.armed() && endpoint_degraded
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

    pub fn finish_attempt(&mut self, failed: bool, terminal_error: bool, endpoint_degraded: bool) {
        self.next_attempt = Some(tokio::time::Instant::now() + super::RECOVERY_INTERVAL);
        if terminal_error {
            self.pause();
        }
        if self.attempts >= RECOVERY_BUDGET && (failed || endpoint_degraded) {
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
        recovery.finish_attempt(false, false, false);
        recovery.follow_host(ExecutionHost::Service);
        assert!(!recovery.armed());
        recovery.rearm();
        assert!(recovery.armed());
        assert!(recovery.begin(true, false));
        recovery.finish_attempt(false, true, true);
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
