//! Shared ref S4 execution and post-apply effects.
use super::{
    attempt::OwnershipTransitionPending,
    authority::RuntimeSourceAuthority,
    committed::{Selection, SelectionChange},
    inputs::RuntimeInputs,
    mutation::{AppliedCandidate, ApplyOutcome},
    plan::Trigger,
    preparation::RuntimePreparation,
};
use crate::client::runtime_error::{self, core_failure};
use crate::{
    actor_v2::facade::{ReconcileReport, ReconcileResult},
    client::{
        core_lifecycle::ports::{PreparedRuntime, RuntimePreparationPort},
        runtime::RuntimeSnapshot,
    },
};
use chimera_contracts::runtime_error::RuntimeError;
use chimera_core_manager::{CoreError, CoreErrorKind};
use chimera_ipc::api::core::v2::{OperationOutputInfo, ReconcileOutcomeKind};
use std::sync::Arc;

use super::workflow::{WaitEvidence, naming};
use crate::client::{
    candidate_inspection::{CandidateEvidence, Retention},
    runtime::{RuntimeApplyReceipt, RuntimeSnapshotStore},
    runtime_inspection::CandidateStage,
};
use chimera_runtime_values::candidate::CandidateSnapshotId;
#[derive(Clone)]
pub struct CandidateContext {
    pub(crate) workflow: Arc<tokio::sync::Mutex<RuntimeReconciler>>,
    pub(crate) lifecycle: RuntimeSnapshotStore,
}
impl CandidateContext {
    pub(super) async fn hold_reportable(
        &self,
        conclusion: &super::Conclusion,
        attempt: Option<super::plan::Attempt>,
    ) {
        let mut attempts = self.workflow.lock().await;
        attempts.attempt = attempt;
        attempts
            .candidates
            .hold(&attempts.reportable_candidates(conclusion));
    }
    pub(super) async fn pending_publication(
        &self,
    ) -> (Option<String>, Option<CandidateSnapshotId>) {
        let mut attempts = self.workflow.lock().await;
        let pending = self.lifecycle.pending_confirmed_product();
        attempts.observe_pending(pending).await;
        let current = self.lifecycle.pending_confirmed_product();
        if !attempts.matches_pending(current.as_ref()) {
            attempts.pending_product = None;
        }

        // The owner can advance while evidence is written. Report the live
        // target even when the old evidence no longer belongs to it.
        let target = current.and_then(|(receipt, _)| receipt.target.clone());
        (target, attempts.maintenance_candidate())
    }
}
use super::workflow::RuntimeReconciler;
impl RuntimeReconciler {
    fn matches_pending(
        &self,
        receipt: Option<&(Arc<RuntimeApplyReceipt>, Arc<RuntimeSnapshot>)>,
    ) -> bool {
        match (&self.pending_product, receipt) {
            (Some((product, previous, _)), Some((current, snapshot))) => {
                Arc::ptr_eq(previous, current) && Arc::ptr_eq(product, snapshot)
            }
            (None, None) => true,
            _ => false,
        }
    }
    async fn observe_pending(
        &mut self,
        pending: Option<(Arc<RuntimeApplyReceipt>, Arc<RuntimeSnapshot>)>,
    ) {
        if self.matches_pending(pending.as_ref())
            && self
                .maintenance_candidate()
                .is_none_or(|id| self.candidates.holds(&id))
        {
            return;
        }
        self.pending_product = match pending {
            Some((receipt, product)) => {
                let evidence =
                    CandidateEvidence::of_snapshot(&product).at(CandidateStage::AppliedUnpublished);
                let id = self.candidates.keep(evidence, Retention::Pinned).await;
                Some((product, receipt, id))
            }
            None => None,
        };
    }
    pub(super) async fn name_attempt(
        &mut self,
        target: &str,
        outcome: ApplyOutcome,
        candidate: Option<CandidateEvidence>,
    ) -> ApplyOutcome {
        match outcome {
            ApplyOutcome::Applied(_) => {
                self.waiting_candidate = None;
                outcome
            }
            ApplyOutcome::Refused { cause } => {
                self.waiting_candidate = None;
                let kept = self.keep_attempt(&cause, candidate).await;
                ApplyOutcome::Refused {
                    cause: naming(cause, kept),
                }
            }
            ApplyOutcome::Unknown(cause) => {
                self.waiting_candidate = None;
                let kept = self.keep_attempt(&cause, candidate).await;
                ApplyOutcome::Unknown(naming(cause, kept))
            }
            ApplyOutcome::Waiting(cause) => {
                ApplyOutcome::Waiting(self.name_wait(target, cause, candidate).await)
            }
        }
    }

    /// Names the candidate `target` kept when it first waited, while the
    /// store still has it, or keeps `candidate`. A build that could not be
    /// kept is not tried again on every wait.
    pub(in crate::client) async fn name_wait(
        &mut self,
        target: &str,
        cause: Arc<RuntimeError>,
        candidate: Option<CandidateEvidence>,
    ) -> Arc<RuntimeError> {
        let previous = self
            .waiting_candidate
            .take()
            .filter(|(waiting, _)| waiting == target)
            .map(|(_, evidence)| evidence);
        let evidence = match previous {
            Some(WaitEvidence::Kept(id)) if self.candidates.holds(&id) => WaitEvidence::Kept(id),
            Some(WaitEvidence::Unkept) => WaitEvidence::Unkept,
            _ => match candidate.filter(|_| cause.carries_candidate_snapshot_id()) {
                None => WaitEvidence::Nothing,
                Some(candidate) => match self.candidates.keep(candidate, Retention::Pinned).await {
                    Some(id) => WaitEvidence::Kept(id),
                    None => WaitEvidence::Unkept,
                },
            },
        };
        let kept = match &evidence {
            WaitEvidence::Kept(id) => Some(id.clone()),
            WaitEvidence::Nothing | WaitEvidence::Unkept => None,
        };
        self.waiting_candidate = Some((target.to_owned(), evidence));
        naming(cause, kept)
    }

    async fn keep_attempt(
        &self,
        cause: &RuntimeError,
        candidate: Option<CandidateEvidence>,
    ) -> Option<chimera_runtime_values::candidate::CandidateSnapshotId> {
        let candidate = candidate.filter(|_| cause.carries_candidate_snapshot_id())?;
        self.candidates.keep(candidate, Retention::Pinned).await
    }
}
/// Pinned ref's `PreparedCandidate` preserves the selected profile/mode and
/// interruption decision; it has not yet submitted anything to the Core.
pub struct PreparedCandidate {
    pub runtime: PreparedRuntime,
    pub selection: Selection,
    pub interruption: Option<SelectionChange>,
}

/// S4's production committed-input preparation: one frozen inputs snapshot
/// determines both the exact PreparedRuntime bytes and its selection/effect
/// policy. This is ref's prepare_candidate without consuming an uncommitted
/// Checked proposal: those already enter the same Core owner via its inbox.
/// The sole CoreLifecycle actor later submits this exact prepared product.
pub async fn prepare_committed_candidate(
    preparation: &RuntimePreparation,
    inputs: RuntimeInputs,
    previous: Option<&Selection>,
    expected_target: &str,
) -> anyhow::Result<(PreparedCandidate, chimera_core_manager::CoreSpec)> {
    anyhow::ensure!(
        inputs.target_key().as_deref() == Some(expected_target),
        "committed runtime inputs changed during prepared build capture"
    );
    let (candidate, spec) = prepare_candidate(preparation, &mut None, previous, inputs).await?;
    anyhow::ensure!(
        candidate.runtime.target.as_deref() == Some(expected_target),
        "prepared runtime was built for a different source target"
    );
    Ok((candidate, spec))
}

/// Pinned ref `RuntimeReconciler::prepare_candidate` with owner dependencies
/// explicit. Checked products may only be supplied by their owning inbox;
/// committed convergence calls this with no uncommitted proposal.
pub async fn prepare_candidate(
    preparation: &RuntimePreparation,
    checked: &mut Option<PreparedRuntime>,
    applied_selection: Option<&Selection>,
    inputs: RuntimeInputs,
) -> Result<(PreparedCandidate, chimera_core_manager::CoreSpec), RuntimeError> {
    let selection = Selection::of(&inputs);
    let interruption = selection.interruption(applied_selection, &inputs.clash);
    let target = inputs.target_key();
    let runtime = match take_checked_for_target(checked, target.as_deref()) {
        Some(prepared) => prepared,
        None => match preparation.prepare_inputs(inputs).await {
            Ok(prepared) => prepared,
            Err(failure) => return Err(failure.keep(preparation.candidates(), None).await),
        },
    };
    let spec = match preparation.core_spec(&runtime.snapshot.target_core).await {
        Ok(spec) => spec,
        Err(source) => {
            return Err(preparation
                .keep(
                    RuntimeError::ResolveCoreBinary {
                        source,
                        candidate_snapshot_id: None,
                    },
                    &runtime.snapshot,
                )
                .await);
        }
    };
    Ok((
        PreparedCandidate {
            runtime,
            selection,
            interruption,
        },
        spec,
    ))
}

/// The exact `checked` reuse fence from pinned ref
/// `RuntimeReconciler::prepare_candidate`: use a prechecked document only when
/// its target is present and exactly matches fresh committed input identity.
/// Mismatches leave the checked candidate intact while the caller rebuilds;
/// they never turn a failed/absent check into an implicit success.
pub fn take_checked_for_target(
    checked: &mut Option<crate::client::core_lifecycle::ports::PreparedRuntime>,
    target: Option<&str>,
) -> Option<crate::client::core_lifecycle::ports::PreparedRuntime> {
    if target.is_some()
        && checked
            .as_ref()
            .is_some_and(|prepared| prepared.target.as_deref() == target)
    {
        checked.take()
    } else {
        None
    }
}

/// Ref Step::Apply is permission to submit one exact PreparedCandidate, not
/// permission to rebuild and submit different bytes through the old inline
/// Core path. A missing prepared candidate on a proven ref S4 step is a
/// dependency wait. Only a legacy/unproven planning route may use the old
/// adapter while the remaining migration is unfinished.
pub enum CommittedPreparedDispatch {
    Observed(anyhow::Result<()>),
    LegacyRecovery,
}

pub fn route_committed_prepared(
    ref_apply: bool,
    prepared: Option<anyhow::Result<()>>,
) -> CommittedPreparedDispatch {
    match prepared {
        Some(result) => CommittedPreparedDispatch::Observed(result),
        None if ref_apply => CommittedPreparedDispatch::Observed(Err(
            crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                "ref S4 Apply cannot prove a prepared candidate from the current committed source and selected Core; legacy Core submit is forbidden",
            )
            .into(),
        )),
        None => CommittedPreparedDispatch::LegacyRecovery,
    }
}

/// A one-shot post-Core connection effect waiting for the Actor's final
/// source-mailbox fence and Running verification. This does not own Core and
/// cannot be executed by the worker before Completed is accepted.
pub struct CheckedConnectionEffect {
    pub change: SelectionChange,
    pub replaced: Option<bool>,
    pub context: crate::client::core_lifecycle::apply::RuntimeApplyContext,
}

impl CheckedConnectionEffect {
    fn degradation(
        change: SelectionChange,
        message: String,
        cause: chimera_contracts::runtime::InterruptFailure,
    ) -> chimera_contracts::runtime::Degradation {
        use chimera_contracts::runtime::{Degradation, DegradationPhase, DegradationReason};
        Degradation {
            phase: DegradationPhase::SystemEffect,
            reason: match change {
                SelectionChange::Mode => DegradationReason::ModeInterruptionFailed { cause },
                SelectionChange::Profile => DegradationReason::ProfileInterruptionFailed { cause },
            },
            message,
            retryable: false,
        }
    }

    pub fn from_error(
        change: SelectionChange,
        error: crate::actor_v2::api::ApiError,
    ) -> chimera_contracts::runtime::Degradation {
        let cause = chimera_contracts::runtime::InterruptFailure::from(&error);
        Self::degradation(change, error.to_string(), cause)
    }

    /// An obsolete or unverified Core result must never close the old API;
    /// preserve its non-retryable one-shot effect as typed degradation.
    pub fn deferred(self, reason: &str) -> chimera_contracts::runtime::Degradation {
        Self::degradation(
            self.change,
            reason.to_owned(),
            chimera_contracts::runtime::InterruptFailure::Unavailable,
        )
    }

    pub async fn finish(self) -> Option<chimera_contracts::runtime::Degradation> {
        match self.replaced {
            Some(replaced) => {
                crate::client::core_lifecycle::CoreLifecycleWorkflow::finish_interruption(
                    self.context,
                    replaced,
                )
                .await
                .map(|error| Self::from_error(self.change, error))
            }
            None => Some(Self::degradation(
                self.change,
                "Core replacement outcome is unknown; connection interruption not attempted".into(),
                chimera_contracts::runtime::InterruptFailure::Unavailable,
            )),
        }
    }
}

/// Ref apply_prepared finishes a one-shot Mode/Profile connection change
/// only after the *single* CoreLifecycle mailbox has received its Core
/// terminal and verified the final committed source and Running receipt.
/// The source actor cannot finish this effect and stale apply results must
/// remain typed degradations, not accidentally disconnect a newer Core.
pub async fn finish_connection_effect(
    effect: CheckedConnectionEffect,
    result: &anyhow::Result<()>,
    verified_running: bool,
    source_advanced: bool,
) -> Option<chimera_contracts::runtime::Degradation> {
    if checked_mode_effect_can_finish(result, verified_running, source_advanced) {
        effect.finish().await
    } else {
        Some(effect.deferred(
            "Connection interruption was not settled: checked Core target was superseded or active runtime is unverified",
        ))
    }
}

/// A committed source CAS does not authorize a runtime effect. The Actor
/// must first establish a successful Core terminal, the applied Running
/// instance, and that no later source reached the same mailbox.
pub fn checked_mode_effect_can_finish(
    result: &anyhow::Result<()>,
    verified_running: bool,
    source_advanced: bool,
) -> bool {
    result.is_ok() && verified_running && !source_advanced
}

/// Ref's maintain(Retry) repairs the derived RuntimeProduct only when
/// the original committed target is still active. The authoritative Core
/// receipt remains owned and verified by the existing LocalRuntimeHost;
/// this maintenance must never submit runtime bytes or allocate a revision.
/// No automatic SourceCommitted/Tick replay of a stale pending product.
impl crate::client::core_lifecycle::CoreLifecycleWorkflow {
    pub(super) async fn retry_pending_product(&self, trigger: Trigger) -> anyhow::Result<bool> {
        if trigger != Trigger::Retry || self.outcome_uncertain() {
            return Ok(false);
        }
        let Some(pending) = self.pending_runtime_product_target() else {
            return Ok(false);
        };
        if !self
            .startup_target_identity()
            .await
            .is_ok_and(|current| current == pending)
        {
            return Ok(false);
        }
        if self.outcome_uncertain()
            || self.pending_runtime_product_target().as_deref() != Some(&pending)
        {
            return Ok(false);
        }
        let Some(runtime) = self.runtime_host.as_ref() else {
            #[cfg(any(test, feature = "test-support"))]
            return self.core.republish_pending_runtime_product(&pending).await;
            #[cfg(not(any(test, feature = "test-support")))]
            return Ok(false);
        };
        let Some(accepted) = self.active_runtime_receipt().await? else {
            return Ok(false);
        };
        if accepted.target.as_deref() != Some(pending.as_str()) {
            return Ok(false);
        }
        if !runtime.republish_pending_runtime_product(&accepted).await? {
            return Ok(false);
        }
        anyhow::ensure!(
            self.active_runtime_receipt()
                .await?
                .is_some_and(|current| Arc::ptr_eq(&current, &accepted)),
            "the active Core receipt changed while repairing runtime product publication"
        );
        Ok(true)
    }
}

/// The sole CoreLifecycle worker delegates its actual prepared submission
/// here, matching ref's RuntimeReconciler::submit_prepared boundary. This
/// function neither spawns an actor nor owns a second runtime session: the
/// caller supplies the existing CoreLifecyclePort and exact prepared bytes.
/// Return the independently observed upstream terminal alongside the legacy
/// Result so the mailbox can record the true Applied/Refused/Unknown outcome.
pub async fn submit_prepared(
    lifecycle: &crate::client::core_lifecycle::CoreLifecycleWorkflow,
    prepared: PreparedRuntime,
    spec: chimera_core_manager::CoreSpec,
) -> (
    Option<ApplyOutcome>,
    anyhow::Result<crate::client::core_lifecycle::ports::PreparedCoreSettlement>,
) {
    let snapshot = prepared.snapshot.clone();
    let target = prepared.target.clone();
    let (outcome, result) = match lifecycle.submit_runtime(prepared, spec).await {
        Ok(verdict) => settle_prepared_submission(verdict),
        Err(error) => {
            let outcome = if let Some(cause) = error.downcast_ref::<Arc<RuntimeError>>() {
                Some(ApplyOutcome::Refused {
                    cause: cause.clone(),
                })
            } else if let Some(cause) = error.downcast_ref::<CoreError>() {
                Some(if lifecycle.outcome_uncertain() {
                    unknown_outcome(cause.clone())
                } else {
                    not_submitted_outcome(cause.clone())
                })
            } else {
                None
            };
            (outcome, Err(error))
        }
    };
    let outcome = match (outcome, lifecycle.candidates.as_ref(), target) {
        (Some(outcome), Some(context), Some(target)) => {
            let mut attempts = context.workflow.lock().await;
            Some(
                attempts
                    .name_attempt(
                        &target,
                        outcome,
                        Some(CandidateEvidence::of_snapshot(&snapshot)),
                    )
                    .await,
            )
        }
        (other, _, _) => other,
    };
    (outcome, result)
}

/// Project ref's prepared Core terminal once, preserving the exact accepted
/// product and rolled-back/unknown evidence without fabricating an Applied
/// candidate from an unverified legacy port.
pub fn settle_prepared_submission(
    verdict: crate::client::core_lifecycle::ports::RuntimeSubmission,
) -> (
    Option<ApplyOutcome>,
    anyhow::Result<crate::client::core_lifecycle::ports::PreparedCoreSettlement>,
) {
    use crate::client::core_lifecycle::ports::RuntimeSubmission;
    let mapped = prepared_submission_outcome(&verdict);
    if let RuntimeSubmission::Applied(applied) = &verdict
        && let Some(ApplyOutcome::Applied(candidate)) = mapped.as_ref()
        && (applied.replaced != Some(candidate.replaced)
            || !applied
                .product
                .as_ref()
                .is_some_and(|product| Arc::ptr_eq(product, &candidate.product)))
    {
        return (
            mapped,
            Err(anyhow::anyhow!(
                "upstream AppliedCandidate is not the exact confirmed Core settlement"
            )),
        );
    }
    let result = verdict.into_applied();
    (mapped, result)
}

// Pinned ref/client/reconciler/apply.rs::not_submitted_outcome.
// Only four dependency kinds are waiting, regardless of retryable hint.
fn not_submitted_outcome(error: chimera_core_manager::CoreError) -> ApplyOutcome {
    let waiting = matches!(
        error.kind,
        Some(
            CoreErrorKind::RevisionConflict
                | CoreErrorKind::OperationConflict
                | CoreErrorKind::QueueFull
                | CoreErrorKind::BackendUnavailable
        )
    );
    let error = Arc::new(RuntimeError::ApplyRuntime {
        failure: runtime_error::core_failure(error),
        candidate_snapshot_id: None,
    });
    if waiting {
        ApplyOutcome::Waiting(error)
    } else {
        ApplyOutcome::Refused { cause: error }
    }
}

pub fn replaced_runtime(report: &ReconcileReport) -> bool {
    matches!(
        &report.output,
        OperationOutputInfo::Reconciled(outcome)
            if matches!(
                outcome.outcome,
                ReconcileOutcomeKind::Started
                    | ReconcileOutcomeKind::Restarted
                    | ReconcileOutcomeKind::Switched
            )
    )
}

/// Ref's `submit_prepared` outcome projection against Chimera's existing Core
/// facade. This is a classification of evidence, *not* a submission, an ACK,
/// or a producer of the published runtime document.
/// The already-admitted CoreLifecycle route now returns the same typed
/// Applied/RolledBack/Unknown evidence as the upstream facade. Only a fully
/// confirmed host/status report may become an AppliedCandidate; legacy ports
/// with no router report intentionally yield None for their Applied arm.
pub fn prepared_submission_outcome(
    verdict: &crate::client::core_lifecycle::ports::RuntimeSubmission,
) -> Option<ApplyOutcome> {
    use crate::client::core_lifecycle::ports::RuntimeSubmission;
    match verdict {
        RuntimeSubmission::Applied(settlement) => {
            let receipt = settlement.confirmed.as_ref()?;
            settlement
                .validate_identity(receipt.target.as_deref()?)
                .ok()?;
            let report = settlement.report.as_ref()?.as_ref().clone();
            let product = settlement.product.as_ref()?.clone();
            Some(submission_outcome(
                ReconcileResult::Reconciled(report),
                product,
            ))
        }
        RuntimeSubmission::RolledBack(outcome) => {
            Some(rolled_back_outcome(outcome.failed_apply.clone()))
        }
        RuntimeSubmission::NotSubmitted(error) => Some(not_submitted_outcome(error.clone())),
        RuntimeSubmission::Unchanged(error) => Some(unchanged_outcome(error.clone())),
        RuntimeSubmission::Unknown(error) => Some(unknown_outcome(error.clone())),
    }
}

pub fn submission_outcome(result: ReconcileResult, product: Arc<RuntimeSnapshot>) -> ApplyOutcome {
    match result {
        ReconcileResult::Reconciled(report) => ApplyOutcome::Applied(AppliedCandidate {
            replaced: replaced_runtime(&report),
            product,
            report: Box::new(report),
        }),
        ReconcileResult::RolledBack(report) => rolled_back_outcome(report.failed_apply),
        ReconcileResult::Unknown(uncertain) => unknown_outcome(uncertain.error),
        ReconcileResult::NotSubmitted(error) => not_submitted_outcome(error),
        ReconcileResult::Unchanged(error) => unchanged_outcome(error),
    }
}

fn rolled_back_outcome(reason: Option<String>) -> ApplyOutcome {
    ApplyOutcome::Refused {
        cause: Arc::new(RuntimeError::CoreRolledBack {
            reason,
            candidate_snapshot_id: None,
        }),
    }
}

fn unknown_outcome(error: CoreError) -> ApplyOutcome {
    ApplyOutcome::Unknown(Arc::new(RuntimeError::SubmissionUnobserved {
        candidate_snapshot_id: None,
        failure: core_failure(error),
    }))
}

fn unchanged_outcome(error: CoreError) -> ApplyOutcome {
    ApplyOutcome::Refused {
        cause: Arc::new(RuntimeError::ApplyRuntime {
            candidate_snapshot_id: None,
            failure: core_failure(error),
        }),
    }
}

/// Perform the actual checked submission. A newer source or uncertain
/// Core cannot settle its selection or one-shot connection effect.
pub async fn apply_checked(
    lifecycle: &crate::client::core_lifecycle::CoreLifecycleWorkflow,
    operation_id: chimera_core_manager::OperationId,
    prepared: PreparedRuntime,
    core_spec: chimera_core_manager::CoreSpec,
    domain: super::committed::SourceDomain,
    version: chimera_state_engine::Version,
    authority: &dyn RuntimeSourceAuthority,
    interrupt_mode: bool,
    previous: Option<&Selection>,
    observe: impl FnOnce(Option<ApplyOutcome>) + Send,
) -> anyhow::Result<(
    Option<Selection>,
    Option<SelectionChange>,
    crate::client::core_lifecycle::apply::RuntimeApplyContext,
    Option<bool>,
)> {
    let checked_target = prepared
        .target
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("checked runtime has no source target identity"))?
        .to_owned();
    async {
        let interruption = if interrupt_mode {
            // Source-owned raw Clash patch has already proved that its
            // durable transition changes mode and requests interruption.
            // Do not depend on a possibly absent startup selection:
            // the one-shot intent belongs to this exact Checked receipt.
            authority.verify(domain, *version, &checked_target).await?;
            Some(SelectionChange::Mode)
        } else {
            authority
                .verify_interruption(domain, *version, &checked_target, previous)
                .await?
        };
        // Capture only the pre-apply instance-bound controller. A failed
        // capture is a post-commit effect degradation, not a Core refusal.
        let context = lifecycle
            .prepare_apply(
                operation_id,
                crate::client::core_lifecycle::apply::RuntimeApplyOptions {
                    interrupt_connections: interruption
                        .map(|_| crate::connections::ConnectionScope::All),
                },
            )
            .await;
        authority.verify(domain, *version, &checked_target).await?;
        if lifecycle.outcome_uncertain() {
            return Err(OwnershipTransitionPending::waiting(
                "the Core outcome became uncertain before checked S4 submission",
            )
            .into());
        }
        let (mapped, result) = submit_prepared(lifecycle, prepared, core_spec).await;
        observe(mapped);
        let applied = result?;
        applied.validate_identity(&checked_target)?;
        // No stale source may be promoted into applied_selection, and
        // an obsolete Core result cannot settle current runtime effects.
        let selection = authority
            .verify_selection(domain, *version, &checked_target)
            .await?;
        Ok::<_, anyhow::Error>((selection, interruption, context, applied.replaced))
    }
    .await
}

#[cfg(test)]
mod desktop_regression_tests {
    use super::*;
    use crate::actor_v2::{
        CoreStatusProjection, EndpointConnectivity,
        facade::{AppliedConfigBinding, RolledBackReport, UncertainReconcile},
    };
    use crate::client::runtime::RuntimeRevisionAllocator;
    use crate::client::{
        ports::SessionPortResolver, reconciler::ports::RuntimeBuildPort,
        runtime::RuntimeSnapshotStore,
    };
    use crate::state::PersistentStateManagerSetup;
    use crate::state::mutation::{ProfileContentLock, ProfileContentReader};
    use chimera_config::application::ClashCore;
    use chimera_config::{
        application::ChimeraAppConfig, clash::config::ClashConfig, profile::Profiles,
    };
    use chimera_contracts::execution_host::ExecutionHost;
    use chimera_core_manager::OperationId;
    use chimera_ipc::api::{
        core::v2::{ReconcileOutcomeInfo, ReconcileOutcomeKind},
        status::ConfigRevisionInfo,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn ref_apply_without_proven_prepared_candidate_never_uses_legacy_core() {
        let CommittedPreparedDispatch::Observed(Err(error)) = route_committed_prepared(true, None)
        else {
            panic!("ref Step::Apply must not become an inline Core submit");
        };
        assert!(
            error
                .downcast_ref::<crate::client::reconciler::attempt::OwnershipTransitionPending>()
                .is_some()
        );
        assert!(crate::client::reconciler::attempt::waiting_dependency(
            &error
        ));
        assert!(
            error
                .to_string()
                .contains("legacy Core submit is forbidden")
        );
    }

    #[test]
    fn only_unproven_legacy_planning_can_rebuild_and_submit_inline() {
        assert!(matches!(
            route_committed_prepared(false, None),
            CommittedPreparedDispatch::LegacyRecovery
        ));
        assert!(matches!(
            route_committed_prepared(true, Some(Ok(()))),
            CommittedPreparedDispatch::Observed(Ok(()))
        ));
        let refused = route_committed_prepared(
            false,
            Some(Err(anyhow::anyhow!("candidate preparation refused"))),
        );
        assert!(matches!(
            refused,
            CommittedPreparedDispatch::Observed(Err(_))
        ));
    }

    fn product() -> Arc<RuntimeSnapshot> {
        Arc::new(RuntimeSnapshot::new(
            RuntimeRevisionAllocator::new().allocate().unwrap(),
            ClashCore::Mihomo,
            b"mode: rule\n".to_vec(),
            serde_yaml::Mapping::new(),
        ))
    }

    fn status() -> CoreStatusProjection {
        CoreStatusProjection {
            host: ExecutionHost::Local,
            generation: 3,
            connectivity: EndpointConnectivity::Connected,
            snapshot: None,
        }
    }

    fn revision() -> ConfigRevisionInfo {
        ConfigRevisionInfo {
            epoch: 1,
            generation: 2,
            source_hash: "source".into(),
            effective_hash: "effective".into(),
        }
    }

    fn checked_fixture(
        target: Option<&str>,
    ) -> crate::client::core_lifecycle::ports::PreparedRuntime {
        use crate::actor_v2::intent::RuntimeIntentBuilder;
        use chimera_core_manager::{LocalIpcPolicy, LocalIpcSettings};
        let snapshot = product();
        let core_type = (&ClashCore::Mihomo).into();
        let intent = Arc::new(RuntimeIntentBuilder::build(
            core_type,
            Arc::from(std::str::from_utf8(snapshot.product_bytes()).unwrap()),
            LocalIpcSettings {
                policy: LocalIpcPolicy::Prefer,
                keep_http_controller: true,
            },
        ));
        crate::client::core_lifecycle::ports::PreparedRuntime {
            snapshot,
            intent,
            ports: crate::client::ports::CandidatePortBindings::default(),
            target: target.map(str::to_string),
        }
    }

    #[test]
    fn checked_product_is_consumed_only_for_the_exact_committed_target() {
        let mut checked = Some(checked_fixture(Some("candidate-a")));
        let snapshot = checked.as_ref().unwrap().snapshot.clone();
        assert!(take_checked_for_target(&mut checked, None).is_none());
        assert!(take_checked_for_target(&mut checked, Some("candidate-b")).is_none());
        assert!(
            checked.is_some(),
            "a mismatched check is not discarded or applied"
        );
        let accepted = take_checked_for_target(&mut checked, Some("candidate-a")).unwrap();
        assert!(Arc::ptr_eq(&accepted.snapshot, &snapshot));
        assert_eq!(
            accepted.intent.config_text.as_bytes(),
            accepted.snapshot.product_bytes()
        );
        assert!(checked.is_none());
        assert!(take_checked_for_target(&mut checked, Some("candidate-a")).is_none());
        let mut missing_target = Some(checked_fixture(None));
        assert!(take_checked_for_target(&mut missing_target, None).is_none());
        assert!(
            missing_target.is_some(),
            "absent identities cannot validate each other"
        );
    }

    #[test]
    fn prepared_applied_candidate_requires_exact_core_report_and_product_binding() {
        use crate::actor_v2::endpoint::CoreStatusSnapshot;
        use crate::client::core_lifecycle::ports::{
            PreparedCoreSettlement, PreparedProductPublication, RuntimeSubmission,
        };
        use chimera_core_manager::CoreKind;
        use chimera_ipc::api::status::CoreStateDetail;

        let product = product();
        let mut receipt = crate::client::ports::test_runtime_receipt(Default::default());
        receipt.target = Some("committed-source-9".into());
        receipt.revision = product.revision;
        receipt.config_digest = chimera_core_manager::payload_digest(product.product_bytes());
        receipt.applied_revision = revision();
        receipt.controller_generation = Some(3);
        receipt.artifact = Some(product.clone());
        let receipt = Arc::new(receipt);
        let mut router_status = status();
        router_status.snapshot = Some(CoreStatusSnapshot {
            instance_id: Some("core-instance".into()),
            controller: None,
            state: Some(CoreStateDetail::Running { epoch: 1, pid: 27 }),
            state_changed_at: 14,
            revision: Some(revision().id()),
            source_hash: Some(revision().source_hash.clone()),
            healthy: Some(true),
            applied_kind: Some(CoreKind::Mihomo),
        });
        let outcome = ReconcileOutcomeInfo {
            outcome: ReconcileOutcomeKind::Started,
            revision: revision(),
            warning: Some("the Core applied with a durability warning".into()),
            failed_apply: None,
        };
        let report = ReconcileReport {
            applied: AppliedConfigBinding {
                revision: revision(),
                host: ExecutionHost::Local,
                generation: 3,
            },
            effective_config: None,
            output: OperationOutputInfo::Reconciled(outcome.clone()),
            status: router_status,
        };
        let candidate = PreparedCoreSettlement {
            report: Some(Box::new(report.clone())),
            outcome: Some(outcome),
            replaced: Some(true),
            confirmed: Some(receipt),
            product: Some(product.clone()),
            publication: PreparedProductPublication::Published,
        };
        candidate.validate_identity("committed-source-9").unwrap();
        match prepared_submission_outcome(&RuntimeSubmission::Applied(candidate.clone())) {
            Some(ApplyOutcome::Applied(applied)) => {
                assert!(applied.replaced);
                assert!(Arc::ptr_eq(&applied.product, &product));
                assert_eq!(applied.report.output, report.output);
            }
            other => panic!(
                "real terminal Core proof must become the upstream AppliedCandidate: {other:?}"
            ),
        }
        let mut stale = candidate;
        stale.outcome.as_mut().unwrap().revision.generation += 1;
        assert!(
            prepared_submission_outcome(&RuntimeSubmission::Applied(stale)).is_none(),
            "a mismatched Core terminal must not become an AppliedCandidate"
        );
    }

    #[test]
    fn prepared_terminal_outcomes_preserve_ref_rollback_unknown_and_unobserved() {
        use crate::client::core_lifecycle::ports::{
            PreparedCoreSettlement, PreparedProductPublication, RuntimeSubmission,
        };
        let rollback = RuntimeSubmission::RolledBack(ReconcileOutcomeInfo {
            outcome: ReconcileOutcomeKind::RolledBack,
            revision: revision(),
            warning: None,
            failed_apply: Some("old Core config was restored".into()),
        });
        assert!(matches!(
            prepared_submission_outcome(&rollback),
            Some(ApplyOutcome::Refused {cause})
            if matches!(cause.as_ref(), RuntimeError::CoreRolledBack {reason: Some(reason), ..}
                if reason == "old Core config was restored")
        ));

        let operation_id = OperationId::generate();
        let unknown = RuntimeSubmission::Unknown(
            CoreError::new(
                CoreErrorKind::BackendUnavailable,
                "lost operation terminal",
                true,
            )
            .with_operation(operation_id.clone()),
        );
        assert!(matches!(
            prepared_submission_outcome(&unknown),
            Some(ApplyOutcome::Unknown(cause))
            if matches!(cause.as_ref(), RuntimeError::SubmissionUnobserved {failure, ..}
                if failure.kind == Some(CoreErrorKind::BackendUnavailable)
                    && failure.retryable
                    && failure.operation_id.as_deref() == Some(operation_id.to_string().as_str()))
        ));

        let compat = RuntimeSubmission::Applied(PreparedCoreSettlement {
            report: None,
            outcome: None,
            replaced: None,
            confirmed: None,
            product: None,
            publication: PreparedProductPublication::Unobserved,
        });
        assert!(
            prepared_submission_outcome(&compat).is_none(),
            "the legacy Core bridge must not invent a ReconcileReport or AppliedCandidate"
        );
    }

    #[test]
    fn production_s4_terminal_preserves_rollback_unknown_and_unobserved() {
        use crate::client::core_lifecycle::ports::{
            PreparedCoreSettlement, PreparedProductPublication, PreparedRolledBack,
            RuntimeSubmission,
        };
        let rollback = RuntimeSubmission::RolledBack(ReconcileOutcomeInfo {
            outcome: ReconcileOutcomeKind::RolledBack,
            revision: revision(),
            warning: None,
            failed_apply: Some("rolled back to previous runtime".into()),
        });
        let (outcome, result) = settle_prepared_submission(rollback);
        assert!(matches!(
            outcome,
            Some(ApplyOutcome::Refused {cause})
                if matches!(cause.as_ref(), RuntimeError::CoreRolledBack {reason: Some(reason), ..}
                    if reason == "rolled back to previous runtime")
        ));
        assert!(
            result
                .unwrap_err()
                .downcast_ref::<PreparedRolledBack>()
                .is_some()
        );

        let operation = OperationId::generate();
        let (outcome, result) = settle_prepared_submission(RuntimeSubmission::Unknown(
            CoreError::new(CoreErrorKind::BackendUnavailable, "unknown operation", true)
                .with_operation(operation.clone()),
        ));
        assert!(matches!(
            outcome,
            Some(ApplyOutcome::Unknown(cause))
                if matches!(cause.as_ref(), RuntimeError::SubmissionUnobserved {failure, ..}
                    if failure.operation_id.as_deref() == Some(operation.to_string().as_str()))
        ));
        assert_eq!(
            result
                .unwrap_err()
                .downcast_ref::<CoreError>()
                .and_then(|error| error.operation_id.as_ref()),
            Some(&operation),
        );

        let (outcome, result) =
            settle_prepared_submission(RuntimeSubmission::Applied(PreparedCoreSettlement {
                report: None,
                outcome: None,
                replaced: None,
                confirmed: None,
                product: None,
                publication: PreparedProductPublication::Unobserved,
            }));
        assert!(
            outcome.is_none(),
            "an unobserved compatibility terminal cannot claim Applied"
        );
        assert!(
            result.is_ok(),
            "the legacy port retains its original Result semantics"
        );
    }

    #[test]
    fn prepared_not_submitted_and_unchanged_retain_distinct_ref_classification() {
        use crate::client::core_lifecycle::ports::RuntimeSubmission;
        let operation = OperationId::generate();
        let error = CoreError::new(CoreErrorKind::RevisionConflict, "stale revision", true)
            .with_operation(operation.clone());
        for (submission, waiting) in [
            (RuntimeSubmission::NotSubmitted(error.clone()), true),
            (RuntimeSubmission::Unchanged(error.clone()), false),
        ] {
            let (outcome, result) = settle_prepared_submission(submission);
            let result = result.map(|_| ());
            let observed = super::super::attempt::observed_apply_verdict(
                &result,
                false,
                false,
                outcome.as_ref(),
            );
            let cause = match observed {
                super::super::attempt::LegacyApplyVerdict::Waiting(cause) if waiting => cause,
                super::super::attempt::LegacyApplyVerdict::Refused(cause) if !waiting => cause,
                _ => panic!("a terminal refusal must not become an admission wait"),
            };
            let failure = cause.core_failure().unwrap();
            assert_eq!(failure.kind, Some(CoreErrorKind::RevisionConflict));
            assert_eq!(
                failure.operation_id.as_deref(),
                Some(operation.to_string().as_str())
            );
            assert!(failure.retryable);
        }
    }

    #[tokio::test]
    async fn completion_does_not_interrupt_without_final_running_and_source_proof() {
        use chimera_contracts::runtime::{DegradationPhase, DegradationReason, InterruptFailure};
        let effect = || CheckedConnectionEffect {
            change: SelectionChange::Mode,
            replaced: Some(false),
            context: crate::client::core_lifecycle::apply::RuntimeApplyContext::from_captured(Err(
                crate::actor_v2::api::ApiError::Stale,
            )),
        };

        let stale = finish_connection_effect(effect(), &Ok(()), true, true)
            .await
            .expect("superseded completion must remain typed effect debt");
        assert!(matches!(
            stale.reason,
            DegradationReason::ModeInterruptionFailed {
                cause: InterruptFailure::Unavailable
            }
        ));
        assert_eq!(stale.phase, DegradationPhase::SystemEffect);
        assert!(!stale.retryable);
        assert!(stale.message.contains("superseded"));

        let unverified = finish_connection_effect(effect(), &Ok(()), false, false)
            .await
            .expect("unverified Running receipt must defer interruption");
        assert!(matches!(
            unverified.reason,
            DegradationReason::ModeInterruptionFailed {
                cause: InterruptFailure::Unavailable
            }
        ));
        let refused = finish_connection_effect(
            effect(),
            &Err(anyhow::anyhow!("Core refused candidate")),
            true,
            false,
        )
        .await
        .expect("rejected Core terminal cannot finish interruption");
        assert!(refused.message.contains("not settled"));
    }

    #[tokio::test]
    async fn confirmed_s4_effect_uses_previous_instance_and_typed_errors() {
        use chimera_contracts::runtime::{DegradationReason, InterruptFailure};
        let already_replaced = CheckedConnectionEffect {
            change: SelectionChange::Profile,
            replaced: Some(true),
            context: crate::client::core_lifecycle::apply::RuntimeApplyContext::from_captured(Err(
                crate::actor_v2::api::ApiError::Unavailable("old API already gone".into()),
            )),
        };
        assert!(
            finish_connection_effect(already_replaced, &Ok(()), true, false)
                .await
                .is_none(),
            "a replaced Core already retired the old connections"
        );
        let in_place = CheckedConnectionEffect {
            change: SelectionChange::Profile,
            replaced: Some(false),
            context: crate::client::core_lifecycle::apply::RuntimeApplyContext::from_captured(Err(
                crate::actor_v2::api::ApiError::Stale,
            )),
        };
        let failed = finish_connection_effect(in_place, &Ok(()), true, false)
            .await
            .expect("failed old-instance API must preserve ref's typed error");
        assert!(matches!(
            failed.reason,
            DegradationReason::ProfileInterruptionFailed {
                cause: InterruptFailure::Stale
            }
        ));

        let replacement_unknown = CheckedConnectionEffect {
            change: SelectionChange::Profile,
            replaced: None,
            context: crate::client::core_lifecycle::apply::RuntimeApplyContext::from_captured(Ok(
                None,
            )),
        };
        let degraded = finish_connection_effect(replacement_unknown, &Ok(()), true, false)
            .await
            .expect("unknown replacement must never infer successful interruption");
        assert!(matches!(
            degraded.reason,
            DegradationReason::ProfileInterruptionFailed {
                cause: InterruptFailure::Unavailable
            }
        ));
    }

    #[test]
    fn not_submitted_waits_only_for_upstream_dependency_kinds() {
        for kind in [
            None,
            Some(CoreErrorKind::Internal),
            Some(CoreErrorKind::ConfigCheckFailed),
            Some(CoreErrorKind::ShuttingDown),
            Some(CoreErrorKind::RevisionConflict),
            Some(CoreErrorKind::OperationConflict),
            Some(CoreErrorKind::QueueFull),
            Some(CoreErrorKind::BackendUnavailable),
        ] {
            for retryable in [false, true] {
                let failure = CoreError {
                    kind,
                    message: "original failure".into(),
                    retryable,
                    operation_id: Some(OperationId::generate()),
                };
                let expected_id = failure.operation_id.unwrap().to_string();
                let outcome = not_submitted_outcome(failure);
                let waiting = matches!(
                    kind,
                    Some(
                        CoreErrorKind::RevisionConflict
                            | CoreErrorKind::OperationConflict
                            | CoreErrorKind::QueueFull
                            | CoreErrorKind::BackendUnavailable
                    )
                );
                let cause = match outcome {
                    ApplyOutcome::Waiting(cause) => {
                        assert!(waiting, "{kind:?}");
                        cause
                    }
                    ApplyOutcome::Refused { cause } => {
                        assert!(!waiting, "{kind:?}");
                        cause
                    }
                    outcome => panic!("unexpected classification: {outcome:?}"),
                };
                assert_eq!(cause.core_kind(), kind);
                assert_eq!(
                    cause.core_failure().unwrap().operation_id.as_deref(),
                    Some(expected_id.as_str())
                );
                assert_eq!(cause.core_failure().unwrap().retryable, retryable);
            }
        }
    }

    #[test]
    fn a_confirmed_reconcile_preserves_product_and_replacement_evidence() {
        for kind in [
            ReconcileOutcomeKind::Started,
            ReconcileOutcomeKind::Noop,
            ReconcileOutcomeKind::Restarted,
            ReconcileOutcomeKind::Switched,
        ] {
            let source = product();
            let report = ReconcileReport {
                applied: AppliedConfigBinding {
                    revision: revision(),
                    host: ExecutionHost::Local,
                    generation: 3,
                },
                effective_config: None,
                output: OperationOutputInfo::Reconciled(ReconcileOutcomeInfo {
                    outcome: kind,
                    revision: revision(),
                    warning: None,
                    failed_apply: None,
                }),
                status: status(),
            };
            let expected_replaced = matches!(
                kind,
                ReconcileOutcomeKind::Started
                    | ReconcileOutcomeKind::Restarted
                    | ReconcileOutcomeKind::Switched
            );
            match submission_outcome(ReconcileResult::Reconciled(report.clone()), source.clone()) {
                ApplyOutcome::Applied(applied) => {
                    assert!(Arc::ptr_eq(&applied.product, &source));
                    assert_eq!(applied.replaced, expected_replaced);
                    assert_eq!(applied.report.output, report.output);
                }
                outcome => panic!("confirmed reconcile was lost: {outcome:?}"),
            }
        }
    }

    #[test]
    fn rollback_and_unobserved_outcome_never_claim_apply_success() {
        let report = RolledBackReport {
            restored: AppliedConfigBinding {
                revision: revision(),
                host: ExecutionHost::Local,
                generation: 3,
            },
            failed_apply: Some("invalid candidate".into()),
            output: OperationOutputInfo::Stopped,
            status: status(),
        };
        assert!(
            matches!(submission_outcome(ReconcileResult::RolledBack(report), product()),
            ApplyOutcome::Refused {cause} if matches!(cause.as_ref(), RuntimeError::CoreRolledBack {reason: Some(reason), ..} if reason == "invalid candidate"))
        );
        let uncertainty = UncertainReconcile {
            error: CoreError::new(CoreErrorKind::BackendUnavailable, "lost reply", true)
                .with_operation(OperationId::generate()),
            status: status(),
        };
        assert!(
            matches!(submission_outcome(ReconcileResult::Unknown(uncertainty), product()),
            ApplyOutcome::Unknown(cause) if matches!(cause.as_ref(), RuntimeError::SubmissionUnobserved {failure, ..} if failure.kind == Some(CoreErrorKind::BackendUnavailable) && failure.retryable && failure.operation_id.is_some()))
        );
        assert!(
            matches!(submission_outcome(ReconcileResult::Unchanged(CoreError::new(CoreErrorKind::ApplyFailed, "unchanged", false)), product()),
            ApplyOutcome::Refused {cause} if matches!(cause.as_ref(), RuntimeError::ApplyRuntime {failure, ..} if failure.kind == Some(CoreErrorKind::ApplyFailed)))
        );
    }

    #[derive(Default)]
    struct CountingBuildPort(AtomicUsize);

    #[async_trait::async_trait]
    impl RuntimeBuildPort for CountingBuildPort {
        async fn capture_content(
            &self,
            _: &Profiles,
        ) -> super::super::inputs::FrozenProfileContent {
            Default::default()
        }
        async fn core_spec(
            &self,
            core: &ClashCore,
        ) -> Result<chimera_core_manager::CoreSpec, crate::client::core_spec::CoreSpecError>
        {
            crate::client::core_spec::resolve_with(core, |_, _| {
                Ok(std::path::PathBuf::from("/tmp/ref-core"))
            })
        }
        async fn build(
            &self,
            revision: crate::client::runtime::RuntimeRevision,
            inputs: RuntimeInputs,
            _: chimera_config::runtime::executor::ResolvedPortBindings,
            _: bool,
        ) -> Result<Arc<RuntimeSnapshot>, crate::client::reconciler::ports::RuntimeBuildFailure>
        {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(Arc::new(RuntimeSnapshot::new(
                revision,
                inputs.app.core,
                b"mode: rule\n".to_vec(),
                serde_yaml::Mapping::new(),
            )))
        }
        async fn publish(
            &self,
            _: &RuntimeSnapshot,
        ) -> Result<(), chimera_contracts::publish::PublishRuntimeError> {
            panic!("a candidate preparation must not publish runtime")
        }
    }

    async fn build_preparation() -> (RuntimePreparation, Arc<CountingBuildPort>, RuntimeInputs) {
        let temp = tempfile::tempdir().unwrap();
        let manager = PersistentStateManagerSetup::<Profiles>::builder()
            .config_path(
                camino::Utf8PathBuf::from_path_buf(temp.path().join("profiles.yaml")).unwrap(),
            )
            .assemble()
            .from_state(Profiles::default())
            .await
            .unwrap();
        let builder = Arc::new(CountingBuildPort::default());
        let lifecycle = RuntimeSnapshotStore::default();
        let preparation = RuntimePreparation::from_session(
            ProfileContentReader::new(manager.snapshot_handle(), ProfileContentLock::default()),
            builder.clone(),
            crate::client::ports::RuntimePreparationSession {
                ports: Arc::new(SessionPortResolver::new(lifecycle)),
            },
        );
        let inputs = RuntimeInputs {
            script_storage_revision: 0,
            app: ChimeraAppConfig {
                core: ClashCore::Mihomo,
                ..Default::default()
            },
            clash: ClashConfig::default(),
            profiles: Arc::new(Profiles::default()),
            content: Default::default(),
        };
        (preparation, builder, inputs)
    }

    #[tokio::test]
    async fn upstream_prepare_candidate_reuses_checked_product_only_for_exact_target() {
        let (preparation, builder, inputs) = build_preparation().await;
        let mut checked = Some(checked_fixture(inputs.target_key().as_deref()));
        let original = checked.as_ref().unwrap().snapshot.clone();
        let (accepted, spec) = prepare_candidate(&preparation, &mut checked, None, inputs.clone())
            .await
            .unwrap_or_else(|outcome| panic!("checked candidate was not accepted: {outcome:?}"));
        assert_eq!(spec.kind, chimera_core_manager::CoreKind::Mihomo);
        assert!(Arc::ptr_eq(&accepted.runtime.snapshot, &original));
        assert!(checked.is_none());
        assert!(accepted.interruption.is_none());
        assert_eq!(builder.0.load(Ordering::Relaxed), 0);

        let mut stale = Some(checked_fixture(Some("stale-target")));
        let (accepted, _) = prepare_candidate(&preparation, &mut stale, None, inputs)
            .await
            .unwrap_or_else(|outcome| panic!("fresh target was not rebuilt: {outcome:?}"));
        assert_eq!(builder.0.load(Ordering::Relaxed), 1);
        assert_eq!(accepted.runtime.snapshot.product_bytes(), b"mode: rule\n");
        assert!(
            stale.is_some(),
            "mismatched checked document must not be consumed"
        );
    }
}

#[cfg(test)]
mod submission_tests {
    use std::error::Error as _;

    use chimera_core_manager::CoreErrorKind;
    use chimera_core_manager::{CoreError, OperationId};

    use crate::client::runtime_error;
    use chimera_runtime_values::runtime_error::{CoreFailure, RuntimeError};

    // Guards classifying only these four kinds as dependencies, regardless of the retryable hint.
    #[test]
    fn not_submitted_waits_only_for_conflicts_and_unavailable_dependencies() {
        for kind in [
            None,
            Some(CoreErrorKind::Internal),
            Some(CoreErrorKind::ConfigCheckFailed),
            Some(CoreErrorKind::ShuttingDown),
            Some(CoreErrorKind::RevisionConflict),
            Some(CoreErrorKind::OperationConflict),
            Some(CoreErrorKind::QueueFull),
            Some(CoreErrorKind::BackendUnavailable),
        ] {
            for retryable in [false, true] {
                let outcome = super::not_submitted_outcome(CoreError {
                    kind,
                    message: "refusal".into(),
                    retryable,
                    operation_id: None,
                });
                let waiting = matches!(
                    kind,
                    Some(
                        CoreErrorKind::RevisionConflict
                            | CoreErrorKind::OperationConflict
                            | CoreErrorKind::QueueFull
                            | CoreErrorKind::BackendUnavailable
                    )
                );
                match outcome {
                    super::ApplyOutcome::Waiting(cause) => {
                        assert!(waiting, "{kind:?}");
                        assert_eq!(cause.core_kind(), kind);
                    }
                    super::ApplyOutcome::Refused { cause } => {
                        assert!(!waiting, "{kind:?}");
                        assert_eq!(cause.core_kind(), kind);
                    }
                    outcome => panic!("unexpected classification: {outcome:?}"),
                }
            }
        }
    }

    #[test]
    fn runtime_core_failure_conversion_preserves_kind_retryability_and_operation_id() {
        for kind in [
            None,
            Some(CoreErrorKind::ApplyFailed),
            Some(CoreErrorKind::BackendUnavailable),
        ] {
            for retryable in [false, true] {
                for operation_id in [None, Some(OperationId::generate())] {
                    let error = CoreError {
                        kind,
                        message: "original failure".into(),
                        retryable,
                        operation_id,
                    };
                    let expected = CoreFailure {
                        kind,
                        message: error.message.clone(),
                        retryable,
                        operation_id: operation_id.map(|id| id.to_string()),
                    };
                    let runtime = RuntimeError::ApplyRuntime {
                        failure: runtime_error::core_failure(error.clone()),
                        candidate_snapshot_id: None,
                    };
                    assert_eq!(
                        runtime.source().unwrap().downcast_ref::<CoreFailure>(),
                        Some(&expected)
                    );
                    assert_eq!(
                        runtime.to_string(),
                        format!("could not apply the runtime configuration: {}", error)
                    );
                }
            }
        }
    }
}
