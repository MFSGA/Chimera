//! The single reconciler's committed-source and deferred recovery execution.
//! Host adapters provide authoritative source snapshots and platform leases;
//! no independent owner, queue, or configuration publication is introduced.
use super::{
    attempt::{CommittedTargetAdvanced, OwnershipTransitionPending, ServiceFallbackDeferred},
    plan::Trigger,
    proof::host_for,
    startup::{CommittedRound, uses_committed_convergence},
    workflow::ProfilesSourceAdvanced,
};
use crate::client::core_lifecycle::status::RunType;
use chimera_contracts::execution_host::ExecutionHost;

impl CoreLifecycleWorkflow {
    /// Treat Service failure for one readiness generation as a Local
    /// preference only after the previous Service Core was safely released.
    pub async fn committed_run_type(
        &self,
        application: &chimera_config::application::ChimeraAppConfig,
        trigger: Trigger,
    ) -> anyhow::Result<RunType> {
        if self.canonical_convergence_session() && uses_committed_convergence(trigger, true) {
            let observed = self.core_status().await.map_err(|error| {
                OwnershipTransitionPending::waiting(format!(
                    "cannot observe selected owner: {error:#}"
                ))
            })?;
            let (service, generation) = self.service_evidence().await;
            let host = self.desired_host(
                application,
                &service,
                generation,
                host_for(observed.run_type),
            );
            return Ok(match host {
                ExecutionHost::Local => RunType::Normal,
                ExecutionHost::Service => RunType::Service,
            });
        }

        if self.service.service_client().is_some() {
            let owner = host_for(self.core_status().await?.run_type);
            return Ok(
                match crate::client::core_lifecycle::workflow::effective_host(
                    application,
                    self.service_usable_now(),
                    owner,
                ) {
                    ExecutionHost::Local => RunType::Normal,
                    ExecutionHost::Service => RunType::Service,
                },
            );
        }
        let preferred = RunType::classify(
            application.enable_service_mode,
            self.service_usable_now() == Some(true),
        );
        if preferred != RunType::Service {
            return Ok(preferred);
        }
        let Some(failed_generation) = *self.service_failures().borrow() else {
            return Ok(preferred);
        };
        let (_, current_generation) = self.service_evidence().await;
        Ok(if failed_generation == current_generation {
            RunType::Normal
        } else {
            preferred
        })
    }
}

impl CoreLifecycleWorkflow {
    pub async fn reconcile_with_trigger(
        &self,
        operation_id: chimera_core_manager::OperationId,
        trigger: Trigger,
    ) -> anyhow::Result<()> {
        // Ref maintain(Retry) lives with S4 apply outcome maintenance.
        // Only repair the accepted receipt's derived file, and never replay
        // old Core bytes or publish a product after its source has advanced.
        if self.retry_pending_product(trigger).await? {
            return Ok(());
        }
        let clash = self.clash.snapshot().state;
        let app = self.application.snapshot().state;
        #[cfg(any(test, feature = "test-support"))]
        let target_core = app.core;
        if let Some(before) = self.convergence_profiles_version() {
            // Capture both the authoritative committed document and its managed
            // file bytes under the same publication fence, as in ref.
            let (target, inputs) = self.capture_target(app, clash).await?;
            let captured = self
                .convergence_profiles_version()
                .ok_or_else(|| anyhow::anyhow!("Profiles owner disappeared during convergence"))?;
            if captured != before {
                return Err(ProfilesSourceAdvanced {
                    before,
                    after: captured,
                }
                .into());
            }
            let run_type = self.committed_run_type(&inputs.app, trigger).await?;
            let execution_host = match run_type {
                RunType::Service => ExecutionHost::Service,
                RunType::Normal | RunType::Elevated => ExecutionHost::Local,
            };
            let planned = self
                .planned_committed_round(operation_id, &target, execution_host, trigger)
                .await?;
            let ref_apply = matches!(&planned, CommittedRound::Apply);
            let handled_by_plan = matches!(&planned, CommittedRound::Settled(_));
            let applied = match planned {
                CommittedRound::Settled(result) => {
                    if result.is_err() {
                        self.progress.lock().invalidate_selection();
                    }
                    result
                }
                CommittedRound::Apply | CommittedRound::LegacyRecovery => {
                    let admitted = self.progress.lock().allow(&target, execution_host, trigger);
                    match admitted {
                        Ok(()) => {
                            // The actual Core attempt is staged, never recorded
                            // as Applied/Refused before Completed's final fence.
                            self.progress.lock().stage(target.clone(), execution_host);
                            let prepared = match run_type {
                                RunType::Normal => {
                                    self.try_reconcile_prepared_local(
                                        operation_id,
                                        &target,
                                        &inputs,
                                        run_type,
                                    )
                                    .await
                                }
                                RunType::Service => {
                                    self.try_reconcile_prepared_service(
                                        operation_id,
                                        &target,
                                        &inputs,
                                    )
                                    .await
                                }
                                RunType::Elevated => None,
                            };
                            use crate::client::reconciler::apply::{
                                CommittedPreparedDispatch, route_committed_prepared,
                            };
                            match route_committed_prepared(ref_apply, prepared) {
                                CommittedPreparedDispatch::Observed(result) => result,
                                CommittedPreparedDispatch::LegacyRecovery => {
                                    #[cfg(not(any(test, feature = "test-support")))]
                                    {
                                        Err(OwnershipTransitionPending::waiting(
                                            "committed runtime requires a prepared candidate",
                                        )
                                        .into())
                                    }
                                    #[cfg(any(test, feature = "test-support"))]
                                    {
                                        // Only a missing/unproven legacy S3/S4
                                        // plan may use inline Core reconciliation.
                                        self.progress.lock().invalidate_selection();
                                        let (app, clash, current, content) = inputs.into_parts()?;
                                        self.core
                                            .as_ref()
                                            .reconcile_with_profile_source(
                                                clash,
                                                app.core,
                                                run_type,
                                                Some((current, app, content)),
                                                Some(target.clone()),
                                                false,
                                            )
                                            .await
                                    }
                                }
                            }
                        }
                        Err(previous_refusal) => Err(previous_refusal.into()),
                    }
                }
            };
            let applied = if execution_host == ExecutionHost::Service && !handled_by_plan {
                match applied {
                    Ok(()) => Ok(()),
                    Err(refusal) => {
                        self.fallback_after_service_refusal(operation_id, &target, refusal)
                            .await
                    }
                }
            } else {
                applied
            };
            let after = self
                .convergence_profiles_version()
                .ok_or_else(|| anyhow::anyhow!("Profiles owner disappeared during convergence"))?;
            if after != captured {
                return Err(ProfilesSourceAdvanced {
                    before: captured,
                    after,
                }
                .into());
            }
            applied
        } else {
            #[cfg(not(any(test, feature = "test-support")))]
            {
                Err(OwnershipTransitionPending::waiting(
                    "committed runtime requires the Profiles owner",
                )
                .into())
            }
            #[cfg(any(test, feature = "test-support"))]
            {
                let run_type = self.committed_run_type(&app, trigger).await?;
                let target = self.startup_target_identity().await?;
                let execution_host = match run_type {
                    RunType::Service => ExecutionHost::Service,
                    RunType::Normal | RunType::Elevated => ExecutionHost::Local,
                };
                let planned = self
                    .planned_committed_round(operation_id, &target, execution_host, trigger)
                    .await?;
                let handled_by_plan = matches!(&planned, CommittedRound::Settled(_));
                let result = match planned {
                    CommittedRound::Settled(result) => {
                        self.progress.lock().invalidate_selection();
                        result
                    }
                    CommittedRound::Apply | CommittedRound::LegacyRecovery => {
                        let admitted = self.progress.lock().allow(&target, execution_host, trigger);
                        match admitted {
                            Ok(()) => {
                                self.progress.lock().invalidate_selection();
                                self.progress.lock().stage(target.clone(), execution_host);
                                self.core
                                    .as_ref()
                                    .reconcile_with_profile_source(
                                        clash,
                                        target_core,
                                        run_type,
                                        None,
                                        None,
                                        false,
                                    )
                                    .await
                            }
                            Err(previous_refusal) => Err(previous_refusal.into()),
                        }
                    }
                };
                if execution_host == ExecutionHost::Service && !handled_by_plan {
                    match result {
                        Ok(()) => Ok(()),
                        Err(refusal) => {
                            self.fallback_after_service_refusal(operation_id, &target, refusal)
                                .await
                        }
                    }
                } else {
                    result
                }
            }
        }
    }
}
impl CoreLifecycleWorkflow {
    pub async fn retry_deferred_profiles(
        &self,
        operation_id: chimera_core_manager::OperationId,
        expected_digest: &str,
    ) -> anyhow::Result<()> {
        let inputs = self
            .capture_committed_profile_inputs_for(
                self.application.snapshot().state,
                self.clash.snapshot().state,
            )
            .await?;
        if inputs.checked_target_key()? != expected_digest {
            return Ok(());
        }
        if self.canonical_convergence_session() {
            // Deferred retries never revive an intentionally stopped owner.
            // The mailbox has already admitted Running intent; re-observe the
            // actual host here before planning a retry.
            let status = self.core_status().await?;
            if !matches!(status.state, chimera_ipc::api::status::CoreState::Running) {
                return Err(OwnershipTransitionPending::waiting(
                    "deferred Profile retry awaits a running Core",
                )
                .into());
            }
            let execution_host = host_for(status.run_type);
            match self
                .planned_committed_round(
                    operation_id,
                    expected_digest,
                    execution_host,
                    Trigger::Retry,
                )
                .await?
            {
                CommittedRound::Settled(result) => result,
                CommittedRound::Apply => {
                    self.progress
                        .lock()
                        .allow(expected_digest, execution_host, Trigger::Retry)?;
                    self.progress
                        .lock()
                        .stage(expected_digest.to_owned(), execution_host);
                    self.try_reconcile_deferred_prepared(
                        operation_id,
                        expected_digest,
                        &inputs,
                        status.run_type,
                    )
                    .await
                    .unwrap_or_else(|| {
                        Err(OwnershipTransitionPending::waiting(
                            "deferred Profile retry lost its selected owner or source proof",
                        )
                        .into())
                    })
                }
                CommittedRound::LegacyRecovery => Err(OwnershipTransitionPending::waiting(
                    "deferred Profile retry requires a canonical S4 plan",
                )
                .into()),
            }?;
            return Ok(());
        }
        #[cfg(not(any(test, feature = "test-support")))]
        {
            Err(OwnershipTransitionPending::waiting(
                "deferred Profile retry requires the installed CandidateCheck",
            )
            .into())
        }
        #[cfg(any(test, feature = "test-support"))]
        {
            self.legacy_retry_deferred_profiles(inputs, expected_digest)
                .await
        }
    }
}

impl CoreLifecycleWorkflow {
    pub async fn fallback_after_service_refusal(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        refusal: anyhow::Error,
    ) -> anyhow::Result<()> {
        // A Service-to-Local fallback is authorized only by a *refused*
        // Service submission. Unknown and Waiting outcomes cannot prove
        // the Service owner stopped safely and must retain the original
        // reason for the single Actor to retry or recover.
        if !super::attempt::permits_local_fallback(&refusal, self.outcome_uncertain()) {
            return Err(refusal);
        }
        if !self.startup_service_refusal_stopped().await {
            return Err(refusal);
        }

        // Keep the nonblocking Service transition lease across both release
        // and the Local apply. Dropping it between those operations would let
        // another owner start Service after the release proof but before Local
        // finished, violating ref's single-owner handoff ordering.
        let _transition =
            self.try_begin_service_transition()
                .await
                .map_err(|error| ServiceFallbackDeferred {
                    reason: format!(
                        "{refusal}; cannot acquire Service transition lease: {error:#}"
                    ),
                })?;
        if self.startup_target_identity().await? != target {
            return Err(CommittedTargetAdvanced.into());
        }
        if !self.startup_service_refusal_stopped().await {
            return Err(ServiceFallbackDeferred {
                reason: format!("{refusal}; Service stopped-owner proof changed while acquiring the transition lease"),
            }.into());
        }
        let (_, generation) = self.service_evidence().await;
        let released =
            self.release_service_owner()
                .await
                .map_err(|reason| ServiceFallbackDeferred {
                    reason: format!("{refusal}; {reason}"),
                })?;
        if !released.proves_no_owned_core() {
            return Err(ServiceFallbackDeferred {
                reason: format!(
                    "{refusal}; no fresh evidence that Service released its owned Core"
                ),
            }
            .into());
        }
        // Only suppress Service for this readiness generation after its Core
        // release has been proved. A failed or unknown release MUST NOT make
        // an ordinary Local start eligible.
        if generation != 0 {
            self.record_service_failure(Some(generation));
        }
        if !self
            .startup_target_identity()
            .await
            .is_ok_and(|current| current == target)
        {
            return Err(CommittedTargetAdvanced.into());
        }

        // This fallback has proved the old Service Core is released. Its
        // Local submission supersedes the staged Service attempt; Completed
        // alone may record the observed Local terminal.
        let local = self
            .startup_reconcile_application_after_service_release(
                operation_id,
                self.application.snapshot().state,
                Some(target),
            )
            .await;
        self.refresh_service_recovery_host().await;
        if !self
            .startup_target_identity()
            .await
            .is_ok_and(|current| current == target)
        {
            return Err(CommittedTargetAdvanced.into());
        }
        local
    }
}

use crate::client::core_lifecycle::CoreLifecycleWorkflow;
