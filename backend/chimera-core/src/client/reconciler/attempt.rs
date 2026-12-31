//! Ref RuntimeReconciler attempt policy scoped to the committed target and host.
//!
//! The CoreLifecycle actor remains the sole runtime executor. This helper
//! doesn't submit, stop, or select Core hosts: it only remembers one attempted
//! target and prevents an ordinary notification from replaying a known refusal.
use std::sync::Arc;

use crate::{
    actor_v2::endpoint::ExecutionHost,
    client::reconciler::plan::{
        Attempt, AttemptOutcome, RuntimeError, Trigger, runtime_apply_error,
    },
};
use chimera_core_manager::{CoreError, CoreErrorKind};

/// The ref planner selected S2 ownership work or a dependency wait. A
/// committed source stays durable; the single lifecycle actor must complete
/// its existing Service transition before a Core apply can be attempted.
#[derive(Debug, thiserror::Error)]
#[error("runtime ownership is awaiting S2 reconciliation: {reason}")]
pub struct OwnershipTransitionPending {
    pub reason: String,
    /// Only a concrete ref S2 owner step authorizes scheduling a transition.
    /// A generic Waiting observation must not acquire a Service lease.
    pub plan: Option<crate::client::reconciler::plan::OwnerPlan>,
}

impl OwnershipTransitionPending {
    pub fn waiting(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            plan: None,
        }
    }

    pub fn owner(plan: crate::client::reconciler::plan::OwnerPlan) -> Self {
        Self {
            reason: format!(
                "ref S2 selected {plan:?}; the lifecycle actor must acquire the Service handoff lease"
            ),
            plan: Some(plan),
        }
    }
}

/// A rejected Service application can fall back only after the old owner
/// has been safely released. This is a dependency wait, not a refused Local
/// target and not a reason to undo a durable source commit.
#[derive(Debug, thiserror::Error)]
#[error("Service-to-Local fallback is waiting for ownership proof: {reason}")]
pub struct ServiceFallbackDeferred {
    pub reason: String,
}

#[derive(Debug, thiserror::Error)]
#[error("committed runtime target changed while releasing Service; reconcile the latest source")]
pub struct CommittedTargetAdvanced;

/// A ref planner's NotInEffect is an observed terminal refusal, not an
/// invitation to retry through the legacy compatibility path. Preserve its
/// typed cause and original Arc across the Actor Completed classification.
#[derive(Debug, thiserror::Error)]
#[error("committed Runtime target is not in effect: {cause}")]
pub struct PlannedTargetRefused {
    pub(super) blocked: bool,
    pub cause: Arc<RuntimeError>,
}

/// A target refusal is not a request to roll back its durable source commit.
#[derive(Debug, thiserror::Error)]
#[error(
    "committed runtime target was previously refused on {host:?}: {cause}; use explicit Retry/Start or change the target"
)]
pub struct PreviousRefusal {
    host: ExecutionHost,
    cause: Arc<RuntimeError>,
    blocked: bool,
}

#[derive(Default)]
pub struct AttemptPolicy {
    last: Option<Attempt>,
}

impl AttemptPolicy {
    /// Snapshot the previous target attempt without holding the policy lock
    /// across Core status or owner-proof await points.
    pub fn snapshot(&self) -> Option<Attempt> {
        self.last.clone()
    }

    pub fn allow(
        &self,
        target: &str,
        host: ExecutionHost,
        trigger: Trigger,
    ) -> Result<(), PreviousRefusal> {
        if trigger.forced() {
            return Ok(());
        }
        let Some(previous) = self
            .last
            .as_ref()
            .filter(|previous| previous.target == target && previous.host == host)
        else {
            return Ok(());
        };
        if let AttemptOutcome::Refused(cause) | AttemptOutcome::Blocked(cause) = &previous.outcome {
            return Err(PreviousRefusal {
                host,
                cause: Arc::clone(cause),
                blocked: matches!(previous.outcome, AttemptOutcome::Blocked(_)),
            });
        }
        Ok(())
    }

    /// A transiently unavailable host isn't a refused target. The upstream
    /// planner waits for a changed dependency or user retry in that case.
    #[cfg(test)]
    pub fn record(
        &mut self,
        target: String,
        host: ExecutionHost,
        result: &anyhow::Result<()>,
        uncertain: bool,
    ) {
        self.record_prepared(target, host, result, uncertain, None)
    }

    #[cfg(test)]
    pub fn record_prepared(
        &mut self,
        target: String,
        host: ExecutionHost,
        result: &anyhow::Result<()>,
        uncertain: bool,
        prepared: Option<&super::mutation::ApplyOutcome>,
    ) {
        self.record_observed(
            target,
            host,
            observed_apply_verdict(result, uncertain, false, prepared),
        );
    }

    /// The sole Actor's Completed fence can supply the same observed verdict
    /// used by ReconcilerStatus, *after* mailbox source notices and Core
    /// running evidence are resolved. Waiting never poisons a source target.
    pub fn record_observed(
        &mut self,
        target: String,
        host: ExecutionHost,
        verdict: LegacyApplyVerdict,
    ) {
        let outcome = match verdict {
            LegacyApplyVerdict::Applied => AttemptOutcome::Applied,
            LegacyApplyVerdict::Blocked(cause) => AttemptOutcome::Blocked(cause),
            LegacyApplyVerdict::Refused(cause) | LegacyApplyVerdict::Unknown(cause)
                if super::plan::blocks_fallback(&cause) =>
            {
                AttemptOutcome::Blocked(cause)
            }
            LegacyApplyVerdict::Refused(cause) => AttemptOutcome::Refused(cause),
            LegacyApplyVerdict::Unknown(cause) => AttemptOutcome::Unknown(cause),
            LegacyApplyVerdict::Waiting(_) => {
                self.last = None;
                return;
            }
        };
        self.last = Some(Attempt {
            target,
            host,
            outcome,
        });
    }
}

/// Ref ApplyOutcome's four-way verdict projected onto the old CoreLifecycle
/// port. Legacy commands return Result<()> rather than an AppliedCandidate;
/// `Applied` here means only that the submit call returned successfully.
/// The Actor still requires an independent Running/receipt proof before
/// publishing Converged. Never manufacture a product, Core revision or host.
#[derive(Debug, Clone)]
pub enum LegacyApplyVerdict {
    Applied,
    Refused(Arc<RuntimeError>),
    Blocked(Arc<RuntimeError>),
    Waiting(Arc<RuntimeError>),
    Unknown(Arc<RuntimeError>),
}

/// Classify an already-observed error without stripping the original Core
/// Manager kind or turning an ownership-dependency wait into a refusal.
pub fn legacy_error_verdict(
    error: &anyhow::Error,
    uncertain: bool,
    source_advanced: bool,
) -> LegacyApplyVerdict {
    let retained = error
        .downcast_ref::<Arc<RuntimeError>>()
        .cloned()
        .or_else(|| {
            error
                .downcast_ref::<PreviousRefusal>()
                .map(|r| r.cause.clone())
        })
        .or_else(|| {
            error
                .downcast_ref::<PlannedTargetRefused>()
                .map(|r| r.cause.clone())
        });
    let diagnostic = || {
        retained
            .clone()
            .unwrap_or_else(|| Arc::new(runtime_apply_error(error, uncertain)))
    };
    if uncertain {
        LegacyApplyVerdict::Unknown(diagnostic())
    } else if source_advanced || waiting_dependency(error) {
        LegacyApplyVerdict::Waiting(Arc::new(runtime_apply_error(error, false)))
    } else if error
        .downcast_ref::<PreviousRefusal>()
        .is_some_and(|r| r.blocked)
        || error
            .downcast_ref::<PlannedTargetRefused>()
            .is_some_and(|r| r.blocked)
        || error.chain().any(|cause| {
            cause
                .downcast_ref::<RuntimeError>()
                .is_some_and(super::plan::blocks_fallback)
                || cause.is::<chimera_contracts::core_install::managed::InstallCoreBinaryError>()
        })
    {
        LegacyApplyVerdict::Blocked(diagnostic())
    } else if let Some(cause) = retained {
        LegacyApplyVerdict::Refused(cause)
    } else if let Some(rolled_back) =
        error.downcast_ref::<crate::client::core_lifecycle::ports::PreparedRolledBack>()
    {
        // The host completed an actual rollback. The requested candidate did
        // not take effect, while the previous Core revision kept running.
        LegacyApplyVerdict::Refused(Arc::new(RuntimeError::CoreRolledBack {
            candidate_snapshot_id: None,
            reason: rolled_back.report.failed_apply.clone(),
        }))
    } else {
        LegacyApplyVerdict::Refused(Arc::new(runtime_apply_error(error, false)))
    }
}

/// Both the startup lease and ordinary reconcile must honour the same host restriction.
pub(super) fn permits_local_fallback(error: &anyhow::Error, uncertain: bool) -> bool {
    if error.chain().any(|cause| {
        cause
            .downcast_ref::<RuntimeError>()
            .is_some_and(super::plan::blocks_fallback)
    }) {
        return false;
    }
    matches!(legacy_error_verdict(error, uncertain, false),
        LegacyApplyVerdict::Refused(cause) if !super::plan::blocks_fallback(&cause))
}

/// Use the actual upstream ApplyOutcome when its command is still this
/// round's terminal. Never let Applied override an error from a *later*
/// source fence, or let a stale product override the actor's Unknown gate.
pub fn observed_apply_verdict(
    result: &anyhow::Result<()>,
    uncertain: bool,
    source_advanced: bool,
    prepared: Option<&super::mutation::ApplyOutcome>,
) -> LegacyApplyVerdict {
    use super::mutation::ApplyOutcome;
    if result.as_ref().err().is_some_and(|error| {
        error.downcast_ref::<OwnershipTransitionPending>().is_some()
            || error.downcast_ref::<CommittedTargetAdvanced>().is_some()
            || error.downcast_ref::<ServiceFallbackDeferred>().is_some()
    }) && !uncertain
    {
        // A Service handoff or newer source may have blocked settlement *after*
        // the observed Core terminal. The current round is Waiting, not the
        // earlier candidate refusal. Do not poison future owner retries.
        return legacy_apply_verdict(result, false, source_advanced);
    }
    if uncertain || source_advanced {
        // Prefer an observed, instance-bound Unknown's exact typed cause
        // over rebuilding it from a compatibility error string. A newer
        // source or an uncertain Core must never be marked Applied/Refused.
        if uncertain
            && let (Some(super::mutation::ApplyOutcome::Unknown(cause)), Err(_)) =
                (prepared, result)
        {
            return LegacyApplyVerdict::Unknown(cause.clone());
        }
        return legacy_apply_verdict(result, uncertain, source_advanced);
    }
    match (prepared, result) {
        (Some(ApplyOutcome::Applied(_)), Ok(())) => LegacyApplyVerdict::Applied,
        (Some(ApplyOutcome::Refused { cause }), Err(_)) => {
            LegacyApplyVerdict::Refused(cause.clone())
        }
        (Some(ApplyOutcome::Waiting(cause)), Err(_)) => LegacyApplyVerdict::Waiting(cause.clone()),
        (Some(ApplyOutcome::Unknown(cause)), Err(_)) => LegacyApplyVerdict::Unknown(cause.clone()),
        _ => legacy_apply_verdict(result, uncertain, source_advanced),
    }
}

pub fn legacy_apply_verdict(
    result: &anyhow::Result<()>,
    uncertain: bool,
    source_advanced: bool,
) -> LegacyApplyVerdict {
    match result {
        Err(error) => legacy_error_verdict(error, uncertain, source_advanced),
        Ok(()) if uncertain => LegacyApplyVerdict::Unknown(Arc::new(RuntimeError::new(
            "Core submission returned success while the execution owner still reports an uncertain outcome",
        ))),
        Ok(()) => LegacyApplyVerdict::Applied,
    }
}

pub fn waiting_dependency(error: &anyhow::Error) -> bool {
    if error.downcast_ref::<ServiceFallbackDeferred>().is_some()
        || error.downcast_ref::<CommittedTargetAdvanced>().is_some()
        || error.downcast_ref::<OwnershipTransitionPending>().is_some()
    {
        return true;
    }
    error.downcast_ref::<CoreError>().is_some_and(|error| {
        matches!(
            error.kind,
            Some(
                CoreErrorKind::RevisionConflict
                    | CoreErrorKind::OperationConflict
                    | CoreErrorKind::QueueFull
                    | CoreErrorKind::BackendUnavailable
            )
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_policy_failure_survives_the_command_reply_and_replanning() {
        for uncertain in [false, true] {
            let cause = RuntimeError::ApplyRuntime {
                candidate_snapshot_id: None,
                failure: crate::client::runtime_error::core_failure(CoreError::new(
                    CoreErrorKind::BinaryHashMismatch,
                    "mismatch",
                    false,
                )),
            };
            let error = if uncertain {
                anyhow::Error::new(Arc::new(cause))
            } else {
                anyhow::Error::new(cause)
            };
            let mut policy = AttemptPolicy::default();
            policy.record_observed(
                "target".into(),
                ExecutionHost::Service,
                legacy_error_verdict(&error, uncertain, false),
            );
            let AttemptOutcome::Blocked(retained) = policy.snapshot().unwrap().outcome else {
                panic!("service refusal lost its host restriction");
            };
            assert_eq!(
                retained.core_kind(),
                Some(CoreErrorKind::BinaryHashMismatch)
            );
            let previous = policy
                .allow("target", ExecutionHost::Service, Trigger::Tick)
                .unwrap_err();
            assert!(!permits_local_fallback(&previous.into(), false));
            assert!(
                policy
                    .allow("target", ExecutionHost::Service, Trigger::Retry)
                    .is_ok()
            );
        }
    }

    #[test]
    fn prepared_refusal_and_unknown_keep_the_exact_cause_through_attempt_policy() {
        use super::super::mutation::ApplyOutcome;
        let rollback = Arc::new(RuntimeError::CoreRolledBack {
            candidate_snapshot_id: None,
            reason: Some("old core revision restored".into()),
        });
        let verdict = ApplyOutcome::Refused {
            cause: rollback.clone(),
        };
        let refused_result = Err(anyhow::anyhow!("old compatibility error lacks Core report"));
        assert!(matches!(
            observed_apply_verdict(&refused_result, false, false, Some(&verdict)),
            LegacyApplyVerdict::Refused(cause) if Arc::ptr_eq(&cause, &rollback)
        ));
        let mut policy = AttemptPolicy::default();
        policy.record_prepared(
            "committed-profile".into(),
            ExecutionHost::Local,
            &refused_result,
            false,
            Some(&verdict),
        );
        assert!(matches!(
            policy.snapshot().unwrap().outcome,
            AttemptOutcome::Refused(cause) if Arc::ptr_eq(&cause, &rollback)
        ));
        assert!(
            policy
                .allow(
                    "committed-profile",
                    ExecutionHost::Local,
                    Trigger::SourceCommitted
                )
                .is_err()
        );

        let id = chimera_core_manager::OperationId::generate();
        let unknown = Arc::new(RuntimeError::SubmissionUnobserved {
            candidate_snapshot_id: None,
            failure: chimera_contracts::runtime_error::CoreFailure {
                kind: Some(CoreErrorKind::BackendUnavailable),
                message: "lost terminal".into(),
                retryable: true,
                operation_id: Some(id.to_string()),
            },
        });
        let unresolved = ApplyOutcome::Unknown(unknown.clone());
        assert!(matches!(
            observed_apply_verdict(&refused_result, true, false, Some(&unresolved)),
            LegacyApplyVerdict::Unknown(cause) if Arc::ptr_eq(&cause, &unknown)
        ));
        policy.record_prepared(
            "committed-profile".into(),
            ExecutionHost::Local,
            &refused_result,
            true,
            Some(&unresolved),
        );
        assert!(matches!(
            policy.snapshot().unwrap().outcome,
            AttemptOutcome::Unknown(cause) if Arc::ptr_eq(&cause, &unknown)
        ));
        assert!(
            policy
                .allow(
                    "committed-profile",
                    ExecutionHost::Local,
                    Trigger::SourceCommitted
                )
                .is_ok(),
            "Unknown may never poison the target as a permanent refusal"
        );

        assert!(matches!(
            observed_apply_verdict(
                &Err(anyhow::Error::new(OwnershipTransitionPending::waiting(
                    "Service handoff not yet proved",
                ))),
                false,
                false,
                Some(&verdict)
            ),
            LegacyApplyVerdict::Waiting(_)
        ));
        // Completed's advanced-source fence supersedes a terminal refusal.
        assert!(matches!(
            observed_apply_verdict(
                &Err(anyhow::Error::new(CommittedTargetAdvanced)),
                false,
                true,
                Some(&verdict)
            ),
            LegacyApplyVerdict::Waiting(_)
        ));
        assert!(matches!(
            observed_apply_verdict(&Ok(()), true, false, Some(&verdict)),
            LegacyApplyVerdict::Unknown(_)
        ));
    }

    #[test]
    fn planned_not_in_effect_preserves_the_original_ref_cause() {
        let cause = Arc::new(RuntimeError::new("ref observed failed target"));
        let error = anyhow::Error::new(PlannedTargetRefused {
            blocked: false,
            cause: cause.clone(),
        });
        assert!(matches!(
            legacy_error_verdict(&error, false, false),
            LegacyApplyVerdict::Refused(actual) if Arc::ptr_eq(&actual, &cause)
        ));
        assert!(matches!(
            legacy_error_verdict(&error, false, true),
            LegacyApplyVerdict::Waiting(_)
        ));
        assert!(matches!(
            legacy_error_verdict(&error, true, false),
            LegacyApplyVerdict::Unknown(_)
        ));
    }

    #[test]
    fn rolled_back_core_is_typed_refusal_not_apply_success_or_unknown() {
        use chimera_ipc::api::core::v2::{ReconcileOutcomeInfo, ReconcileOutcomeKind};
        let result = Err(crate::client::core_lifecycle::ports::PreparedRolledBack {
            report: ReconcileOutcomeInfo {
                outcome: ReconcileOutcomeKind::RolledBack,
                revision: chimera_ipc::api::status::ConfigRevisionInfo {
                    epoch: 7,
                    generation: 3,
                    source_hash: "restored-original".into(),
                    effective_hash: "unchanged-original".into(),
                },
                warning: None,
                failed_apply: Some("bad candidate".into()),
            },
            reason: "bad candidate".into(),
        }
        .into());
        assert!(matches!(legacy_apply_verdict(&result, false, false),
            LegacyApplyVerdict::Refused(cause)
            if matches!(cause.as_ref(), RuntimeError::CoreRolledBack {reason: Some(reason), ..} if reason == "bad candidate")));
    }

    #[test]
    fn legacy_result_verdict_matches_ref_waiting_refused_and_unknown_semantics() {
        for kind in [
            CoreErrorKind::RevisionConflict,
            CoreErrorKind::OperationConflict,
            CoreErrorKind::QueueFull,
            CoreErrorKind::BackendUnavailable,
        ] {
            let failed = Err(CoreError::new(kind, "await owner", false).into());
            let LegacyApplyVerdict::Waiting(cause) = legacy_apply_verdict(&failed, false, false)
            else {
                panic!("{kind:?} is a dependency wait even with retryable=false");
            };
            assert_eq!(cause.core_kind(), Some(kind));
            assert!(matches!(
                legacy_apply_verdict(&failed, true, false),
                LegacyApplyVerdict::Unknown(_)
            ));
        }

        let refused =
            Err(CoreError::new(CoreErrorKind::ConfigCheckFailed, "invalid YAML", false).into());
        let LegacyApplyVerdict::Refused(cause) = legacy_apply_verdict(&refused, false, false)
        else {
            panic!("configuration rejection must not be treated as waiting");
        };
        assert_eq!(cause.core_kind(), Some(CoreErrorKind::ConfigCheckFailed));
        assert!(matches!(
            legacy_apply_verdict(&refused, false, true),
            LegacyApplyVerdict::Waiting(_)
        ));
        assert!(matches!(
            legacy_apply_verdict(&refused, true, true),
            LegacyApplyVerdict::Unknown(_)
        ));
        assert!(matches!(
            legacy_apply_verdict(&Ok(()), false, false),
            LegacyApplyVerdict::Applied
        ));
        assert!(matches!(
            legacy_apply_verdict(&Ok(()), true, false),
            LegacyApplyVerdict::Unknown(_)
        ));
    }

    #[test]
    fn waiting_does_not_poison_attempt_and_unknown_does_not_become_refused() {
        let mut policy = AttemptPolicy::default();
        policy.record(
            "source-a".into(),
            ExecutionHost::Service,
            &Err(CoreError::new(CoreErrorKind::BackendUnavailable, "offline", false).into()),
            false,
        );
        assert!(policy.snapshot().is_none());
        policy.record(
            "source-a".into(),
            ExecutionHost::Service,
            &Err(CoreError::new(CoreErrorKind::ConfigCheckFailed, "bad", false).into()),
            true,
        );
        assert!(matches!(
            policy.snapshot().unwrap().outcome,
            AttemptOutcome::Unknown(_)
        ));
        policy
            .allow("source-a", ExecutionHost::Service, Trigger::SourceCommitted)
            .unwrap();
    }

    #[test]
    fn refused_target_is_scoped_to_host_and_forceable_by_explicit_request() {
        let mut policy = AttemptPolicy::default();
        policy.record(
            "source-a".into(),
            ExecutionHost::Local,
            &Err(anyhow::anyhow!("configuration refused")),
            false,
        );
        for trigger in [
            Trigger::Startup,
            Trigger::SourceCommitted,
            Trigger::ServiceReadiness,
            Trigger::CoreChanged,
            Trigger::Tick,
            Trigger::ServiceOperation,
        ] {
            assert!(
                policy
                    .allow("source-a", ExecutionHost::Local, trigger)
                    .unwrap_err()
                    .to_string()
                    .contains("configuration refused"),
                "{trigger:?}"
            );
        }
        for trigger in [
            Trigger::Start,
            Trigger::Retry,
            Trigger::BinaryReplaced { restart: true },
        ] {
            policy
                .allow("source-a", ExecutionHost::Local, trigger)
                .unwrap();
        }
        policy
            .allow("source-b", ExecutionHost::Local, Trigger::SourceCommitted)
            .unwrap();
        policy
            .allow(
                "source-a",
                ExecutionHost::Service,
                Trigger::ServiceReadiness,
            )
            .unwrap();
    }

    #[test]
    fn transient_unavailability_remains_retryable_and_unknown_is_not_a_refusal() {
        for kind in [
            CoreErrorKind::RevisionConflict,
            CoreErrorKind::OperationConflict,
            CoreErrorKind::QueueFull,
            CoreErrorKind::BackendUnavailable,
        ] {
            let mut policy = AttemptPolicy::default();
            let result = Err(CoreError::new(kind, "wait for runtime host", false).into());
            policy.record("current".into(), ExecutionHost::Service, &result, false);
            policy
                .allow("current", ExecutionHost::Service, Trigger::SourceCommitted)
                .unwrap();
        }
        let mut policy = AttemptPolicy::default();
        policy.record(
            "current".into(),
            ExecutionHost::Local,
            &Err(anyhow::anyhow!("unobserved submission")),
            true,
        );
        policy
            .allow("current", ExecutionHost::Local, Trigger::SourceCommitted)
            .unwrap();
    }

    #[test]
    fn refused_and_unobserved_core_errors_keep_their_original_typed_causes() {
        let core_error =
            CoreError::new(CoreErrorKind::ConfigCheckFailed, "bad runtime yaml", false);
        let refusal = Err(anyhow::Error::new(core_error.clone()));
        let mut policy = AttemptPolicy::default();
        policy.record("same".into(), ExecutionHost::Local, &refusal, false);
        let AttemptOutcome::Refused(cause) = &policy.snapshot().unwrap().outcome else {
            panic!("an actually refused core apply must remain refused");
        };
        assert_eq!(cause.core_kind(), Some(CoreErrorKind::ConfigCheckFailed));
        assert!(!cause.retryable());
        assert_eq!(
            serde_json::to_value(cause.as_ref()).unwrap()["kind"],
            "apply_runtime"
        );

        policy.record("same".into(), ExecutionHost::Local, &refusal, true);
        let AttemptOutcome::Unknown(cause) = &policy.snapshot().unwrap().outcome else {
            panic!("an unobserved core apply must remain unknown");
        };
        assert_eq!(cause.core_kind(), Some(CoreErrorKind::ConfigCheckFailed));
        assert_eq!(
            serde_json::to_value(cause.as_ref()).unwrap()["kind"],
            "submission_unobserved"
        );
    }

    #[test]
    fn only_concrete_s2_owner_steps_authorize_a_handoff_continuation() {
        use crate::client::reconciler::plan::OwnerPlan;

        let waiting = OwnershipTransitionPending::waiting("Service probe is unreadable");
        assert!(waiting.plan.is_none());
        assert!(waiting_dependency(&anyhow::Error::new(waiting)));

        let handoff = OwnershipTransitionPending::owner(OwnerPlan::RetireServiceThenLocal);
        assert_eq!(handoff.plan, Some(OwnerPlan::RetireServiceThenLocal));
        assert!(waiting_dependency(&anyhow::Error::new(handoff)));
    }

    #[test]
    fn service_release_and_source_supersession_are_waiting_dependencies() {
        let owner_error = anyhow::Error::new(ServiceFallbackDeferred {
            reason: "the shared Service lease is busy".into(),
        });
        assert!(waiting_dependency(&owner_error));
        assert!(owner_error.to_string().contains("ownership proof"));
        assert!(waiting_dependency(&anyhow::Error::new(
            CommittedTargetAdvanced
        )));
    }

    #[test]
    fn successful_explicit_retry_clears_the_previous_refusal() {
        let mut policy = AttemptPolicy::default();
        policy.record(
            "current".into(),
            ExecutionHost::Local,
            &Err(anyhow::anyhow!("initial refusal")),
            false,
        );
        assert!(
            policy
                .allow("current", ExecutionHost::Local, Trigger::SourceCommitted)
                .is_err()
        );
        policy.record("current".into(), ExecutionHost::Local, &Ok(()), false);
        policy
            .allow("current", ExecutionHost::Local, Trigger::SourceCommitted)
            .unwrap();
    }
}
