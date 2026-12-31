//! Shared shortcut validation and dispatch through application transactions.
pub mod ports;
#[cfg(test)]
mod tests;

use self::ports::{HotkeyAction, WindowError};
use super::ChimeraClient;
use chimera_config::{
    application::ChimeraAppConfigPatch,
    clash::config::{
        ClashConfig, ClashConfigPatch, TransparentProxyConfigPatch, TransparentProxyMode,
        clash_strategy::port::{PortStrategy, PortStrategyKind},
        overrides::Mode,
    },
};
use chimera_contracts::runtime::MutationOutcome;

use super::configuration::BackgroundChangeOrigin;
use crate::state::mutation::ports::{ATTRIBUTION, Attribution};
fn action_origin(action: HotkeyAction) -> Option<BackgroundChangeOrigin> {
    Some(match action {
        HotkeyAction::OpenOrCloseDashboard => return None,
        HotkeyAction::ClashModeRule
        | HotkeyAction::ClashModeGlobal
        | HotkeyAction::ClashModeScript
        | HotkeyAction::ClashModeDirect => BackgroundChangeOrigin::ActionClashMode,
        HotkeyAction::ToggleSystemProxy
        | HotkeyAction::EnableSystemProxy
        | HotkeyAction::DisableSystemProxy => BackgroundChangeOrigin::ActionSystemProxy,
        HotkeyAction::ToggleTunMode
        | HotkeyAction::EnableTunMode
        | HotkeyAction::DisableTunMode => BackgroundChangeOrigin::ActionTunMode,
        HotkeyAction::ToggleTransparentProxy
        | HotkeyAction::EnableTransparentProxy
        | HotkeyAction::DisableTransparentProxy => BackgroundChangeOrigin::ActionTransparentProxy,
    })
}

impl ChimeraClient {
    /// Runs a shortcut or tray action through the same committed configuration
    /// transactions as settings edits. The shell supplies only its native ports.
    pub async fn dispatch_hotkey_action(&self, action: HotkeyAction) -> anyhow::Result<()> {
        anyhow::ensure!(!self.shutdown().is_cancelled(), "client is shutting down");
        let by = Attribution {
            refused: action_origin(action),
            concludes: None,
        };
        match action {
            HotkeyAction::OpenOrCloseDashboard => {
                self.window_control()
                    .ok_or(WindowError::ToggleDashboardUnsupported)?
                    .toggle_dashboard()
                    .await?;
                Ok(())
            }
            HotkeyAction::ClashModeRule => self.set_clash_mode(Mode::Rule, by).await,
            HotkeyAction::ClashModeGlobal => self.set_clash_mode(Mode::Global, by).await,
            HotkeyAction::ClashModeDirect => self.set_clash_mode(Mode::Direct, by).await,
            HotkeyAction::ClashModeScript => self.set_clash_mode(Mode::Script, by).await,
            HotkeyAction::ToggleSystemProxy => {
                let enabled = self.get_app_config().await?.enable_system_proxy;
                self.set_system_proxy(!enabled, by).await
            }
            HotkeyAction::EnableSystemProxy => self.set_system_proxy(true, by).await,
            HotkeyAction::DisableSystemProxy => self.set_system_proxy(false, by).await,
            HotkeyAction::ToggleTunMode => {
                let enabled = self.get_clash_config().await?.enable_tun_mode;
                self.set_tun_mode(!enabled, by).await
            }
            HotkeyAction::EnableTunMode => self.set_tun_mode(true, by).await,
            HotkeyAction::DisableTunMode => self.set_tun_mode(false, by).await,
            HotkeyAction::ToggleTransparentProxy => {
                let enabled = self.get_clash_config().await?.transparent_proxy.mode
                    != TransparentProxyMode::Disabled;
                self.set_transparent_proxy(!enabled, by).await
            }
            HotkeyAction::EnableTransparentProxy => self.set_transparent_proxy(true, by).await,
            HotkeyAction::DisableTransparentProxy => self.set_transparent_proxy(false, by).await,
        }
    }

    async fn set_clash_mode(&self, mode: Mode, by: Attribution) -> anyhow::Result<()> {
        let outcome = ATTRIBUTION.scope(by, self.set_proxy_mode(mode)).await?;
        log_degradations(&outcome);
        Ok(())
    }

    async fn set_system_proxy(&self, enabled: bool, by: Attribution) -> anyhow::Result<()> {
        let outcome = ATTRIBUTION
            .scope(
                by,
                self.patch_app_config(ChimeraAppConfigPatch {
                    enable_system_proxy: Some(enabled),
                    ..Default::default()
                }),
            )
            .await?;
        log_degradations(&outcome);
        Ok(())
    }

    async fn set_transparent_proxy(&self, enabled: bool, by: Attribution) -> anyhow::Result<()> {
        anyhow::ensure!(
            cfg!(target_os = "linux"),
            "transparent capture is supported only on Linux"
        );
        let config = self.get_clash_config().await?;
        let patch = switch_patch(&config, enabled);
        // Check the candidate before querying the privileged execution host.
        self.validate_clash_candidate(&patch)?;
        if enabled && config.transparent_proxy.mode == TransparentProxyMode::Disabled {
            let status = self.get_transparent_proxy_status().await?;
            anyhow::ensure!(
                status.supported,
                "the service does not support transparent capture"
            );
            anyhow::ensure!(
                status.error.is_none(),
                "transparent capture status is unhealthy"
            );
        }
        let outcome = ATTRIBUTION
            .scope(by, self.patch_clash_config(patch))
            .await?;
        log_degradations(&outcome);
        Ok(())
    }

    async fn set_tun_mode(&self, enabled: bool, by: Attribution) -> anyhow::Result<()> {
        let outcome = ATTRIBUTION
            .scope(
                by,
                self.patch_clash_config(ClashConfigPatch {
                    enable_tun_mode: Some(enabled),
                    ..Default::default()
                }),
            )
            .await?;
        log_degradations(&outcome);
        Ok(())
    }
}

/// The patch that switches transparent capture on, keeping a mode the user
/// already chose, or off.
fn switch_patch(config: &ClashConfig, enabled: bool) -> ClashConfigPatch {
    let mode = if enabled {
        match config.transparent_proxy.mode {
            TransparentProxyMode::Disabled => TransparentProxyMode::Tproxy,
            mode => mode,
        }
    } else {
        TransparentProxyMode::Disabled
    };
    ClashConfigPatch {
        transparent_proxy: TransparentProxyConfigPatch {
            mode: Some(mode),
            ..Default::default()
        },
        tproxy_port: (mode == TransparentProxyMode::Tproxy && config.tproxy_port.is_none())
            .then_some(Some(PortStrategy {
                kind: PortStrategyKind::Fixed,
                start_port: 7894,
            })),
        ..Default::default()
    }
}

/// A committed mutation with a degraded follow-up is not a rejected action.
fn log_degradations(outcome: &MutationOutcome<()>) {
    for degradation in outcome.degradations() {
        tracing::warn!(reason = ?degradation.reason, message = %degradation.message, "a hotkey action committed with a degraded side effect");
    }
}
