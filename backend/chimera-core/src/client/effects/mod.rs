//! Peripheral effects are queued after commit and never vote on source state.
use self::plan::{ApplicationEffectInputs, TrayView};
use super::ChimeraClient;

pub mod actor;
pub mod executor;
pub mod plan;
pub mod ports;
pub mod status;

impl ChimeraClient {
    /// What the tray renders from the committed configuration, for the tray
    /// to start from before the first tray effect reaches it.
    pub fn tray_view(&self) -> TrayView {
        ApplicationEffectInputs::project(
            &self.application().snapshot().state,
            &self.clash_config_owner().snapshot().state,
            None,
        )
        .tray_view()
    }
}

#[cfg(test)]
mod tests;
