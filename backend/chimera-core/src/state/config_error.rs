//! Typed failures of a checked source commit. The source keeps its real cause.
use chimera_runtime_values::{
    candidate::CandidateSnapshotId,
    mutation::{CommitAborted, ConfigDomain},
};
use chimera_state_engine::{ReplaceIfVersionError, error::StateChangedError};
use serde::Serialize;
use snafu::Snafu;

#[derive(Debug, Snafu, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConfigError {
    #[snafu(display("{domain:?} config version conflict: expected {expected}, actual {actual}"))]
    VersionConflict {
        domain: ConfigDomain,
        expected: u64,
        actual: u64,
        /// The checked candidate the change failed to commit, kept for
        /// inspection in this session.
        #[serde(skip_serializing_if = "Option::is_none")]
        candidate_snapshot_id: Option<CandidateSnapshotId>,
    },
    #[snafu(display("the {domain:?} config change was not committed"))]
    Commit {
        domain: ConfigDomain,
        source: CommitAborted,
    },
}

impl ConfigError {
    pub(crate) fn conflict(domain: ConfigDomain, expected: u64, actual: u64) -> Self {
        Self::VersionConflict {
            domain,
            expected,
            actual,
            candidate_snapshot_id: None,
        }
    }

    fn candidate_slot(&mut self) -> Option<&mut Option<CandidateSnapshotId>> {
        match self {
            Self::VersionConflict {
                candidate_snapshot_id,
                ..
            } => Some(candidate_snapshot_id),
            Self::Commit { source, .. } => source.candidate_slot(),
        }
    }

    /// The candidate this failure names: the checked one a commit failed
    /// with, or the one a runtime check refused.
    pub fn candidate_snapshot_id(&self) -> Option<&CandidateSnapshotId> {
        match self {
            Self::VersionConflict {
                candidate_snapshot_id: Some(id),
                ..
            } => Some(id),
            Self::Commit { source, .. } => source.candidate_snapshot_id(),
            _ => None,
        }
    }

    /// Names the checked candidate the change failed to commit; other
    /// failures stay as they are.
    #[must_use]
    pub fn with_candidate_snapshot_id(mut self, id: CandidateSnapshotId) -> Self {
        if let Some(slot) = self.candidate_slot() {
            *slot = Some(id);
        }
        self
    }

    /// Whether this failure to commit can name the checked candidate.
    pub fn carries_candidate_snapshot_id(&self) -> bool {
        matches!(
            self,
            Self::VersionConflict { .. }
                | Self::Commit {
                    source: CommitAborted::WriteConfig { .. }
                        | CommitAborted::RecoverAfterWriteFailure { .. },
                    ..
                }
        )
    }

    /// The one place a persistence error of a config source becomes a config
    /// error. A CAS mismatch from the persistent manager's publication check
    /// is the same conflict as its pre-write `Conflict` result.
    pub(crate) fn commit_failure(domain: ConfigDomain, error: ReplaceIfVersionError) -> Self {
        let source = match error {
            ReplaceIfVersionError::State(StateChangedError::StateCasMismatch {
                expected,
                actual,
            }) => {
                return Self::VersionConflict {
                    domain,
                    expected: *expected.as_ref(),
                    actual: *actual.as_ref(),
                    candidate_snapshot_id: None,
                };
            }
            error @ (ReplaceIfVersionError::WriteConfig(_)
            | ReplaceIfVersionError::LocalWrite(_)) => CommitAborted::write_failed(Box::new(error)),
            error @ ReplaceIfVersionError::ResourceRecovery { .. } => {
                CommitAborted::recovery_failed(Box::new(error))
            }
        };
        Self::Commit { domain, source }
    }
}
