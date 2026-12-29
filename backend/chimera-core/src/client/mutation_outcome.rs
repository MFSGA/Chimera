//! Legacy flat degradation used by compatibility transaction ports.
//! New shared outcomes belong to Runtime Values.
pub use chimera_contracts::runtime::{CommitReceipt, DegradationPhase, RuntimeCommitStatus};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Degradation {
    pub phase: DegradationPhase,
    pub code: String,
    pub message: String,
    pub retryable: bool,
    // This DTO is nested in a generic desktop MutationOutcome. A single
    // nullable field keeps Specta's command type parameter concrete.
    #[specta(optional)]
    pub candidate_snapshot_id: Option<chimera_runtime_values::candidate::CandidateSnapshotId>,
}

impl Degradation {
    /// The application retains the existing flat desktop IPC DTO while the
    /// independent Core, Profiles, and Runtime owners use REF's typed reason.
    /// Keep this the only place that discards a structured `reason.cause`.
    pub fn from_shared(degradation: chimera_contracts::runtime::Degradation) -> Self {
        Self {
            phase: degradation.phase,
            candidate_snapshot_id: degradation.reason.candidate_snapshot_id().cloned(),
            code: match &degradation.reason {
                chimera_contracts::runtime::DegradationReason::LegacyConfigurationFailure {
                    legacy_code,
                    ..
                } => legacy_code.clone(),
                reason => reason.code().into(),
            },
            message: degradation.message,
            retryable: degradation.retryable,
        }
    }
}
