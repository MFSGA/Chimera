//! Shared owner of the actual OS shortcut registration lifecycle.
mod actor;
pub mod ports;
#[cfg(test)]
mod tests;
pub use self::actor::Args as HotkeyArgs;
use self::{
    actor::{HotkeyActor, Message},
    ports::{HotkeyAction, HotkeyBindings},
};
use super::{
    ChimeraClient,
    effects::{
        plan::EffectKind,
        status::{EffectHealth, EffectRevision, EffectStatus},
    },
};
use crate::state::mutation::ports::{OutcomeRecord, TraySetting};
use chimera_config::{
    application::ChimeraAppConfigPatch,
    clash::config::{
        ClashConfig, ClashConfigPatch, TransparentProxyConfigPatch, TransparentProxyMode,
        clash_strategy::port::{PortStrategy, PortStrategyKind},
        overrides::Mode,
    },
};
use chimera_contracts::runtime::MutationOutcome;
use chimera_runtime_values::configuration::BackgroundChangeOrigin;
use ractor::{Actor, ActorRef, rpc::CallResult};
use std::{collections::BTreeMap, time::Duration};

const HOTKEY_RPC_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct HotkeyStatus {
    pub applied_revision: EffectRevision,
    pub health: EffectHealth,
    pub registered: BTreeMap<String, HotkeyAction>,
}

#[derive(Clone)]
pub struct HotkeyClient {
    actor: ActorRef<Message>,
}

impl HotkeyClient {
    pub async fn spawn(args: HotkeyArgs) -> anyhow::Result<Self> {
        let (actor, _handle) = Actor::spawn(None, HotkeyActor, args).await?;
        Ok(Self { actor })
    }

    pub async fn reconcile(
        &self,
        revision: EffectRevision,
        desired: HotkeyBindings,
    ) -> EffectStatus {
        match self
            .actor
            .call(
                |reply| Message::Reconcile {
                    revision,
                    desired,
                    reply,
                },
                Some(HOTKEY_RPC_TIMEOUT),
            )
            .await
        {
            Ok(CallResult::Success(status)) => status,
            other => {
                tracing::warn!(
                    revision = revision.get(),
                    "the hotkey actor did not answer within its bound: {other:?}"
                );
                timed_out(revision)
            }
        }
    }

    pub async fn status(&self) -> HotkeyStatus {
        match self
            .actor
            .call(Message::Status, Some(HOTKEY_RPC_TIMEOUT))
            .await
        {
            Ok(CallResult::Success(status)) => status,
            other => {
                tracing::warn!("the hotkey actor did not report its status: {other:?}");
                HotkeyStatus {
                    applied_revision: EffectRevision::default(),
                    health: timeout_health(),
                    registered: BTreeMap::new(),
                }
            }
        }
    }

    pub async fn unregister_all(&self) -> EffectStatus {
        match self
            .actor
            .call(Message::UnregisterAll, Some(HOTKEY_RPC_TIMEOUT))
            .await
        {
            Ok(CallResult::Success(status)) => status,
            other => {
                tracing::warn!("the hotkey actor did not release its shortcuts in time: {other:?}");
                timed_out(EffectRevision::default())
            }
        }
    }
}

fn timed_out(revision: EffectRevision) -> EffectStatus {
    EffectStatus {
        kind: EffectKind::Hotkeys,
        desired_revision: revision,
        applied_revision: EffectRevision::default(),
        health: timeout_health(),
    }
}

fn timeout_health() -> EffectHealth {
    EffectHealth::Degraded {
        code: "hotkey_timeout",
        message: "the hotkey actor did not answer within its bound".to_owned(),
        retryable: true,
    }
}

impl ChimeraClient {
    /// Runs a shortcut or tray action through the same committed configuration
    /// transactions as settings edits. The shell supplies only its native ports.
    pub async fn dispatch_hotkey_action(&self, action: HotkeyAction) -> anyhow::Result<()> {
        anyhow::ensure!(!self.shutdown().is_cancelled(), "client is shutting down");
        let request = action_origin(action).and_then(|origin| {
            let version = match TraySetting::of(origin)? {
                TraySetting::Application(_) => self.application().snapshot().version,
                TraySetting::Clash(_) => self.clash_config_owner().snapshot().version,
            };
            Some((origin, version, self.refused_changes().next_refusal()))
        });
        let result = self.run_hotkey_action(action).await;
        if let (Some((origin, version, refusal)), Err(error)) = (request, &result)
            && let Some(id) = super::candidate_snapshot_id(error)
        {
            self.refused_changes().refused(
                origin,
                version,
                refusal,
                "configuration change refused".into(),
                id.clone(),
            );
        }
        result
    }

    async fn run_hotkey_action(&self, action: HotkeyAction) -> anyhow::Result<()> {
        match action {
            HotkeyAction::OpenOrCloseDashboard => {
                self.window_control()
                    .ok_or_else(|| anyhow::anyhow!("dashboard toggle is unavailable"))?
                    .toggle_dashboard()
                    .await?;
                Ok(())
            }
            HotkeyAction::ClashModeRule => self.set_clash_mode(Mode::Rule).await,
            HotkeyAction::ClashModeGlobal => self.set_clash_mode(Mode::Global).await,
            HotkeyAction::ClashModeDirect => self.set_clash_mode(Mode::Direct).await,
            HotkeyAction::ClashModeScript => self.set_clash_mode(Mode::Script).await,
            HotkeyAction::ToggleSystemProxy => {
                let enabled = self.get_app_config()?.enable_system_proxy;
                self.set_system_proxy(!enabled).await
            }
            HotkeyAction::EnableSystemProxy => self.set_system_proxy(true).await,
            HotkeyAction::DisableSystemProxy => self.set_system_proxy(false).await,
            HotkeyAction::ToggleTunMode => {
                let enabled = self.get_clash_config()?.enable_tun_mode;
                self.set_tun_mode(!enabled).await
            }
            HotkeyAction::EnableTunMode => self.set_tun_mode(true).await,
            HotkeyAction::DisableTunMode => self.set_tun_mode(false).await,
            HotkeyAction::ToggleTransparentProxy => {
                let enabled = self.get_clash_config()?.transparent_proxy.mode
                    != TransparentProxyMode::Disabled;
                self.set_transparent_proxy(!enabled).await
            }
            HotkeyAction::EnableTransparentProxy => self.set_transparent_proxy(true).await,
            HotkeyAction::DisableTransparentProxy => self.set_transparent_proxy(false).await,
        }
    }

    async fn set_clash_mode(&self, mode: Mode) -> anyhow::Result<()> {
        let outcome = self.set_proxy_mode(mode).await?;
        log_degradations(&outcome);
        Ok(())
    }

    async fn set_system_proxy(&self, enabled: bool) -> anyhow::Result<()> {
        let outcome = self
            .patch_app_config(ChimeraAppConfigPatch {
                enable_system_proxy: Some(enabled),
                ..Default::default()
            })
            .await?;
        log_degradations(&outcome);
        Ok(())
    }

    async fn set_transparent_proxy(&self, enabled: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            cfg!(target_os = "linux"),
            "transparent capture is supported only on Linux"
        );
        let config = self.get_clash_config()?;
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
        let outcome = self.patch_clash_config(patch).await?;
        log_degradations(&outcome);
        Ok(())
    }

    async fn set_tun_mode(&self, enabled: bool) -> anyhow::Result<()> {
        let outcome = self
            .patch_clash_config(ClashConfigPatch {
                enable_tun_mode: Some(enabled),
                ..Default::default()
            })
            .await?;
        log_degradations(&outcome);
        Ok(())
    }
}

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
