#[cfg(test)]
use crate::client::core_lifecycle::CoreLifecycleWorkflow;
pub use chimera_core::client::reconciler::apply::*;
#[cfg(test)]
use chimera_core::client::reconciler::mutation::ApplyOutcome;
#[cfg(test)]
impl chimera_core::client::reconciler::apply_executor::ApplyHost for CoreLifecycleWorkflow {
    fn convergence_authority(
        &self,
    ) -> Option<&dyn crate::client::reconciler::authority::RuntimeSourceAuthority> {
        chimera_core::client::core_lifecycle::state::CoreLifecycleState::convergence_authority(
            self.shared_state(),
        )
    }
    fn convergence_candidate_check(
        &self,
    ) -> Option<&crate::client::reconciler::check::CandidateCheck> {
        chimera_core::client::core_lifecycle::state::CoreLifecycleState::convergence_candidate_check(
            self.shared_state(),
        )
    }
    fn stage_prepared_outcome(&self, outcome: Option<ApplyOutcome>) {
        chimera_core::client::core_lifecycle::state::CoreLifecycleState::stage_prepared_outcome(
            self.shared_state(),
            outcome,
        );
    }
    fn stage_connection_effect(&self, effect: CheckedConnectionEffect) {
        chimera_core::client::core_lifecycle::state::CoreLifecycleState::stage_connection_effect(
            self.shared_state(),
            effect,
        );
    }
}
