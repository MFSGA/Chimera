//! Read-only configuration status. No repair or retry occurs on inspection.
use super::{
    configuration::*,
    convergence::ConvergenceHealth,
    effects::{actor::EffectsSnapshot, status::EffectHealth},
    reconciler::status::ReconcilerStatus,
};
use crate::state::profiles::sources::SourcesSnapshot;

use super::candidate_inspection::CandidateStore;
use chimera_runtime_values::candidate::CandidateSnapshotId;
/// The runtime row of the status. A converged runtime whose product is still
/// being published names that product's candidate. A round in progress
/// reports neither the cause nor the candidate of the previous conclusion,
/// which belong to an earlier operation.
pub(in crate::client) fn runtime_convergence(
    status: &super::reconciler::ReconcilerStatus,
) -> RuntimeConvergence {
    let (health, message, candidate_snapshot_id) = match &status.conclusion {
        super::reconciler::Conclusion::Converged | super::reconciler::Conclusion::Inactive => (
            ConvergenceHealth::Healthy,
            None,
            status.maintenance_candidate.clone(),
        ),
        super::reconciler::Conclusion::Waiting { cause } => (
            ConvergenceHealth::WaitingDependency,
            Some(cause.to_string()),
            cause.candidate_snapshot_id().cloned(),
        ),
        super::reconciler::Conclusion::NotInEffect { cause } => (
            ConvergenceHealth::Blocked,
            Some(cause.to_string()),
            cause.candidate_snapshot_id().cloned(),
        ),
        super::reconciler::Conclusion::Unknown { cause } => (
            ConvergenceHealth::WaitingDependency,
            Some(cause.to_string()),
            cause.candidate_snapshot_id().cloned(),
        ),
        super::reconciler::Conclusion::Closed => (
            ConvergenceHealth::WaitingDependency,
            Some(chimera_runtime_values::runtime_error::RuntimeError::ShuttingDown.to_string()),
            None,
        ),
    };
    RuntimeConvergence {
        health: if status.active.is_some() {
            ConvergenceHealth::Pending
        } else {
            health
        },
        operation_id: status
            .active
            .or_else(|| status.recent.back().map(|round| round.operation_id))
            .map(|id| id.to_string()),
        message: message.filter(|_| status.active.is_none()),
        candidate_snapshot_id: candidate_snapshot_id.filter(|_| status.active.is_none()),
    }
}

/// Drops `id` once the store no longer holds it: a row keeps its message
/// but stops offering a candidate that can no longer be opened.
fn held(
    candidates: &CandidateStore,
    id: Option<CandidateSnapshotId>,
) -> Option<CandidateSnapshotId> {
    id.filter(|id| candidates.holds(id))
}

pub(super) fn filter_candidates(status: &mut ConfigurationStatus, candidates: &CandidateStore) {
    status.runtime.candidate_snapshot_id =
        held(candidates, status.runtime.candidate_snapshot_id.take());
    for entry in &mut status.sources {
        match &mut entry.outcome {
            SourceOutcome::Failed {
                candidate_snapshot_id,
                ..
            }
            | SourceOutcome::Rejected {
                candidate_snapshot_id,
                ..
            } => *candidate_snapshot_id = held(candidates, candidate_snapshot_id.take()),
            SourceOutcome::Committed {
                deferred: Some(deferred),
                ..
            } => {
                deferred.candidate_snapshot_id =
                    held(candidates, deferred.candidate_snapshot_id.take());
            }
            SourceOutcome::Committed { deferred: None, .. } | SourceOutcome::Superseded { .. } => {}
        }
    }
    for change in &mut status.refused_changes {
        change.candidate_snapshot_id = held(candidates, change.candidate_snapshot_id.take());
    }
    for row in &mut status.recent_operations {
        row.candidate_snapshot_id = held(candidates, row.candidate_snapshot_id.take());
    }
}
pub fn configuration_status(
    status: &ReconcilerStatus,
    effects: &EffectsSnapshot,
    sources: SourcesSnapshot,
    source_versions: SourceVersions,
) -> ConfigurationStatus {
    let runtime = runtime_convergence(status);
    ConfigurationStatus {
        refused_changes: vec![],
        maintenance: status.maintenance.clone(),
        event_seq: status.seq
            + effects.event_seq
            + sources.event_seq
            + source_versions.application
            + source_versions.clash
            + source_versions.session
            + source_versions.profiles,
        source_versions,
        runtime,
        active: status.active.map(|id| id.to_string()),
        effects: effects
            .effects
            .iter()
            .map(|progress| EffectConvergence {
                kind: progress.status.kind,
                health: progress.health,
                desired_revision: progress.status.desired_revision.get(),
                applied_revision: progress.status.applied_revision.get(),
                attempts: progress.attempts,
                automatic_remaining: progress.automatic_remaining,
                code: match &progress.status.health {
                    EffectHealth::Degraded { code, .. } | EffectHealth::Unsupported { code } => {
                        Some(EffectFailureCode::from_owner_code(code))
                    }
                    _ => None,
                },
                message: match &progress.status.health {
                    EffectHealth::Degraded { message, .. } => Some(message.clone()),
                    _ => None,
                },
            })
            .collect(),
        sources: sources.entries,
        recent_operations: status
            .recent
            .iter()
            .rev()
            .map(|round| OperationStatus {
                operation_id: round.operation_id.to_string(),
                candidate_snapshot_id: round
                    .cause
                    .as_ref()
                    .and_then(|cause| cause.candidate_snapshot_id().cloned()),
                domain: round.trigger.clone(),
                outcome: round.conclusion.clone(),
                message: round.cause.as_ref().map(ToString::to_string),
            })
            .collect(),
    }
}

/// Read owner snapshots after watch changes, and publish only the closed summary.
pub async fn observe_configuration_status(
    mut reconciler: tokio::sync::watch::Receiver<ReconcilerStatus>,
    mut sources: tokio::sync::watch::Receiver<SourcesSnapshot>,
    mut effects: Option<tokio::sync::watch::Receiver<EffectsSnapshot>>,
    mut refused: tokio::sync::watch::Receiver<super::refused_changes::RefusedChangesSnapshot>,
    mut evictions: Option<tokio::sync::watch::Receiver<u64>>,
    shutdown: tokio_util::sync::CancellationToken,
    mut snapshot: impl FnMut() -> ConfigurationStatus,
    mut publish: impl FnMut(super::configuration_observation::ConfigurationStatusSummary),
) {
    use super::configuration_observation::ConfigurationStatusSummary;
    // Consume initial values before listening; the first emitted
    // frame is a complete snapshot, not a partially populated delta.
    reconciler.borrow_and_update();
    sources.borrow_and_update();
    refused.borrow_and_update();
    if let Some(effects) = effects.as_mut() {
        effects.borrow_and_update();
    }
    if let Some(rx) = evictions.as_mut() {
        rx.borrow_and_update();
    }
    publish(ConfigurationStatusSummary::from(&snapshot()));
    loop {
        let changed = tokio::select! {
                   biased;
                   () = shutdown.cancelled() => break,
                   result = reconciler.changed() => result,
                   result = sources.changed() => result,
        result=refused.changed()=>result,
                   result = async {
                       match evictions.as_mut() {
                           Some(rx) => rx.changed().await,
                           None => std::future::pending().await,
                       }
                   } => result,
                   result = async {
                       match effects.as_mut() {
                           Some(effects) => effects.changed().await,
                           None => std::future::pending().await,
                       }
                   } => result,
               };
        if changed.is_err() || shutdown.is_cancelled() {
            break;
        }
        let status = snapshot();
        // Ordinary windows get only the closed, diagnostic-free summary.
        publish(ConfigurationStatusSummary::from(&status));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::reconciler::Conclusion;
    use crate::client::{
        configuration_observation::ConfigurationStatusSummary,
        effects::{
            actor::EffectProgress,
            status::{EffectRevision, EffectStatus},
        },
        reconciler::mutation::RoundRecord,
    };
    use chimera_config::profile::ProfileId;
    use std::sync::Arc;

    #[test]
    fn aggregates_the_actual_owner_versions_and_recent_operations() {
        let mut status = ReconcilerStatus::default();
        status.seq = 3;
        status.conclusion = Conclusion::Converged;
        status.recent.push_back(RoundRecord::new(
            crate::client::reconciler::mailbox::test_operation_id(1),
            "Retry",
            &Conclusion::Converged,
        ));
        status.recent.push_back(RoundRecord::new(
            crate::client::reconciler::mailbox::test_operation_id(2),
            "SourceCommitted",
            &Conclusion::Inactive,
        ));
        status.begin(crate::client::reconciler::mailbox::test_operation_id(3));
        status.set_maintenance(Some("private diagnostic".into()));
        let effects = EffectsSnapshot {
            event_seq: 5,
            effects: vec![EffectProgress {
                status: EffectStatus {
                    kind: EffectKind::SystemProxy,
                    desired_revision: EffectRevision::new(7),
                    applied_revision: EffectRevision::new(6),
                    health: EffectHealth::Degraded {
                        code: "system_proxy_apply_failed",
                        message: "private proxy value".into(),
                        retryable: true,
                    },
                },
                health: ConvergenceHealth::RetryScheduled,
                attempts: 1,
                automatic_remaining: 2,
            }],
            ..Default::default()
        };
        let sources = SourcesSnapshot {
            event_seq: 8,
            entries: vec![SourceStatus {
                profile: ProfileId("p1".into()),
                name: "private label".into(),
                origin: SourceOrigin::ScheduledRefresh,
                outcome: SourceOutcome::Failed {
                    candidate_snapshot_id: None,
                    message: "private URL".into(),
                },
                health: ConvergenceHealth::Blocked,
                at: 1,
            }],
        };
        let result = configuration_status(
            &status,
            &effects,
            sources,
            SourceVersions {
                application: 1,
                clash: 2,
                session: 3,
                profiles: 4,
            },
        );
        assert_eq!(result.event_seq, status.seq + 5 + 8 + 10);
        assert_eq!(result.runtime.health, ConvergenceHealth::Pending);
        assert_eq!(
            result.runtime.operation_id.as_deref(),
            Some(
                crate::client::reconciler::mailbox::test_operation_id(3)
                    .to_string()
                    .as_str()
            )
        );
        assert_eq!(
            result
                .recent_operations
                .iter()
                .map(|r| r.operation_id.as_str())
                .collect::<Vec<_>>(),
            [2, 1].map(|n| crate::client::reconciler::mailbox::test_operation_id(n).to_string())
        );
        assert_eq!(
            result.effects[0].code,
            Some(EffectFailureCode::SystemProxyApplyFailed)
        );
        assert_eq!(result.effects[0].automatic_remaining, 2);
        let summary = ConfigurationStatusSummary::from(&result);
        assert!(!serde_json::to_string(&summary).unwrap().contains("private"));
        assert!(summary.maintenance_active);
        assert!(summary.effects[0].has_diagnostic);
        assert_eq!(summary.sources[0].health, ConvergenceHealth::Blocked);
    }

    #[test]
    fn waiting_refusal_inactivity_and_shutdown_are_not_confused() {
        let cause = Arc::new(chimera_contracts::runtime_error::RuntimeError::ShuttingDown);
        for (conclusion, expected) in [
            (Conclusion::Converged, ConvergenceHealth::Healthy),
            (Conclusion::Inactive, ConvergenceHealth::Healthy),
            (
                Conclusion::Waiting {
                    cause: cause.clone(),
                },
                ConvergenceHealth::WaitingDependency,
            ),
            (
                Conclusion::Unknown {
                    cause: cause.clone(),
                },
                ConvergenceHealth::WaitingDependency,
            ),
            (
                Conclusion::NotInEffect { cause },
                ConvergenceHealth::Blocked,
            ),
            (Conclusion::Closed, ConvergenceHealth::WaitingDependency),
        ] {
            let mut status = ReconcilerStatus::default();
            status.conclusion = conclusion;
            let result = configuration_status(
                &status,
                &EffectsSnapshot::default(),
                SourcesSnapshot::default(),
                SourceVersions {
                    application: 0,
                    clash: 0,
                    session: 0,
                    profiles: 0,
                },
            );
            assert_eq!(result.runtime.health, expected);
            assert_eq!(
                result.runtime.message.is_some(),
                expected != ConvergenceHealth::Healthy
            );
        }
        assert_eq!(
            EffectFailureCode::from_owner_code("credential@example.invalid"),
            EffectFailureCode::Other
        );
    }
}

impl super::ChimeraClient {
    #[allow(clippy::type_complexity)]
    pub fn subscribe_configuration_changes(
        &self,
    ) -> Option<(
        tokio::sync::watch::Receiver<ReconcilerStatus>,
        Option<tokio::sync::watch::Receiver<EffectsSnapshot>>,
        tokio::sync::watch::Receiver<SourcesSnapshot>,
        tokio::sync::watch::Receiver<super::refused_changes::RefusedChangesSnapshot>,
        Option<tokio::sync::watch::Receiver<u64>>,
    )> {
        Some((
            self.reconciler()?.subscribe_reconciler()?,
            self.inner
                .effects
                .as_ref()
                .map(|effects| effects.subscribe()),
            self.typed_profiles().as_ref()?.subscribe_sources(),
            self.subscribe_refused_changes(),
            self.subscribe_candidate_evictions(),
        ))
    }
}
