//! Shared CoreLifecycle execution over the existing source and host ports.
//! Production and fixture callers use one state and one convergence implementation.
use super::command::ApplicationPatchResult;
#[cfg(feature = "test-support")]
use super::status::CoreStatusSnapshot;
use super::{CoreLifecycleWorkflow, status::RunType};
use crate::client::reconciler::{
    inputs::RuntimeInputs, plan::Trigger, release::ReleaseObservation,
};
use chimera_config::application::{ChimeraAppConfig, ChimeraAppConfigPatch};

use std::sync::Arc;
impl CoreLifecycleWorkflow {
    pub(super) async fn replacement_intent(
        &self,
        target: chimera_config::application::ClashCore,
    ) -> anyhow::Result<Arc<crate::actor_v2::intent::RuntimeIntent>> {
        let mut candidate = self.application.snapshot().state;
        candidate.core = target;
        self.checked_gate
            .get()
            .ok_or_else(|| anyhow::anyhow!("runtime preparation unavailable"))?
            .replacement_intent(candidate, self.clash.snapshot().state)
            .await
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
        let (target, inputs) = self.capture_target(app, clash).await?;
        let (app, clash, profiles, content) = inputs.into_parts()?;
        Ok((target, app, clash, profiles, content))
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
    pub async fn patch_application_config_with_result(
        &self,
        patch: ChimeraAppConfigPatch,
        service_connected: bool,
    ) -> anyhow::Result<ApplicationPatchResult> {
        use crate::client::reconciler::source_transaction::ApplicationPatchCommit;
        match self
            .commit_application_patch(patch, service_connected)
            .await?
        {
            ApplicationPatchCommit::Settled(result) => Ok(result),
            #[cfg(any(test, feature = "test-support"))]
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
                    let degradation = crate::client::reconciler::committed::apply_committed(
                        "application",
                        committed_version,
                        || async { anyhow::Ok(*self.application.load().version) },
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
        if let Some(gate) = self.checked_gate.get() {
            if use_checked {
                return gate
                    .check_with_receipt(candidate)
                    .await
                    .map(Some)
                    .map_err(anyhow::Error::new);
            }
            // Host transitions replan instead of queuing a direct checked apply.
            return gate
                .validate_only(candidate)
                .await
                .map(|()| None)
                .map_err(anyhow::Error::new);
        }
        #[cfg(not(any(test, feature = "test-support")))]
        {
            anyhow::bail!("Application preflight requires the installed production CandidateCheck")
        }
        #[cfg(any(test, feature = "test-support"))]
        {
            anyhow::ensure!(
                self.allow_legacy_fixture,
                "Application preflight requires the installed production CandidateCheck"
            );
            // Isolated legacy workflow tests have no canonical runtime session.
            crate::client::reconciler::legacy_check::check_domain_candidate(
                self.core.as_ref(),
                self.application.snapshot().state,
                self.clash.snapshot().state,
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
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn reconcile_application(
        &self,
        app: ChimeraAppConfig,
        service_connected: bool,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.allow_legacy_fixture,
            "legacy application apply is only available to isolated fixtures"
        );
        let clash = self.clash.snapshot().state;
        let Some(_profiles) = &self.profiles else {
            let target_core = app.core;
            let run_type = RunType::classify(app.enable_service_mode, service_connected);
            return self
                .core
                .reconcile_with_profile_source(clash, target_core, run_type, None, None, false)
                .await;
        };
        let (target, app, clash, profiles, staged_content) =
            self.capture_reconcile_committed_target(app, clash).await?;
        let target_core = app.core;
        let run_type = RunType::classify(app.enable_service_mode, service_connected);
        self.core
            .reconcile_with_profile_source(
                clash,
                target_core,
                run_type,
                Some((profiles, app, staged_content)),
                Some(target),
                false,
            )
            .await
    }

    #[cfg(any(test, feature = "test-support"))]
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
            let run_type = RunType::classify(
                app.enable_service_mode,
                self.service_usable_now() == Some(true),
            );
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
                .reconcile_with_profile_source(
                    clash,
                    target_core,
                    run_type,
                    Some((profiles, app, profile_content)),
                    Some(expected_digest.to_owned()),
                    false,
                )
                .await
        }
    }
}

impl CoreLifecycleWorkflow {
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
}

impl CoreLifecycleWorkflow {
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
        } else {
            #[cfg(any(test, feature = "test-support"))]
            if self.allow_legacy_fixture {
                let result = self.reconcile_application(app, service_connected).await;
                self.refresh_service_recovery_host().await;
                return result;
            }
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
}

impl AsRef<CoreLifecycleWorkflow> for CoreLifecycleWorkflow {
    fn as_ref(&self) -> &CoreLifecycleWorkflow {
        self
    }
}

impl CoreLifecycleWorkflow {
    pub async fn service_release_observation(&self) -> ReleaseObservation {
        crate::client::reconciler::release::service_release_observation(self).await
    }

    pub async fn maintain_service_release(&self) -> anyhow::Result<()> {
        use crate::client::reconciler::{
            decision::same_core_status,
            release::{observation, same_release_owner},
        };
        use chimera_ipc::api::status::CoreState;
        let before = self.core_status().await?;
        anyhow::ensure!(
            self.service_release_observation().await == ReleaseObservation::Owed,
            "Service daemon release is not authorized by a verified Local owner"
        );
        let (service_before, generation_before) = self.service_evidence().await;
        anyhow::ensure!(
            observation(false, true, &service_before) == ReleaseObservation::Owed,
            "Service daemon stopped-owner evidence was lost before release"
        );
        anyhow::ensure!(
            self.startup_service_command_settled().await && !self.outcome_uncertain(),
            "Service release requires a settled owner"
        );
        #[cfg(any(test, feature = "test-support"))]
        let mut lease = self.try_begin_service_transition().await?;
        let local_now = self.core_status().await?;
        anyhow::ensure!(
            same_core_status(&before, &local_now) && matches!(local_now.state, CoreState::Running),
            "Local Core instance changed before the queued Service release was admitted"
        );
        anyhow::ensure!(
            self.service_release_observation().await == ReleaseObservation::Owed,
            "Service owner evidence changed before release"
        );
        let (service_now, generation_now) = self.service_evidence().await;
        anyhow::ensure!(
            same_release_owner(
                &service_before,
                generation_before,
                &service_now,
                generation_now,
            ),
            "Service daemon owner or readiness generation changed before the queued release"
        );
        // This is maintenance, not a user stop. Do not submit another runtime.
        if let Some(core) = &self.shared_core {
            let mut core = core.lock().await;
            self.execute_service(&mut core, super::ServiceOperation::Stop)
                .await?;
            anyhow::ensure!(core.daemon_not_running().await?, "Service is still running");
        } else {
            #[cfg(not(any(test, feature = "test-support")))]
            anyhow::bail!("Service release requires a Core owner");
            #[cfg(any(test, feature = "test-support"))]
            {
                self.recovery.lock().suppress();
                let lease = lease
                    .as_deref_mut()
                    .ok_or_else(|| anyhow::anyhow!("missing fixture transition"))?;
                lease.stop_daemon().await?;
                lease.confirm_stopped().await?;
            }
        }
        let (after, _) = self.service_evidence().await;
        anyhow::ensure!(
            matches!(
                after,
                crate::client::reconciler::service_evidence::ServiceEvidence::Absent { .. }
            ),
            "Service stop was acknowledged but a fresh probe did not prove daemon shutdown: {after:?}"
        );
        let current = self.core_status().await?;
        anyhow::ensure!(
            same_core_status(&before, &current) && matches!(current.state, CoreState::Running),
            "Local Core changed while retiring the Service daemon"
        );

        self.refresh_service_recovery_host().await;
        Ok(())
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub type Command = super::command::Command<crate::client::system_proxy::SystemProxyClient>;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub type Command = super::command::Command<()>;

impl CoreLifecycleWorkflow {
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

#[cfg(feature = "test-support")]
#[async_trait::async_trait]
impl crate::client::reconciler::application_workflow::ProfileRuntime for CoreLifecycleWorkflow {
    fn status(&self) -> crate::client::reconciler::mailbox::CoreLifecycleStatus {
        crate::client::reconciler::mailbox::CoreLifecycleStatus {
            uncertain: self.outcome_uncertain() || self.startup_owner_unproven(),
            ..Default::default()
        }
    }

    async fn core_status(&self) -> anyhow::Result<CoreStatusSnapshot> {
        self.core_status().await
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
            self.application.snapshot().state,
            self.clash.snapshot().state,
            profiles,
            staged_content,
        )
        .await
    }

    async fn observe_runtime_baseline(
        &self,
    ) -> anyhow::Result<crate::client::reconciler::workflow_mutation::KnownRuntimeState> {
        self.observe_runtime_baseline().await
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
            self.service_usable_now() == Some(true)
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
    fn lifecycle(&self) -> &CoreLifecycleWorkflow {
        self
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

#[cfg(feature = "test-support")]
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
    ) -> anyhow::Result<bool> {
        super::executor::execute(self, operation_id, command, &mut ()).await
    }
    async fn effect_port_binding(
        &self,
    ) -> Option<chimera_config::runtime::executor::ResolvedPortBindings> {
        CoreLifecycleWorkflow::effect_port_binding(self).await
    }
}
