//! Shared CoreLifecycle execution over the existing source and host ports.
//! Production and fixture callers use one state and one convergence implementation.
use super::command::ApplicationPatchResult;
use super::{
    CoreLifecycleWorkflow,
    ports::{BinaryInstaller, CoreLifecyclePort, PreparedRuntime, ServiceTransitionLease},
    status::{CoreStatusSnapshot, RunType},
    workflow::ServiceRecovery,
};
use crate::client::reconciler::{
    apply::CheckedConnectionEffect, inputs::RuntimeInputs, mutation::ApplyOutcome, plan::Trigger,
    release::ReleaseObservation, service_evidence::ServiceEvidence, startup::CommittedRound,
    state::RuntimeProgress,
};
use chimera_config::application::{ChimeraAppConfig, ChimeraAppConfigPatch};
use chimera_contracts::execution_host::ExecutionHost;
use std::sync::{Arc, atomic::Ordering};
impl CoreLifecycleWorkflow {
    pub fn shared_state(&self) -> &Self {
        self
    }
    pub fn convergence_clash(&self) -> anyhow::Result<chimera_config::clash::config::ClashConfig> {
        self.clash.get()
    }
    pub fn startup_application_config(&self) -> ChimeraAppConfig {
        self.application.get_typed()
    }
    pub async fn reconcile(&self) -> anyhow::Result<()> {
        self.reconcile_with_trigger(
            chimera_core_manager::OperationId::generate(),
            Trigger::ServiceOperation,
        )
        .await
    }
}
impl CoreLifecycleWorkflow {
    fn source_transaction(
        &self,
    ) -> crate::client::reconciler::source_transaction::SourceTransaction<'_> {
        crate::client::reconciler::source_transaction::SourceTransaction {
            state: self,
            application: &self.application,
            clash: &self.clash,
        }
    }

    pub async fn capture_reconcile_target(
        &self,
        app: ChimeraAppConfig,
        clash: chimera_config::clash::config::ClashConfig,
        profiles: Arc<chimera_config::profile::Profiles>,
        staged_content: std::collections::BTreeMap<String, String>,
    ) -> anyhow::Result<(
        String,
        ChimeraAppConfig,
        chimera_config::clash::config::ClashConfig,
        Arc<chimera_config::profile::Profiles>,
        std::collections::BTreeMap<String, String>,
    )> {
        self.source_transaction()
            .capture_reconcile_target(
                self.profiles_dir.as_ref(),
                app,
                clash,
                profiles,
                staged_content,
            )
            .await
    }

    pub async fn capture_profile_inputs_for(
        &self,
        app: ChimeraAppConfig,
        clash: chimera_config::clash::config::ClashConfig,
        profiles: Arc<chimera_config::profile::Profiles>,
        staged_content: std::collections::BTreeMap<String, String>,
    ) -> anyhow::Result<RuntimeInputs> {
        self.source_transaction()
            .capture_profile_inputs_for(
                self.profiles_dir.as_ref(),
                app,
                clash,
                profiles,
                staged_content,
            )
            .await
    }

    /// Ref: sample committed Profiles and capture all managed file inputs
    /// under one fence. The old workflow otherwise could pair a promoted file
    /// with a snapshot from before its successful source commit.
    pub async fn capture_committed_profile_inputs_for(
        &self,
        app: ChimeraAppConfig,
        clash: chimera_config::clash::config::ClashConfig,
    ) -> anyhow::Result<RuntimeInputs> {
        self.source_transaction()
            .capture_committed_profile_inputs_for(self.profiles_dir.as_ref(), app, clash)
            .await
    }

    pub async fn capture_reconcile_committed_target(
        &self,
        app: ChimeraAppConfig,
        clash: chimera_config::clash::config::ClashConfig,
    ) -> anyhow::Result<(
        String,
        ChimeraAppConfig,
        chimera_config::clash::config::ClashConfig,
        Arc<chimera_config::profile::Profiles>,
        std::collections::BTreeMap<String, String>,
    )> {
        let (target, inputs) =
            crate::client::reconciler::startup_convergence::capture_target(self, app, clash)
                .await?;
        let (app, clash, profiles, content) = inputs.into_parts()?;
        Ok((target, app, clash, profiles, content))
    }

    pub async fn startup_target_identity(&self) -> anyhow::Result<String> {
        self.source_transaction()
            .startup_target_identity(self.profiles_dir.as_ref())
            .await
    }

    pub async fn unresolved_startup_target_identity(&self) -> Option<String> {
        self.source_transaction()
            .unresolved_startup_target_identity()
            .await
    }

    pub fn startup_source_identity(
        &self,
        profiles: Option<&Arc<chimera_config::profile::Profiles>>,
    ) -> anyhow::Result<String> {
        self.source_transaction().startup_source_identity(profiles)
    }

    /// The ref source transition: a checked target is persisted before any
    /// running Core mutation. Only CoreLifecycle owns the later apply; no
    /// independent actor or second runtime writer is spawned by this path.
    #[cfg(any(test, feature = "test-support"))]
    pub async fn patch_application_config(
        &self,
        patch: ChimeraAppConfigPatch,
        service_connected: bool,
    ) -> anyhow::Result<Vec<crate::client::mutation_outcome::Degradation>> {
        Ok(self
            .patch_application_config_with_result(patch, service_connected)
            .await?
            .degradations)
    }

    /// Snapshot every committed source version before the legacy validation
    /// starts, without sending an RPC to a source writer blocked on this
    /// CoreLifecycle actor.
    pub fn committed_runtime_source_versions(
        &self,
    ) -> crate::client::reconciler::committed::SourceVersions {
        self.source_transaction()
            .committed_runtime_source_versions()
    }

    pub async fn patch_application_config_with_result(
        &self,
        patch: ChimeraAppConfigPatch,
        service_connected: bool,
    ) -> anyhow::Result<ApplicationPatchResult> {
        use crate::client::reconciler::source_transaction::ApplicationPatchCommit;
        match self
            .source_transaction()
            .commit_application_patch(
                patch,
                service_connected,
                async |candidate, connected, checked| {
                    self.check_application_candidate(candidate, connected, checked)
                        .await
                },
                self.allow_legacy_fixture,
            )
            .await?
        {
            ApplicationPatchCommit::Settled(result) => Ok(result),
            ApplicationPatchCommit::LegacyFixture {
                committed_version,
                expected_sources,
                candidate,
            } => {
                anyhow::ensure!(
                    self.allow_legacy_fixture,
                    "Application runtime commit requires the canonical Reconciler"
                );
                {
                    // Source publication is complete. Ref's committed-target reconciler
                    // always consumes the latest version; until the full actor is ported,
                    // fence this compatibility apply before and after CoreLifecycle work.
                    // Failure to read the source after commit is deferred, not rolled back.
                    let degradation = crate::client::reconciler::committed::apply_committed(
                        "application",
                        committed_version,
                        || async { self.application.get().await.map(|latest| latest.version) },
                        || {
                            crate::client::reconciler::committed::apply_with_dependency_fence(
                                crate::client::reconciler::committed::SourceDomain::Application,
                                expected_sources,
                                || async { self.committed_runtime_source_versions() },
                                || self.reconcile_application(candidate, service_connected),
                            )
                        },
                    )
                    .await;
                    if let Some(degradation) = degradation {
                        tracing::warn!(
                            code = %degradation.code,
                            message = %degradation.message,
                            "application source committed; runtime reconcile deferred"
                        );
                        Ok(ApplicationPatchResult {
                            degradations: vec![degradation],
                            notified_version: None,
                        })
                    } else {
                        Ok(ApplicationPatchResult {
                            degradations: Vec::new(),
                            notified_version: None,
                        })
                    }
                }
            }
        }
    }

    /// Independent ref-style advisory check. The document and managed bytes
    /// are frozen under the ProfileContentReader fence. An unsupported or
    /// unavailable checker is not proof that the candidate is valid.
    pub async fn check_application_candidate(
        &self,
        app: ChimeraAppConfig,
        service_connected: bool,
        use_checked: bool,
    ) -> anyhow::Result<Option<String>> {
        use crate::state::mutation::{DomainChange, RuntimeCandidate};

        if self.profiles.is_none() {
            // Only isolated test adapters may omit the authoritative Profiles
            // domain. Production must never silently waive a Core check.
            if self.allow_legacy_fixture {
                return Ok(None);
            }
            anyhow::bail!("Application preflight requires the typed Profiles source");
        }
        let candidate = RuntimeCandidate {
            background: None,
            change: DomainChange::Application {
                candidate: Arc::new(app.clone()),
            },
            staged: Default::default(),
        };
        if self.checked_gate.get().is_some() {
            return self
                .source_transaction()
                .check_candidate(candidate, use_checked)
                .await
                .expect("installed candidate gate is retained");
        }
        anyhow::ensure!(
            self.allow_legacy_fixture,
            "Application preflight requires the installed production CandidateCheck"
        );
        // Isolated legacy workflow tests have no canonical runtime session.
        crate::client::reconciler::legacy_check::check_domain_candidate(
            self.core.as_ref(),
            self.application.get_typed(),
            self.clash.get()?,
            self.profiles
                .as_ref()
                .expect("checked Profiles availability"),
            self.content_reader.as_ref(),
            candidate,
            service_connected,
            self.profiles_dir.as_ref(),
        )
        .await
        .map(|()| None)
        .map_err(anyhow::Error::new)
    }

    pub async fn reconcile_application(
        &self,
        app: ChimeraAppConfig,
        service_connected: bool,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.allow_legacy_fixture,
            "legacy application apply is only available to isolated fixtures"
        );
        let clash = self.clash.get()?;
        let Some(_profiles) = &self.profiles else {
            let target_core = app.core;
            let run_type = RunType::classify(app.enable_service_mode, service_connected);
            return self.core.reconcile(clash, target_core, run_type).await;
        };
        let (target, app, clash, profiles, staged_content) =
            self.capture_reconcile_committed_target(app, clash).await?;
        let target_core = app.core;
        let run_type = RunType::classify(app.enable_service_mode, service_connected);
        self.core
            .reconcile_profiles(
                clash,
                target_core,
                run_type,
                profiles,
                app,
                staged_content,
                Some(target),
            )
            .await
    }

    pub async fn reconcile_application_after_service_release(
        &self,
        operation_id: chimera_core_manager::OperationId,
        app: ChimeraAppConfig,
        expected_target: Option<&str>,
    ) -> anyhow::Result<()> {
        crate::client::reconciler::startup_convergence::reconcile_application_after_service_release(
            self,
            operation_id,
            self,
            self.allow_legacy_fixture,
            app,
            expected_target,
        )
        .await
    }

    pub async fn reconcile_profiles(
        &self,
        profiles: Arc<chimera_config::profile::Profiles>,
        staged_content: std::collections::BTreeMap<String, String>,
    ) -> anyhow::Result<()> {
        self.source_transaction()
            .reconcile_profiles(
                self.profiles_dir.as_ref(),
                || (self.legacy_service_connected)(),
                profiles,
                staged_content,
            )
            .await
    }

    pub async fn retry_deferred_profiles(
        &self,
        operation_id: chimera_core_manager::OperationId,
        expected_digest: &str,
    ) -> anyhow::Result<()> {
        crate::client::reconciler::convergence_executor::retry_deferred_profiles(
            self,
            operation_id,
            expected_digest,
        )
        .await
    }

    pub async fn legacy_retry_deferred_profiles(
        &self,
        inputs: RuntimeInputs,
        expected_digest: &str,
    ) -> anyhow::Result<()> {
        if !self.allow_legacy_fixture {
            let _ = (&inputs, expected_digest);
            Err(
                crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                    "deferred Profile retry requires the installed CandidateCheck",
                )
                .into(),
            )
        } else {
            let (app, clash, profiles, profile_content) =
                inputs.clone().into_parts().map_err(|error| {
                    anyhow::Error::new(
                    crate::client::reconciler::workflow_mutation::RuntimeCheckFailure::
                        candidate_unavailable(error.to_string()),
                )
                })?;
            let target_core = app.core;
            let run_type =
                RunType::classify(app.enable_service_mode, (self.legacy_service_connected)());
            self.core
                .validate_profile_runtime(
                    clash.clone(),
                    target_core,
                    run_type,
                    profiles.clone(),
                    app.clone(),
                    profile_content.clone(),
                )
                .await?;
            self.core
                .reconcile_profiles(
                    clash,
                    target_core,
                    run_type,
                    profiles,
                    app,
                    profile_content,
                    Some(expected_digest.to_owned()),
                )
                .await
        }
    }
}

impl CoreLifecycleWorkflow {
    pub async fn apply_checked_runtime(
        &self,
        operation_id: chimera_core_manager::OperationId,
        prepared: PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
        domain: crate::client::reconciler::committed::SourceDomain,
        version: u64,
        authority: Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>,
        interrupt_mode: bool,
    ) -> anyhow::Result<()> {
        crate::client::reconciler::apply_executor::apply_checked_runtime(
            self,
            operation_id,
            prepared,
            core_spec,
            domain,
            version,
            authority,
            interrupt_mode,
        )
        .await
    }

    /// Ref's prepared submission for an S2-selected and S3-proven Core owner.
    /// Startup and Service handoffs still use their explicit S2 transitions:
    /// a prepared submission may *not* select or retire a Core host.
    ///
    /// This returns None only before touching Core, when the canonical
    /// session or the selected Local owner is unavailable. A proven stopped
    /// Local owner has no old connections to interrupt; a live Local owner
    /// requires an instance-bound receipt; a prior selection may be unknown. After admission,
    /// all errors are returned to the one Actor as a real apply outcome;
    /// no second legacy submit may replay the candidate.
    pub async fn try_reconcile_prepared_local(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        inputs: &RuntimeInputs,
        run_type: RunType,
    ) -> Option<anyhow::Result<()>> {
        if run_type != RunType::Normal {
            return None;
        }
        self.try_reconcile_prepared_selected(operation_id, target, inputs, run_type)
            .await
    }

    /// The selected Service endpoint uses the same exact PreparedRuntime
    /// product and Core manager operation as Local. Only S2-proven Service
    /// readiness can authorize admission; no host selection occurs here.
    pub async fn try_reconcile_prepared_service(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        inputs: &RuntimeInputs,
    ) -> Option<anyhow::Result<()>> {
        self.try_reconcile_prepared_selected(operation_id, target, inputs, RunType::Service)
            .await
    }

    pub async fn try_reconcile_prepared_selected(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        inputs: &RuntimeInputs,
        run_type: RunType,
    ) -> Option<anyhow::Result<()>> {
        self.reconcile_prepared_selected_with_policy(operation_id, target, inputs, run_type, false)
            .await
    }

    pub async fn try_reconcile_deferred_prepared(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        inputs: &RuntimeInputs,
        run_type: RunType,
    ) -> Option<anyhow::Result<()>> {
        self.reconcile_prepared_selected_with_policy(operation_id, target, inputs, run_type, true)
            .await
    }

    async fn reconcile_prepared_selected_with_policy(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        inputs: &RuntimeInputs,
        run_type: RunType,
        deferred: bool,
    ) -> Option<anyhow::Result<()>> {
        crate::client::reconciler::apply_executor::reconcile_prepared_selected_with_policy(
            self,
            operation_id,
            target,
            inputs,
            run_type,
            deferred,
        )
        .await
    }
}

impl CoreLifecycleWorkflow {
    pub async fn planned_committed_round(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        host: ExecutionHost,
        trigger: Trigger,
    ) -> anyhow::Result<CommittedRound> {
        crate::client::reconciler::committed_round::planned_committed_round(
            self,
            operation_id,
            target,
            host,
            trigger,
        )
        .await
    }
}

impl CoreLifecycleWorkflow {
    pub async fn try_startup_prepared_selected(
        &self,
        operation_id: chimera_core_manager::OperationId,
        app: &ChimeraAppConfig,
        run_type: RunType,
    ) -> Option<anyhow::Result<()>> {
        crate::client::reconciler::startup_convergence::try_startup_prepared_selected(
            self,
            operation_id,
            app,
            run_type,
        )
        .await
    }

    pub async fn recover_committed_startup(
        &self,
        operation_id: chimera_core_manager::OperationId,
        observed: &CoreStatusSnapshot,
    ) -> Option<anyhow::Result<()>> {
        crate::client::reconciler::startup_convergence::recover_committed_startup(
            self,
            operation_id,
            observed,
        )
        .await
    }

    pub async fn startup_reconcile_application(
        &self,
        operation_id: chimera_core_manager::OperationId,
        app: ChimeraAppConfig,
        service_connected: bool,
    ) -> anyhow::Result<()> {
        let selected = if service_connected {
            RunType::Service
        } else {
            RunType::Normal
        };
        let result = if let Some(result) = self
            .try_startup_prepared_selected(operation_id, &app, selected)
            .await
        {
            result
        } else if self.canonical_convergence_session() {
            Err(
                crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                    "startup lost the prepared candidate or selected owner proof",
                )
                .into(),
            )
        } else if self.allow_legacy_fixture {
            self.reconcile_application(app, service_connected).await
        } else {
            Err(
                crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                    "startup requires the installed Reconciler preparation session",
                )
                .into(),
            )
        };
        self.refresh_service_recovery_host().await;
        result
    }

    pub async fn startup_reconcile_application_after_service_release(
        &self,
        operation_id: chimera_core_manager::OperationId,
        app: ChimeraAppConfig,
        expected_target: Option<&str>,
    ) -> anyhow::Result<()> {
        let result = self
            .reconcile_application_after_service_release(operation_id, app, expected_target)
            .await;
        self.refresh_service_recovery_host().await;
        result
    }

    /// Upstream Step::FallBackToLocal, adapted to Chimera's existing host
    /// transition owner. A rejected Service target may fall back only after a
    /// stable Stopped observation and an instance-bound Service release. The
    /// Local apply re-captures committed inputs rather than replaying the old
    /// pre-commit candidate. No second host controller is created here.
    pub async fn fallback_after_service_refusal(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        refusal: anyhow::Error,
    ) -> anyhow::Result<()> {
        crate::client::reconciler::convergence_executor::fallback_after_service_refusal(
            self,
            operation_id,
            target,
            refusal,
        )
        .await
    }
}

impl CoreLifecycleWorkflow {
    pub async fn reconcile_with_trigger(
        &self,
        operation_id: chimera_core_manager::OperationId,
        trigger: Trigger,
    ) -> anyhow::Result<()> {
        crate::client::reconciler::convergence_executor::reconcile_with_trigger(
            self,
            operation_id,
            trigger,
        )
        .await
    }
}

#[async_trait::async_trait]
impl crate::client::reconciler::convergence_executor::ConvergenceHost for CoreLifecycleWorkflow {
    fn convergence_clash(&self) -> anyhow::Result<chimera_config::clash::config::ClashConfig> {
        self.convergence_clash()
    }
    fn convergence_profiles_version(&self) -> Option<u64> {
        self.convergence_profiles_version()
    }
    fn legacy_service_connected(&self) -> bool {
        (self.legacy_service_connected)()
    }
    async fn capture_committed_profile_inputs_for(
        &self,
        app: chimera_config::application::ChimeraAppConfig,
        clash: chimera_config::clash::config::ClashConfig,
    ) -> anyhow::Result<RuntimeInputs> {
        self.capture_committed_profile_inputs_for(app, clash).await
    }
    async fn try_reconcile_prepared_local(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        inputs: &RuntimeInputs,
        run_type: RunType,
    ) -> Option<anyhow::Result<()>> {
        self.try_reconcile_prepared_local(operation_id, target, inputs, run_type)
            .await
    }
    async fn try_reconcile_prepared_service(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        inputs: &RuntimeInputs,
    ) -> Option<anyhow::Result<()>> {
        self.try_reconcile_prepared_service(operation_id, target, inputs)
            .await
    }
    async fn try_reconcile_deferred_prepared(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        inputs: &RuntimeInputs,
        run_type: RunType,
    ) -> Option<anyhow::Result<()>> {
        self.try_reconcile_deferred_prepared(operation_id, target, inputs, run_type)
            .await
    }
    async fn legacy_retry_deferred_profiles(
        &self,
        inputs: RuntimeInputs,
        expected_digest: &str,
    ) -> anyhow::Result<()> {
        self.legacy_retry_deferred_profiles(inputs, expected_digest)
            .await
    }
    async fn try_begin_service_transition(
        &self,
    ) -> anyhow::Result<Box<dyn crate::client::core_lifecycle::ports::ServiceTransitionLease>> {
        self.try_begin_service_transition().await
    }
    async fn refresh_service_recovery_host(&self) {
        self.refresh_service_recovery_host().await
    }
}

#[async_trait::async_trait]
impl crate::client::reconciler::startup_executor::StartupHost for CoreLifecycleWorkflow {
    type Core = dyn crate::client::core_lifecycle::ports::CoreLifecyclePort;
    fn core(&self) -> &Self::Core {
        self.core.as_ref()
    }
    fn startup_application_config(&self) -> chimera_config::application::ChimeraAppConfig {
        self.application.get_typed()
    }
    fn startup_failed_generation(&self) -> u64 {
        self.startup_failed_generation()
    }
    fn set_startup_failed_generation(&self, generation: u64) {
        self.set_startup_failed_generation(generation);
    }
    fn canonical_convergence_session(&self) -> bool {
        CoreLifecycleWorkflow::canonical_convergence_session(self)
    }
    fn progress(&self) -> &parking_lot::Mutex<crate::client::reconciler::state::RuntimeProgress> {
        self.convergence_progress()
    }
    async fn fallback_after_service_refusal(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        refusal: anyhow::Error,
    ) -> anyhow::Result<()> {
        CoreLifecycleWorkflow::fallback_after_service_refusal(self, operation_id, target, refusal)
            .await
    }
    async fn startup_service_command_settled(&self) -> bool {
        self.startup_service_command_settled().await
    }
    async fn service_evidence(&self) -> (ServiceEvidence, u64) {
        CoreLifecycleWorkflow::service_evidence(self).await
    }
    async fn startup_select_execution_host(
        &self,
        host: crate::actor_v2::endpoint::ExecutionHost,
    ) -> anyhow::Result<()> {
        self.startup_select_execution_host(host).await
    }
    async fn startup_target_identity(&self) -> anyhow::Result<String> {
        CoreLifecycleWorkflow::startup_target_identity(self).await
    }
    async fn recover_committed_startup(
        &self,
        operation_id: chimera_core_manager::OperationId,
        observed: &CoreStatusSnapshot,
    ) -> Option<anyhow::Result<()>> {
        CoreLifecycleWorkflow::recover_committed_startup(self, operation_id, observed).await
    }
    async fn startup_reconcile_application(
        &self,
        operation_id: chimera_core_manager::OperationId,
        app: chimera_config::application::ChimeraAppConfig,
        service_connected: bool,
    ) -> anyhow::Result<()> {
        CoreLifecycleWorkflow::startup_reconcile_application(
            self,
            operation_id,
            app,
            service_connected,
        )
        .await
    }
    async fn release_service_owner(&self) -> Result<ServiceEvidence, String> {
        CoreLifecycleWorkflow::release_service_owner(self).await
    }
    async fn startup_reconcile_application_after_service_release(
        &self,
        operation_id: chimera_core_manager::OperationId,
        app: chimera_config::application::ChimeraAppConfig,
        expected_target: Option<&str>,
    ) -> anyhow::Result<()> {
        CoreLifecycleWorkflow::startup_reconcile_application_after_service_release(
            self,
            operation_id,
            app,
            expected_target,
        )
        .await
    }
    fn service_recovery_blocks_handoff(&self) -> bool {
        CoreLifecycleWorkflow::service_recovery_blocks_handoff(self)
    }
}

impl crate::client::reconciler::apply_executor::ApplyHost for CoreLifecycleWorkflow {
    fn convergence_authority(
        &self,
    ) -> Option<&dyn crate::client::reconciler::authority::RuntimeSourceAuthority> {
        CoreLifecycleWorkflow::convergence_authority(self)
    }
    fn convergence_candidate_check(
        &self,
    ) -> Option<&crate::client::reconciler::check::CandidateCheck> {
        CoreLifecycleWorkflow::convergence_candidate_check(self)
    }
    fn stage_prepared_outcome(&self, outcome: Option<ApplyOutcome>) {
        CoreLifecycleWorkflow::stage_prepared_outcome(self, outcome);
    }
    fn stage_connection_effect(&self, effect: CheckedConnectionEffect) {
        CoreLifecycleWorkflow::stage_connection_effect(self, effect);
    }
}

impl CoreLifecycleWorkflow {
    pub async fn service_release_observation(&self) -> ReleaseObservation {
        crate::client::reconciler::release::service_release_observation(self, self).await
    }

    pub async fn maintain_service_release(&self) -> anyhow::Result<()> {
        crate::client::reconciler::release::maintain_release_for_host(self, self).await
    }
}

impl CoreLifecycleWorkflow {
    pub async fn verified_applied_runtime(&self, observed: &CoreStatusSnapshot) -> bool {
        crate::client::reconciler::proof::verified_applied_runtime(
            self.core.as_ref(),
            || self.startup_target_identity(),
            observed,
        )
        .await
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub type Command = super::command::Command<crate::client::system_proxy::SystemProxyClient>;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub type Command = super::command::Command<()>;

impl CoreLifecycleWorkflow {
    pub async fn execute_command(
        &self,
        operation_id: chimera_core_manager::OperationId,
        command: Command,
    ) -> anyhow::Result<()> {
        super::executor::execute(self, operation_id, command, &mut ()).await
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    async fn disable_stale_system_proxy(
        &self,
        system_proxy: crate::client::system_proxy::SystemProxyClient,
        expected_port: u16,
        expected_core_state_changed_at: i64,
        desired_before: bool,
        original: chimera_contracts::system_proxy::OsProxyConfig,
        notifications: Arc<dyn crate::client::effects::ports::CommitNotifications>,
        persist_legacy_mirror: Arc<dyn Fn() -> anyhow::Result<()> + Send + Sync>,
    ) -> Result<(), crate::client::system_proxy::SystemProxyActionError> {
        crate::client::core_lifecycle::stale_proxy::StaleProxyAction {
            core: self.core.as_ref(),
            application: &self.application,
            clash: &self.clash,
        }
        .disable_stale_system_proxy(
            system_proxy,
            expected_port,
            expected_core_state_changed_at,
            desired_before,
            original,
            notifications,
            persist_legacy_mirror,
        )
        .await
    }
}

#[async_trait::async_trait]
impl crate::client::reconciler::application_workflow::ProfileRuntime for CoreLifecycleWorkflow {
    fn status(&self) -> crate::client::reconciler::mailbox::CoreLifecycleStatus {
        crate::client::reconciler::mailbox::CoreLifecycleStatus {
            uncertain: self.core.outcome_uncertain() || self.startup_owner_unproven(),
            ..Default::default()
        }
    }

    async fn core_status(&self) -> anyhow::Result<CoreStatusSnapshot> {
        self.core.status().await
    }

    async fn effect_port_binding(
        &self,
    ) -> Option<chimera_config::runtime::executor::ResolvedPortBindings> {
        CoreLifecycleWorkflow::effect_port_binding(self).await
    }

    async fn capture_profile_inputs(
        &self,
        profiles: Arc<chimera_config::profile::Profiles>,
        staged_content: std::collections::BTreeMap<String, String>,
    ) -> anyhow::Result<crate::client::reconciler::inputs::RuntimeInputs> {
        self.capture_profile_inputs_for(
            self.application.get_typed(),
            self.clash.get()?,
            profiles,
            staged_content,
        )
        .await
    }

    async fn observe_runtime_baseline(
        &self,
    ) -> anyhow::Result<crate::client::reconciler::workflow_mutation::KnownRuntimeState> {
        self.core.observe_runtime_baseline().await
    }

    async fn restore_runtime_baseline(
        &self,
        baseline: &crate::client::reconciler::workflow_mutation::KnownRuntimeState,
    ) -> anyhow::Result<()> {
        self.core.restore_runtime_baseline(baseline).await
    }

    async fn validate_profile_runtime(
        &self,
        inputs: crate::client::reconciler::inputs::RuntimeInputs,
    ) -> anyhow::Result<crate::client::reconciler::workflow_mutation::CheckRecord> {
        CoreLifecycleWorkflow::validate_profile_runtime(self, inputs).await
    }

    async fn prepare_profile_runtime(
        &self,
        inputs: crate::client::reconciler::inputs::RuntimeInputs,
        operation_id: &chimera_core_manager::OperationId,
    ) -> anyhow::Result<(
        crate::client::reconciler::workflow_mutation::AppliedCandidate,
        crate::client::reconciler::workflow_mutation::CheckRecord,
    )> {
        CoreLifecycleWorkflow::prepare_profile_runtime(self, inputs, operation_id, || {
            (self.legacy_service_connected)()
        })
        .await
    }

    async fn confirm_profile_runtime(
        &self,
        operation_id: &chimera_core_manager::OperationId,
        candidate: crate::client::reconciler::workflow_mutation::AppliedCandidate,
    ) -> anyhow::Result<()> {
        CoreLifecycleWorkflow::confirm_profile_runtime(self, operation_id, candidate).await
    }

    async fn try_release_service_owner(&self) -> std::result::Result<(), String> {
        CoreLifecycleWorkflow::try_release_service_owner(self)
            .await
            .map(|_| ())
    }

    async fn discard_profile_runtime(&self, operation_id: &chimera_core_manager::OperationId) {
        CoreLifecycleWorkflow::discard_profile_runtime(self, operation_id).await
    }

    async fn reconcile_profiles(
        &self,
        profiles: Arc<chimera_config::profile::Profiles>,
        staged_content: std::collections::BTreeMap<String, String>,
    ) -> anyhow::Result<()> {
        CoreLifecycleWorkflow::reconcile_profiles(self, profiles, staged_content).await
    }

    fn request_runtime_rebuild(&self) {
        // The owning RuntimeReconcilerActor schedules dirty work after this
        // mutation releases the serialized execution domain.
    }
}

#[async_trait::async_trait]
impl crate::client::core_lifecycle::executor::LifecycleHost for CoreLifecycleWorkflow {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    type SystemProxy = crate::client::system_proxy::SystemProxyClient;
    #[cfg(any(target_os = "android", target_os = "ios"))]
    type SystemProxy = ();
    type ExtensionState = ();
    async fn replacement_intent(
        &self,
        target: chimera_config::application::ClashCore,
    ) -> anyhow::Result<Arc<crate::actor_v2::intent::RuntimeIntent>> {
        let mut candidate = self.application.get_typed();
        candidate.core = target;
        self.checked_gate
            .get()
            .ok_or_else(|| anyhow::anyhow!("runtime preparation unavailable"))?
            .replacement_intent(candidate, self.clash.get()?)
            .await
    }
    fn application_config(&self) -> ChimeraAppConfig {
        self.application.get_typed()
    }
    fn mode_interruption_enabled(&self) -> anyhow::Result<bool> {
        Ok(self.clash.get()?.break_connection.on_mode_change)
    }
    fn core(&self) -> &dyn CoreLifecyclePort {
        self.core.as_ref()
    }
    fn installer(&self) -> &dyn BinaryInstaller {
        self.installer.as_ref()
    }
    fn service_recovery(&self) -> &parking_lot::Mutex<ServiceRecovery> {
        &self.recovery
    }
    fn progress(&self) -> &parking_lot::Mutex<RuntimeProgress> {
        &self.progress
    }
    fn clear_round_effects(&self) {
        CoreLifecycleWorkflow::clear_round_effects(self);
    }
    fn canonical_convergence_session(&self) -> bool {
        self.canonical_convergence_session()
    }
    async fn reconcile_with_trigger(
        &self,
        operation_id: chimera_core_manager::OperationId,
        trigger: Trigger,
    ) -> anyhow::Result<()> {
        self.reconcile_with_trigger(operation_id, trigger).await
    }
    async fn apply_checked_runtime(
        &self,
        operation_id: chimera_core_manager::OperationId,
        prepared: PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
        domain: crate::client::reconciler::committed::SourceDomain,
        version: u64,
        authority: Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>,
        interrupt_mode: bool,
    ) -> anyhow::Result<()> {
        self.apply_checked_runtime(
            operation_id,
            prepared,
            core_spec,
            domain,
            version,
            authority,
            interrupt_mode,
        )
        .await
    }
    async fn retry_deferred_profiles(
        &self,
        operation_id: chimera_core_manager::OperationId,
        digest: &str,
    ) -> anyhow::Result<()> {
        self.retry_deferred_profiles(operation_id, digest).await
    }
    async fn reconcile_profiles(
        &self,
        profiles: Arc<chimera_config::profile::Profiles>,
        staged_content: std::collections::BTreeMap<String, String>,
    ) -> anyhow::Result<()> {
        self.reconcile_profiles(profiles, staged_content).await
    }
    async fn patch_application_config_with_result(
        &self,
        patch: ChimeraAppConfigPatch,
        service_connected: bool,
    ) -> anyhow::Result<ApplicationPatchResult> {
        self.patch_application_config_with_result(patch, service_connected)
            .await
    }
    async fn maintain_service_release(&self) -> anyhow::Result<()> {
        self.maintain_service_release().await
    }
    async fn report_service_endpoint_down(
        &self,
        transition: &mut dyn ServiceTransitionLease,
    ) -> anyhow::Result<bool> {
        CoreLifecycleWorkflow::report_service_endpoint_down(self, transition).await
    }
    fn record_service_reconnected(&self) {
        self.service_recovery_reconnected
            .store(true, Ordering::Release);
    }
    async fn refresh_service_recovery_host(&self) {
        CoreLifecycleWorkflow::refresh_service_recovery_host(self).await
    }
    async fn execute_extension(
        &self,
        command: Command,
        #[allow(unused_variables)] _extension_state: &mut Self::ExtensionState,
    ) -> anyhow::Result<()> {
        match command {
            Command::StartupReconcile { .. }
            | Command::RecoverStartup { .. }
            | Command::RetryStartup { .. }
            | Command::FollowService { .. } => {
                anyhow::bail!("startup commands must be handled by ApplicationWorkflow")
            }
            Command::CacheStartupUnsettled { .. } => {
                anyhow::bail!("an unsettled startup report must be cached by ApplicationWorkflow")
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Command::DisableStaleSystemProxy {
                system_proxy,
                expected_port,
                expected_core_state_changed_at,
                desired_before,
                original,
                notifications,
                persist_legacy_mirror,
            } => self
                .disable_stale_system_proxy(
                    system_proxy,
                    expected_port,
                    expected_core_state_changed_at,
                    desired_before,
                    original,
                    notifications,
                    persist_legacy_mirror,
                )
                .await
                .map_err(anyhow::Error::new),

            _ => anyhow::bail!("command must be handled by the application workflow"),
        }
    }
}

#[async_trait::async_trait]
impl crate::client::reconciler::application_workflow::ApplicationLifecycleHost
    for CoreLifecycleWorkflow
{
    fn startup_owner_unproven_handle(&self) -> Arc<std::sync::atomic::AtomicBool> {
        CoreLifecycleWorkflow::startup_owner_unproven_handle(self)
    }
    fn outcome_uncertain(&self) -> bool {
        CoreLifecycleWorkflow::outcome_uncertain(self)
    }
    async fn service_endpoint_recovery_due(&self) -> bool {
        CoreLifecycleWorkflow::service_endpoint_recovery_due(self).await
    }
}

#[async_trait::async_trait]
impl crate::client::reconciler::application_command::ApplicationCommandHost
    for CoreLifecycleWorkflow
{
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    type SystemProxy = crate::client::system_proxy::SystemProxyClient;
    #[cfg(any(target_os = "android", target_os = "ios"))]
    type SystemProxy = ();

    async fn execute_lower(
        &self,
        operation_id: chimera_core_manager::OperationId,
        command: Command,
    ) -> anyhow::Result<()> {
        self.execute_command(operation_id, command).await
    }
    async fn effect_port_binding(
        &self,
    ) -> Option<chimera_config::runtime::executor::ResolvedPortBindings> {
        CoreLifecycleWorkflow::effect_port_binding(self).await
    }
    fn take_service_recovery_reconnected(&self) -> bool {
        self.take_service_recovery_reconnected()
    }
}

#[async_trait::async_trait]
impl crate::client::reconciler::startup_transaction::StartupTransactionHost
    for CoreLifecycleWorkflow
{
    async fn unresolved_startup_target_identity(&self) -> Option<String> {
        CoreLifecycleWorkflow::unresolved_startup_target_identity(self).await
    }
}
