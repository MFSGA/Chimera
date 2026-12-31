#![cfg(test)]
use crate::client::core_lifecycle::CoreLifecycleWorkflow;
use chimera_core::client::core_lifecycle::CoreLifecycleWorkflow as SharedWorkflow;
impl AsRef<SharedWorkflow> for CoreLifecycleWorkflow {
    fn as_ref(&self) -> &SharedWorkflow {
        self.shared_state()
    }
}
