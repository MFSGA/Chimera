//! Committed startup S3/S4 convergence through the existing selected owner.
//! No new actor, lease, or runtime product writer is created.
use super::{
    attempt::CommittedTargetAdvanced, decision::same_core_status, inputs::RuntimeInputs,
    plan::Trigger, startup::CommittedRound,
};
use crate::client::core_lifecycle::{
    CoreLifecycleWorkflow,
    status::{CoreStatusSnapshot, RunType},
};
use chimera_config::{application::ChimeraAppConfig, clash::config::ClashConfig};
use chimera_contracts::execution_host::ExecutionHost;

impl CoreLifecycleWorkflow {
    /// Capture one committed target with its frozen content (including read
    /// errors), as ref does when beginning a reconcile round. Only the legacy
    /// inline-build boundary needs to convert these inputs into staged strings.
    pub async fn capture_target(
        &self,
        app: ChimeraAppConfig,
        clash: ClashConfig,
    ) -> anyhow::Result<(String, RuntimeInputs)> {
        let inputs = if let Some(gate) = self.checked_gate.get() {
            use crate::state::mutation::impact::{application_target, clash_target};
            let inputs =
                super::workflow::RuntimeReconciler::begin_round(self, &gate.preparation).await?;
            // A handoff may already have been planned against the caller's
            // selection. Never silently substitute a different target.
            if application_target(&inputs.app) != application_target(&app)
                || clash_target(&inputs.clash) != clash_target(&clash)
            {
                return Err(CommittedTargetAdvanced.into());
            }
            inputs
        } else {
            self.capture_committed_profile_inputs_for(app, clash)
                .await?
        };
        let target = inputs.checked_target_key()?;
        Ok((target, inputs))
    }
}

impl CoreLifecycleWorkflow {
    /// Startup S2/S3 established and, if necessary, retired the Local Core
    /// before reaching here. Reuse the exact committed-source preparation
    /// instead of the old inline YAML construction whenever the sole Core
    /// owner and authoritative source reader are available.
    pub async fn try_startup_prepared_selected(
        &self,
        operation_id: chimera_core_manager::OperationId,
        app: &ChimeraAppConfig,
        run_type: RunType,
    ) -> Option<anyhow::Result<()>> {
        if !self.canonical_convergence_session() || self.source_authority.as_deref().is_none() {
            return None;
        }
        let clash = self.clash.snapshot().state;
        let (target, inputs) = match self.capture_target(app.clone(), clash).await {
            Ok(committed) => committed,
            Err(error) => return Some(Err(error)),
        };
        match run_type {
            RunType::Normal => {
                self.try_reconcile_prepared_local(operation_id, &target, &inputs, run_type)
                    .await
            }
            RunType::Service => {
                self.try_reconcile_prepared_service(operation_id, &target, &inputs)
                    .await
            }
            RunType::Elevated => None,
        }
    }
}

impl CoreLifecycleWorkflow {
    /// Recovery after S2 proved the selected owner. Reuse the normal ref
    /// committed S3/S4 planner, without a new lease or host selection.
    /// None is reserved for the pre-canonical compatibility path.
    pub async fn recover_committed_startup(
        &self,
        operation_id: chimera_core_manager::OperationId,
        observed: &CoreStatusSnapshot,
    ) -> Option<anyhow::Result<()>> {
        if !self.canonical_convergence_session()
            || self.source_authority.as_deref().is_none()
            || observed.run_type == RunType::Elevated
            || observed.state_changed_at == 0
        {
            return None;
        }
        let selected_host = crate::client::reconciler::proof::host_for(observed.run_type);
        let result = async {
            let clash = self.clash.snapshot().state;
            let (target, inputs) = self
                .capture_target(self.application.snapshot().state, clash)
                .await?;
            if !same_core_status(observed, &self.core_status().await?) {
                return Err(
                    crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                        "the S2-proven owner changed before startup convergence",
                    )
                    .into(),
                );
            }
            let result = match self
                .planned_committed_round(operation_id, &target, selected_host, Trigger::Startup)
                .await?
            {
                CommittedRound::Settled(result) => result,
                CommittedRound::Apply => {
                    self.progress
                        .lock()
                        .allow(&target, selected_host, Trigger::Startup)?;
                    self.progress.lock().stage(target.clone(), selected_host);
                    self.reconcile_prepared_selected_with_policy(
                        operation_id,
                        &target,
                        &inputs,
                        observed.run_type,
                        false,
                    )
                    .await
                    .unwrap_or_else(|| {
                        Err(
                        crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            "the S4-admitted startup candidate lost its owner or source proof",
                        )
                        .into(),
                    )
                    })
                }
                CommittedRound::LegacyRecovery => Err(
                    crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                        "canonical startup recovery has no settled S3/S4 plan",
                    )
                    .into(),
                ),
            };
            if self.startup_target_identity().await? != target {
                return Err(CommittedTargetAdvanced.into());
            }
            result
        }
        .await;
        if result.is_err() {
            self.progress.lock().invalidate_selection();
        }
        self.refresh_service_recovery_host().await;
        Some(result)
    }
}

impl CoreLifecycleWorkflow {
    /// The caller holds the original transition lease and has already proved Service release.
    pub async fn reconcile_application_after_service_release(
        &self,
        operation_id: chimera_core_manager::OperationId,
        app: ChimeraAppConfig,
        expected_target: Option<&str>,
    ) -> anyhow::Result<()> {
        // The earlier rejected Service candidate is not the Local fallback's
        // terminal; a second admitted Core command must supersede its verdict.
        self.take_terminal();
        use crate::client::reconciler::attempt::{
            CommittedTargetAdvanced, OwnershipTransitionPending,
        };
        if let Some(expected) = expected_target
            && self.startup_target_identity().await? != expected
        {
            return Err(CommittedTargetAdvanced.into());
        }
        let clash = self.clash.snapshot().state;
        #[cfg(any(test, feature = "test-support"))]
        if self.allow_legacy_fixture && self.profiles.is_none() {
            if let Some(target) = expected_target {
                self.progress
                    .lock()
                    .stage(target.to_owned(), ExecutionHost::Local);
            }
            return self
                .core
                .reconcile_with_profile_source(
                    clash,
                    app.core,
                    crate::client::core_lifecycle::status::RunType::Normal,
                    None,
                    None,
                    true,
                )
                .await;
        }
        anyhow::ensure!(
            self.canonical_convergence_session() || self.allow_legacy_fixture,
            "Service release requires the canonical Reconciler"
        );
        let (target, inputs) = self.capture_target(app, clash).await?;

        if expected_target.is_some_and(|expected| expected != target) {
            return Err(CommittedTargetAdvanced.into());
        }

        if self.checked_gate.get().is_some()
            && let Some(authority) = self.source_authority.as_ref()
            && self.ports.is_some()
        {
            anyhow::ensure!(
                !self.outcome_uncertain(),
                "Service-to-Local handback cannot begin while the Core outcome is uncertain"
            );
            // A newer committed source may have reversed the preferred host
            // while the Service release was being proved. Do not change the
            // host at all for a target that has already been superseded.
            anyhow::ensure!(
                authority
                    .verify_committed_prepared_target(&target, None)
                    .await?
                    .is_some(),
                "authoritative source cannot prove the released Service fallback target"
            );
            // The caller holds the transition lease and has *already* proved
            // that the rejected Service Core was released. Preserve this
            // evidence when selecting Local; do not submit via the router's
            // old combined host-handoff + inline-build path.
            self.select_local_after_confirmed_service_release(None)
                .await?;
            self.progress
                .lock()
                .stage(target.clone(), ExecutionHost::Local);
            // Once S2 has moved the owner, missing Core/source proof must be
            // Waiting, not a license for a second legacy submit or handoff.
            return self
                .try_reconcile_prepared_local(operation_id, &target, &inputs, RunType::Normal)
                .await
                .unwrap_or_else(|| {
                    Err(
                    crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                        "Local Core ownership was not proven after the Service release handback",
                    )
                    .into(),
                )
                });
        }

        if self.canonical_convergence_session() {
            return Err(OwnershipTransitionPending::waiting(
                "Service release lost the canonical preparation or source authority",
            )
            .into());
        }

        #[cfg(not(any(test, feature = "test-support")))]
        {
            Err(OwnershipTransitionPending::waiting(
                "Service release requires prepared runtime admission",
            )
            .into())
        }
        #[cfg(any(test, feature = "test-support"))]
        {
            if !self.allow_legacy_fixture {
                return Err(OwnershipTransitionPending::waiting(
                    "Service release requires prepared runtime admission",
                )
                .into());
            }

            let (app, clash, profiles, staged_content) = inputs.into_parts()?;
            self.core
                .reconcile_with_profile_source(
                    clash,
                    app.core,
                    crate::client::core_lifecycle::status::RunType::Normal,
                    Some((profiles, app, staged_content)),
                    Some(target),
                    true,
                )
                .await
        }
    }
}
