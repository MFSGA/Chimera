//! Chooses which window an app entry request shows.

use anyhow::{Context as _, Result};
use chimera_config::application::{ChimeraAppConfig, WindowType};
use tauri::{AppHandle, Manager as _};

use crate::{
    client::ChimeraClient,
    consts::{LEGACY_WINDOW_LABEL, MAIN_WINDOW_LABEL},
    ipc::system::os::PendingDeepLinks,
    window::{
        WindowManager, WindowPresentation,
        kinds::{LegacyWindow, MainWindow},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryTrigger {
    Startup,
    User,
    Hotkey,
    DeepLink,
}

pub(crate) fn window_label(window_type: WindowType) -> &'static str {
    match window_type {
        WindowType::Legacy => LEGACY_WINDOW_LABEL,
        WindowType::Main => MAIN_WINDOW_LABEL,
    }
}

// Chimera keeps both presentation modes. A link already delivered by macOS
// before the window manager existed must override a silent startup.
fn entry_window(
    config: &ChimeraAppConfig,
    trigger: EntryTrigger,
    has_pending_deep_link: bool,
) -> Option<WindowType> {
    if trigger == EntryTrigger::Startup && config.enable_silent_start && !has_pending_deep_link {
        None
    } else {
        Some(config.window_type)
    }
}

/// Every entry into the app's main UI goes through this decision, including silent startup.
pub fn open_app_entry(app: &AppHandle, trigger: EntryTrigger) -> Result<()> {
    if let Some(presentation) = request_entry(app, trigger)? {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            crate::log_err!(complete_handoff(&app, presentation).await);
        });
    }
    Ok(())
}

/// For RPC callers, carry presentation failure back to the requesting UI.
pub async fn open_app_entry_and_wait(app: &AppHandle, trigger: EntryTrigger) -> Result<()> {
    if let Some(presentation) = request_entry(app, trigger)? {
        complete_handoff(app, presentation).await?;
    }
    Ok(())
}

fn request_entry(app: &AppHandle, trigger: EntryTrigger) -> Result<Option<WindowPresentation>> {
    let windows = app
        .try_state::<WindowManager>()
        .context("window manager is not ready")?;
    let client = app
        .try_state::<ChimeraClient>()
        .context("application client is not ready")?;
    let config = client.app_config_snapshot();
    let pending = trigger == EntryTrigger::Startup && app.state::<PendingDeepLinks>().has_pending();
    let Some(window_type) = entry_window(&config, trigger, pending) else {
        return Ok(None);
    };
    let label = window_label(window_type);
    if trigger == EntryTrigger::Hotkey && windows.is_wanted(label) {
        windows.close(label);
        return Ok(None);
    }
    if trigger == EntryTrigger::User {
        return match window_type {
            WindowType::Legacy => windows.open_presented(&LegacyWindow).map(Some),
            WindowType::Main => windows.open_presented(&MainWindow).map(Some),
        };
    }
    match window_type {
        WindowType::Legacy => windows.open(&LegacyWindow, None)?,
        WindowType::Main => windows.open(&MainWindow, None)?,
    };
    Ok(None)
}

async fn complete_handoff(_app: &AppHandle, presentation: WindowPresentation) -> Result<()> {
    // Chimera's UI switch closes the source only after committing the new
    // selection. There is no separate first-run notice window to dismiss.
    presentation.wait().await
}

#[cfg(test)]
mod tests {
    use super::{EntryTrigger, entry_window, window_label};
    use chimera_config::application::{ChimeraAppConfig, WindowType};

    #[test]
    fn startup_window_selection_uses_the_typed_window_type() {
        let main_config = ChimeraAppConfig {
            window_type: WindowType::Main,
            ..ChimeraAppConfig::default()
        };
        assert_eq!(
            entry_window(&main_config, EntryTrigger::Startup, false),
            Some(WindowType::Main)
        );
        assert_eq!(
            window_label(WindowType::Main),
            crate::consts::MAIN_WINDOW_LABEL
        );

        let legacy_config = ChimeraAppConfig {
            window_type: WindowType::Legacy,
            ..ChimeraAppConfig::default()
        };
        assert_eq!(
            entry_window(&legacy_config, EntryTrigger::Startup, false),
            Some(WindowType::Legacy)
        );
        assert_eq!(
            window_label(WindowType::Legacy),
            crate::consts::LEGACY_WINDOW_LABEL
        );
    }

    #[test]
    fn silent_start_suppresses_initial_window_selection() {
        let config = ChimeraAppConfig {
            enable_silent_start: true,
            ..ChimeraAppConfig::default()
        };

        assert_eq!(entry_window(&config, EntryTrigger::Startup, false), None);
        assert_eq!(
            window_label(config.window_type),
            crate::consts::LEGACY_WINDOW_LABEL
        );
    }

    #[test]
    fn early_deep_link_opens_the_configured_window_even_on_silent_start() {
        for window_type in [WindowType::Main, WindowType::Legacy] {
            let config = ChimeraAppConfig {
                enable_silent_start: true,
                window_type,
                ..ChimeraAppConfig::default()
            };
            let pending = crate::ipc::system::os::PendingDeepLinks::default();
            pending.push("chimera://install-config?url=https%3A%2F%2Fexample.invalid".into());
            assert_eq!(
                entry_window(&config, EntryTrigger::Startup, pending.has_pending()),
                Some(window_type)
            );
            assert!(pending.has_pending(), "only the frontend claims this link");
        }
    }

    #[test]
    fn only_an_unrequested_startup_may_stay_silent() {
        for window_type in [WindowType::Main, WindowType::Legacy] {
            let config = ChimeraAppConfig {
                enable_silent_start: true,
                window_type,
                ..ChimeraAppConfig::default()
            };
            for trigger in [
                EntryTrigger::User,
                EntryTrigger::Hotkey,
                EntryTrigger::DeepLink,
            ] {
                assert_eq!(entry_window(&config, trigger, false), Some(window_type));
            }
        }
    }
}
