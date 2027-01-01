//! Desktop hotkey transaction and presentation adapters.
pub mod ports;

use self::ports::{HotkeyAction, HotkeyBindings, HotkeyParseError};
use super::{
    ChimeraClient,
    effects::{plan::EffectKind, status::EffectHealth},
};
use anyhow::Result;

/// Keep the existing translated desktop message at the transport boundary.
pub(crate) fn localized_parse_error(error: &HotkeyParseError) -> String {
    use rust_i18n::t;
    match error {
        HotkeyParseError::MalformedEntry { entry } => {
            t!("hotkey_error.malformed_entry", entry = entry).into_owned()
        }
        HotkeyParseError::UnknownFunction { function } => {
            t!("hotkey_error.unknown_function", function = function).into_owned()
        }
        HotkeyParseError::EmptyKeySegment { accelerator }
        | HotkeyParseError::UnsupportedAccelerator { accelerator, .. } => {
            t!("hotkey_error.invalid_hotkey", hotkey = accelerator).into_owned()
        }
        HotkeyParseError::MissingSuperKey { .. } => {
            t!("hotkey_error.missing_super_key").into_owned()
        }
        HotkeyParseError::DuplicateAccelerator { accelerator, .. } => {
            t!("hotkey_error.duplicate_accelerator", hotkey = accelerator).into_owned()
        }
    }
}

pub(crate) fn validate_bindings(
    raw: &[String],
    accelerators: &dyn ports::AcceleratorValidator,
) -> Result<HotkeyBindings> {
    HotkeyBindings::parse(raw, accelerators)
        .map_err(|error| anyhow::anyhow!(localized_parse_error(&error)))
}

impl ChimeraClient {
    pub(crate) async fn set_hotkeys(
        &self,
        hotkeys: Vec<String>,
    ) -> Result<super::MutationOutcome<()>> {
        let _guard = self.inner.hotkey_mutation.lock().await;
        validate_bindings(&hotkeys, self.inner.accelerators.as_ref())?;
        self.inner
            .shared
            .application()
            .patch(chimera_config::application::ChimeraAppConfigPatch {
                hotkeys: Some(hotkeys),
                ..Default::default()
            })
            .await?;
        let mut degradations = Vec::new();
        if let Err(error) = crate::config::core::Config::verge().data().save_file() {
            degradations.push(super::Degradation {
                phase: super::DegradationPhase::LegacyMirror,
                code: "legacy_hotkey_mirror_save_failed".into(),
                message: error.to_string(),
                retryable: false,
            });
        }
        degradations.extend(self.hotkey_degradation().await);
        Ok(super::MutationOutcome::from_parts((), degradations))
    }

    /// The Application owner already published this slice. Observe that
    /// revision instead of enqueuing a second shortcut registration.
    pub(super) async fn hotkey_degradation(&self) -> Option<super::Degradation> {
        let health = self
            .inner
            .effects
            .settled(EffectKind::Hotkeys)
            .await
            .unwrap_or_else(|error| EffectHealth::Degraded {
                code: "hotkey_effect_wait_failed",
                message: error.to_string(),
                retryable: true,
            });
        if let EffectHealth::Degraded { code, message, .. } = &health {
            tracing::warn!(%code, %message, "saved global shortcuts did not fully register");
        }
        super::effects::status::degradation_for(EffectKind::Hotkeys, &health)
    }

    /// Compose the reference dispatcher with the desktop transaction and window ports.
    pub(crate) async fn dispatch_hotkey_action(&self, action: HotkeyAction) -> Result<()> {
        self.inner.shared.dispatch_hotkey_action(action).await
    }
}
