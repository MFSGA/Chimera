//! Shared S2/S3/S4 committed convergence executor.
//! Runs inside the existing reconciler worker, with ref's Facts planner.
//! The host adapter supplies the single Core owner and Service observations.

use super::{
    attempt::{CommittedTargetAdvanced, OwnershipTransitionPending, PlannedTargetRefused},
    decision::{same_core_status, service_prepared_owner_proven, stable_owner_facts},
    plan::{AttemptOutcome, Conclusion, Ownership, Step, Trigger},
    service_evidence::ServiceEvidence as ObservedServiceEvidence,
    startup::CommittedRound,
};
use chimera_contracts::execution_host::ExecutionHost;
use chimera_ipc::api::status::CoreState;

impl CoreLifecycleWorkflow {
    /// Reuse a proven owner as in ref startup::converge. The two Chimera
    /// instances may share a daemon, so contradictory fresh daemon evidence
    /// or a changed running receipt still requires fresh S2 observations.
    fn established_owner(
        &self,
        desired: ExecutionHost,
        observed: &crate::client::core_lifecycle::status::CoreStatusSnapshot,
        receipt: &crate::client::runtime::RuntimeApplyReceipt,
        service: &ObservedServiceEvidence,
    ) -> Option<Ownership> {
        use crate::actor_v2::EndpointConnectivity;
        let cached = self.router.as_ref()?.status();
        let fast = self.ownership.get() == (Ownership::Established { host: desired })
            && cached.host == desired
            && cached.connectivity == EndpointConnectivity::Connected;
        if !fast
            || super::proof::host_for(observed.run_type) != desired
            || receipt.controller_generation != Some(cached.generation)
            || !receipt.confirms_projection(&cached)
            || !same_core_status(
                observed,
                &crate::client::core_lifecycle::status::CoreStatusSnapshot::from_projection(cached)
                    .ok()?,
            )
        {
            return None;
        }
        match desired {
            ExecutionHost::Service if !service_prepared_owner_proven(observed, service) => None,
            ExecutionHost::Local if !service.proves_no_owned_core() => None,
            _ => Some(Ownership::Established { host: desired }),
        }
    }

    /// Consume ref's stable S2/S3/S4 decision. A concrete Step::Apply,
    /// optionally after a verified S3 Stop, is explicit admission; a settled
    /// Idle/Owner/Refused can never fall through to legacy Core submission.
    /// An unreadable observation is Waiting in a canonical session, not
    /// permission for the compatibility recovery to submit Core.
    /// Ownership moves remain with the one startup handoff actor.
    pub async fn planned_committed_round(
        &self,
        operation_id: chimera_core_manager::OperationId,
        target: &str,
        host: ExecutionHost,
        trigger: Trigger,
    ) -> anyhow::Result<CommittedRound> {
        // The worker must never use a legacy adapter to sidestep a
        // lower-Core uncertain operation. A different command's legacy
        // trigger still keeps its existing compatibility recovery path.
        if self.outcome_uncertain() {
            return Ok(CommittedRound::Settled(Err(
                crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                    "the Core submit outcome is unknown; recover its owner before another Apply",
                )
                .into(),
            )));
        }
        let canonical_session = self.canonical_convergence_session();
        if !crate::client::reconciler::startup::uses_committed_convergence(
            trigger,
            canonical_session,
        ) {
            return Ok(CommittedRound::LegacyRecovery);
        }
        if canonical_session && !self.startup_service_command_settled().await {
            return Ok(CommittedRound::Settled(Err(
                crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                    "a service command started earlier is still running",
                )
                .into(),
            )));
        }
        // Ref converge must re-sample Facts after an S3 Stop. The old
        // decision was about a Running instance and cannot authorize S4.
        // At most one stop/replan is allowed in this CoreLifecycle command.
        let mut stopped_for_replacement = false;
        for _ in 0..2 {
            let observed = match self.core_status().await {
                Ok(observed) => observed,
                Err(_) if !canonical_session && !stopped_for_replacement => {
                    return Ok(CommittedRound::LegacyRecovery);
                }
                Err(_) => {
                    return Ok(CommittedRound::Settled(Err(
                        crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            "the Core is unreadable; obtain a stable observation before S4",
                        )
                        .into(),
                    )));
                }
            };
            let receipt = match self.active_runtime_receipt().await {
                Ok(receipt) => receipt,
                Err(_) if !canonical_session && !stopped_for_replacement => {
                    return Ok(CommittedRound::LegacyRecovery);
                }
                Err(_) => {
                    return Ok(CommittedRound::Settled(Err(
                        crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            "the Core receipt is unreadable; obtain a stable observation before S4",
                        )
                        .into(),
                    )));
                }
            };
            if stopped_for_replacement
                && !crate::client::reconciler::decision::s3_replanned_stopped_owner_ready(
                    &observed,
                    receipt.as_deref(),
                    host,
                )
            {
                return Ok(CommittedRound::Settled(Err(
                crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                    "S3 Stop did not leave a stable selected Stopped Core with no active receipt",
                )
                .into(),
            )));
            }
            // ref startup::converge derives CoreFact::Running.verified from
            // a matching live receipt, not from its equality to the desired
            // target. The receipt's own target is a separate Facts.applied.
            // active_runtime_receipt performs the complete runtime proof;
            // the status/receipt samples below fence its identity.
            let verified = if canonical_session {
                matches!(observed.state, CoreState::Running)
                    && receipt.as_deref().is_some_and(|receipt| {
                        crate::client::reconciler::proof::receipt_matches_owner(
                            receipt,
                            crate::client::reconciler::proof::host_for(observed.run_type),
                        )
                    })
            } else if receipt.is_some() && matches!(observed.state, CoreState::Running) {
                // Preserve the old semantics only for pre-canonical ports.
                self.verified_applied_runtime(&observed).await
            } else {
                false
            };
            let previous = self.progress.lock().attempt();
            // The watch may predate an external Core start or a failed
            // probe. Deferred Profile retries also enter here directly.
            let (service, service_generation) = self.service_evidence().await;
            let ownership = if canonical_session && verified && trigger != Trigger::Startup {
                receipt
                    .as_deref()
                    .and_then(|receipt| self.established_owner(host, &observed, receipt, &service))
                    .unwrap_or(Ownership::Unproven)
            } else {
                Ownership::Unproven
            };
            if ownership == Ownership::Unproven {
                // Both selected Core and Service ownership must form one coherent
                // S2/S3 Facts frame. Async probes can cross a daemon restart even if
                // they return two individually valid Ready snapshots.
                let resampled_core = self.core_status().await.ok();
                let (resampled_service, resampled_generation) = self.service_evidence().await;
                let final_core = self.core_status().await.ok();
                let coherent = resampled_core.as_ref().is_some_and(|current| {
                    stable_owner_facts(
                        &observed,
                        current,
                        &service,
                        service_generation,
                        &resampled_service,
                        resampled_generation,
                    )
                }) && final_core
                    .as_ref()
                    .is_some_and(|current| same_core_status(&observed, current));
                if !coherent {
                    return Ok(CommittedRound::Settled(Err(
                        OwnershipTransitionPending::waiting(
                            "Core or Service ownership changed while sampling the committed Facts round",
                        ).into(),
                    )));
                }
            }
            // A new Service observation must never revive an obsolete receipt.
            if !matches!(self.active_runtime_receipt().await,
                Ok(current) if super::decision::same_active_receipt(receipt.as_ref(), current.as_ref()))
            {
                return Ok(CommittedRound::Settled(Err(
                    OwnershipTransitionPending::waiting(
                        "the accepted Core receipt changed or became unreadable while sampling ownership",
                    ).into(),
                )));
            }
            if host == ExecutionHost::Service
                && matches!(service, ObservedServiceEvidence::ForeignCore { .. })
            {
                return Ok(CommittedRound::Settled(Err(
                    crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                        "Service belongs to another instance; Local owner selection is required",
                    )
                    .into(),
                )));
            }
            if canonical_session {
                let desired = self.desired_host(
                    &self.application.load().state,
                    &service,
                    service_generation,
                    super::proof::host_for(observed.run_type),
                );
                if desired != host {
                    return Ok(CommittedRound::Settled(Err(
                    crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                        "the latest Service readiness or host preference changed during S2 sampling",
                    ).into()
                )));
                }
                if host == ExecutionHost::Service
                    && super::proof::host_for(observed.run_type) == ExecutionHost::Service
                    && !service_prepared_owner_proven(&observed, &service)
                {
                    return Ok(CommittedRound::Settled(Err(
                        crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            "the selected Service runtime owner is not proven",
                        )
                        .into(),
                    )));
                }
            }
            let blocked = previous
                .as_ref()
                .and_then(|attempt| match &attempt.outcome {
                    AttemptOutcome::Blocked(cause) => Some(cause.clone()),
                    _ => None,
                });
            let step = crate::client::reconciler::decision::plan_committed_target(
                ownership,
                target,
                host,
                &observed,
                super::service_evidence::reconciler_service_evidence(&service),
                self.service_recovery_blocks_handoff(),
                receipt.as_deref(),
                verified,
                previous,
                trigger,
            );
            let Some(step) = step else {
                if canonical_session || stopped_for_replacement {
                    return Ok(CommittedRound::Settled(Err(
                        crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            "the latest S2/S3/S4 Facts plan is still unproven",
                        )
                        .into(),
                    )));
                }
                return Ok(CommittedRound::LegacyRecovery);
            };
            return match step {
                Step::Apply => {
                    // Ref plans a snapshot of committed Facts. A newer source
                    // could have arrived during the asynchronous Service probe:
                    // the stable owner cannot submit that obsolete target.
                    if self.startup_target_identity().await? != target {
                        return Err(CommittedTargetAdvanced.into());
                    }
                    if self.outcome_uncertain() {
                        return Ok(CommittedRound::Settled(Err(
                        crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            "the Core result became uncertain after S4 admission",
                        )
                        .into(),
                    )));
                    }
                    Ok(CommittedRound::Apply)
                }
                Step::Idle(Conclusion::Converged) => {
                    // A verified receipt belongs to its actual source target.
                    // Do not claim a stale captured target converged when
                    // another source commit arrived during owner probing.
                    if self.startup_target_identity().await? != target {
                        return Err(CommittedTargetAdvanced.into());
                    }
                    if self.outcome_uncertain() {
                        return Ok(CommittedRound::Settled(Err(
                        crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            "the Core outcome became uncertain after convergence planning",
                        )
                        .into(),
                    )));
                    }
                    Ok(CommittedRound::Settled(Ok(())))
                }
                Step::Owner(plan) => Ok(CommittedRound::Settled(Err(
                    crate::client::reconciler::attempt::OwnershipTransitionPending::owner(plan)
                        .into(),
                ))),
                Step::Idle(conclusion) => Ok(settled_idle(conclusion, blocked.as_ref())),
                Step::Stop { intent: true } => Ok(CommittedRound::Settled(Err(
                    OwnershipTransitionPending::waiting(
                        "an explicit Stop decision cannot authorize a committed Runtime Apply",
                    )
                    .into(),
                ))),
                Step::Stop { intent: false } => {
                    // Compatibility ports cannot yet build the canonical
                    // PreparedCandidate after stopping an unreceipted Core.
                    // Keep their old recovery path until those ports migrate.
                    if !canonical_session && receipt.is_none() && !stopped_for_replacement {
                        return Ok(CommittedRound::LegacyRecovery);
                    }
                    if stopped_for_replacement {
                        return Ok(CommittedRound::Settled(Err(
                        crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            "Core still requires S3 Stop after the first confirmed stop",
                        )
                        .into(),
                    )));
                    }
                    // After a confirmed S3 terminal, ref converge loops through
                    // the *new* Core/Service Facts rather than submitting using
                    // the previous Running instance's stale plan.
                    let startup_service = (trigger == Trigger::Startup
                        && host == ExecutionHost::Service)
                        .then_some((&service, service_generation));
                    let stopped = self
                        .stop_planned_unverified_core(
                            target,
                            &observed,
                            receipt.as_ref(),
                            startup_service,
                        )
                        .await;
                    if let Err(error) = stopped {
                        if startup_service.is_some() && !self.outcome_uncertain() {
                            return Err(crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                            format!("Service S3 did not establish a stable terminal: {error:#}"),
                        ).into());
                        }
                        return Err(error);
                    }
                    stopped_for_replacement = true;
                    continue;
                }
                Step::FallBackToLocal => {
                    let refusal =
                        anyhow::anyhow!("previously refused committed Service target: {target}");
                    if trigger == Trigger::Startup {
                        // The active startup round owns the handback for
                        // this positively refused target.
                        Ok(CommittedRound::Settled(Err(refusal)))
                    } else {
                        Ok(CommittedRound::Settled(
                            self.fallback_after_service_refusal(operation_id, target, refusal)
                                .await,
                        ))
                    }
                }
            };
        }
        Ok(CommittedRound::Settled(Err(
            crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                "S3/S4 converge exhausted the bounded owner replan",
            )
            .into(),
        )))
    }
}

/// Ref's Step::Idle settles the current round without a Core submission.
/// Keep the typed refusal cause; unsupported terminal states of a Running
/// committed round cannot be treated as Apply or legacy admission.
fn settled_idle(
    conclusion: Conclusion,
    blocked: Option<&std::sync::Arc<chimera_contracts::runtime_error::RuntimeError>>,
) -> CommittedRound {
    let result = match conclusion {
        Conclusion::Converged => Ok(()),
        Conclusion::NotInEffect { cause } => Err(PlannedTargetRefused {
            blocked: blocked.is_some_and(|original| std::sync::Arc::ptr_eq(original, &cause)),
            cause,
        }
        .into()),
        Conclusion::Waiting { cause } => {
            Err(OwnershipTransitionPending::waiting(cause.to_string()).into())
        }
        Conclusion::Inactive => Err(OwnershipTransitionPending::waiting(
            "an inactive Core plan cannot authorize a committed Runtime Apply",
        )
        .into()),
        Conclusion::Unknown { .. } => Err(OwnershipTransitionPending::waiting(
            "an unknown Core plan requires recovery before Runtime Apply",
        )
        .into()),
        Conclusion::Closed => Err(OwnershipTransitionPending::waiting(
            "a closed reconciler cannot authorize a committed Runtime Apply",
        )
        .into()),
    };
    CommittedRound::Settled(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_contracts::runtime_error::RuntimeError;
    use std::sync::Arc;

    #[test]
    fn idle_conclusions_settle_without_admitting_another_core_operation() {
        let cause = Arc::new(RuntimeError::new("committed target was refused"));
        assert!(matches!(
            settled_idle(Conclusion::Converged, None),
            CommittedRound::Settled(Ok(()))
        ));
        let CommittedRound::Settled(Err(error)) = settled_idle(
            Conclusion::NotInEffect {
                cause: cause.clone(),
            },
            Some(&cause),
        ) else {
            panic!("a refusal must settle without admission");
        };
        let refusal = error.downcast_ref::<PlannedTargetRefused>().unwrap();
        assert!(Arc::ptr_eq(&refusal.cause, &cause));
        assert!(!super::super::attempt::permits_local_fallback(
            &error, false
        ));
        for conclusion in [
            Conclusion::Waiting {
                cause: cause.clone(),
            },
            Conclusion::Unknown {
                cause: cause.clone(),
            },
            Conclusion::Inactive,
            Conclusion::Closed,
        ] {
            let CommittedRound::Settled(Err(error)) = settled_idle(conclusion, None) else {
                panic!("a nonconverged idle step cannot admit a Core operation");
            };
            let pending = error.downcast_ref::<OwnershipTransitionPending>().unwrap();
            assert!(pending.plan.is_none());
        }
    }
}

use crate::client::core_lifecycle::CoreLifecycleWorkflow;
