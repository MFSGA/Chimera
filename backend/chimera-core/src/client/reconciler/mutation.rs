//! Application outcomes and recent reconcile rounds.
use std::sync::Arc;

use chimera_contracts::runtime_error::RuntimeError;

use crate::client::runtime::RuntimeSnapshot;

/// A candidate the core confirmed.
///
/// Its product is published after the core confirms the application.
#[derive(Debug, Clone)]
pub struct AppliedCandidate {
    pub replaced: bool,
    pub product: Arc<RuntimeSnapshot>,
    /// What the core answered, for an explicit start that reports it.
    pub report: Box<crate::actor_v2::facade::ReconcileReport>,
}

/// The result of submitting a prepared committed target.
#[derive(Debug, Clone)]
pub enum ApplyOutcome {
    Applied(AppliedCandidate),
    Refused { cause: Arc<RuntimeError> },
    Waiting(Arc<RuntimeError>),
    Unknown(Arc<RuntimeError>),
}

/// A completed round, independent of source commit identities.
#[derive(Debug, Clone)]
pub struct RoundRecord {
    pub operation_id: chimera_core_manager::OperationId,
    pub trigger: String,
    pub conclusion: String,
    pub cause: Option<Arc<RuntimeError>>,
}

impl RoundRecord {
    pub fn new(
        operation_id: chimera_core_manager::OperationId,
        trigger: &str,
        conclusion: &super::plan::Conclusion,
    ) -> Self {
        let (label, cause) = match conclusion {
            super::plan::Conclusion::Converged => ("Converged", None),
            super::plan::Conclusion::Inactive => ("Inactive", None),
            super::plan::Conclusion::NotInEffect { cause } => ("NotInEffect", Some(cause.clone())),
            super::plan::Conclusion::Waiting { cause } => ("Waiting", Some(cause.clone())),
            super::plan::Conclusion::Unknown { cause } => ("Unknown", Some(cause.clone())),
            super::plan::Conclusion::Closed => {
                ("Closed", Some(Arc::new(RuntimeError::ShuttingDown)))
            }
        };
        Self {
            operation_id,
            trigger: trigger.to_owned(),
            conclusion: label.to_owned(),
            cause,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ref_round_history_records_closed_as_a_real_shutdown_cause() {
        let record = RoundRecord::new(
            super::super::mailbox::test_operation_id(1),
            "Shutdown",
            &super::super::plan::Conclusion::Closed,
        );
        assert_eq!(record.conclusion, "Closed");
        assert!(matches!(
            record.cause.as_deref(),
            Some(RuntimeError::ShuttingDown)
        ));
        assert_eq!(record.trigger, "Shutdown");
    }

    #[test]
    fn blocked_and_waiting_rounds_retain_the_exact_typed_cause() {
        let cause = Arc::new(RuntimeError::CoreRejectedConfig {
            candidate_snapshot_id: None,
            core_kind: None,
            message: "invalid candidate".into(),
        });
        let record = RoundRecord::new(
            super::super::mailbox::test_operation_id(1),
            "SourceCommitted",
            &super::super::plan::Conclusion::NotInEffect {
                cause: cause.clone(),
            },
        );
        assert!(Arc::ptr_eq(record.cause.as_ref().unwrap(), &cause));
        assert_eq!(record.conclusion, "NotInEffect");
    }
}
