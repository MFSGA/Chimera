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

use crate::{consts::FIRST_RUN_WINDOW_LABEL, window::kinds::FirstRunWindow};
use chimera_core::client::first_run::FirstRunStatus;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryWindow {
    FirstRun,
    Main,
    Nothing,
}

fn entry_window(status: &FirstRunStatus, trigger: EntryTrigger, silent_start: bool) -> EntryWindow {
    if status.notice_required() {
        EntryWindow::FirstRun
    } else if trigger == EntryTrigger::Startup && silent_start {
        EntryWindow::Nothing
    } else {
        EntryWindow::Main
    }
}

pub(crate) fn window_label(window_type: WindowType) -> &'static str {
    match window_type {
        WindowType::Legacy => LEGACY_WINDOW_LABEL,
        WindowType::Main => MAIN_WINDOW_LABEL,
    }
}

// Chimera keeps both presentation modes. A link already delivered by macOS
// before the window manager existed must override a silent startup.
fn selected_window(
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
    match entry_window(
        &client.first_run_status(),
        trigger,
        config.enable_silent_start && !pending,
    ) {
        EntryWindow::FirstRun => {
            windows.open(&FirstRunWindow, None)?;
            return Ok(None);
        }
        EntryWindow::Nothing => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if app
                    .state::<ChimeraClient>()
                    .selected_core_block()
                    .await
                    .is_some()
                {
                    let windows = app.state::<WindowManager>();
                    if ![
                        MAIN_WINDOW_LABEL,
                        LEGACY_WINDOW_LABEL,
                        FIRST_RUN_WINDOW_LABEL,
                    ]
                    .iter()
                    .any(|label| windows.is_wanted(label))
                    {
                        crate::log_err!(
                            crate::ipc::system::os::show_native_notification(
                                app.clone(),
                                crate::consts::APP_NAME.to_string(),
                                Some(rust_i18n::t!("activity.core_blocked").into_owned())
                            )
                            .await
                        );
                    }
                }
            });
            return Ok(None);
        }
        EntryWindow::Main => {}
    }
    let Some(window_type) = selected_window(&config, trigger, pending) else {
        return Ok(None);
    };
    let label = window_label(window_type);
    if trigger == EntryTrigger::Hotkey && windows.is_wanted(label) {
        windows.close(label);
        return Ok(None);
    }
    if trigger == EntryTrigger::User || windows.is_wanted(FIRST_RUN_WINDOW_LABEL) {
        return match window_type {
            WindowType::Legacy => windows.open_presented(&LegacyWindow).map(Some),
            WindowType::Main => {
                let presentation = windows.open_presented(&MainWindow)?;
                super::section_windows::restore(app);
                Ok(Some(presentation))
            }
        };
    }
    match window_type {
        WindowType::Legacy => windows.open(&LegacyWindow, None)?,
        WindowType::Main => {
            let label = windows.open(&MainWindow, None)?;
            super::section_windows::restore(app);
            label
        }
    };
    Ok(None)
}

async fn complete_handoff(app: &AppHandle, presentation: WindowPresentation) -> Result<()> {
    let from_notice = app
        .state::<WindowManager>()
        .is_wanted(FIRST_RUN_WINDOW_LABEL);
    open_then_dismiss(presentation.wait(), || {
        app.state::<WindowManager>().close(FIRST_RUN_WINDOW_LABEL);
    })
    .await?;
    if from_notice
        && app
            .state::<ChimeraClient>()
            .app_config_snapshot()
            .window_type
            == WindowType::Main
        && app
            .state::<ChimeraClient>()
            .selected_core_block()
            .await
            .is_some()
        && app.state::<WindowManager>().is_wanted(MAIN_WINDOW_LABEL)
    {
        super::section_windows::open_in_main(app, "/main/settings/clash/core-manager")?;
    }
    Ok(())
}
async fn open_then_dismiss(
    presentation: impl std::future::Future<Output = Result<()>>,
    dismiss_first_run: impl FnOnce(),
) -> Result<()> {
    presentation.await?;
    dismiss_first_run();
    Ok(())
}

/// Closing an unaccepted notice is declining; after commitment closing only dismisses a window.
pub fn on_first_run_dismissed(app: &AppHandle) {
    let client = app.state::<ChimeraClient>();
    if client.first_run_status().notice_required() {
        crate::utils::help::quit_application(app);
    } else {
        #[cfg(target_os = "macos")]
        app.state::<WindowManager>().release_dock_icon();
    }
}

#[cfg(test)]
mod tests {
    use super::{EntryTrigger, selected_window, window_label};
    use chimera_config::application::{ChimeraAppConfig, WindowType};

    #[test]
    fn startup_window_selection_uses_the_typed_window_type() {
        let main_config = ChimeraAppConfig {
            window_type: WindowType::Main,
            ..ChimeraAppConfig::default()
        };
        assert_eq!(
            selected_window(&main_config, EntryTrigger::Startup, false),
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
            selected_window(&legacy_config, EntryTrigger::Startup, false),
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

        assert_eq!(selected_window(&config, EntryTrigger::Startup, false), None);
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
                selected_window(&config, EntryTrigger::Startup, pending.has_pending()),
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
                assert_eq!(selected_window(&config, trigger, false), Some(window_type));
            }
        }
    }
    use super::{EntryWindow, entry_window, open_then_dismiss};
    use chimera_config::application::NoticeRevision;
    use chimera_core::client::first_run::{FirstRunStatus, NoticeStatus};
    use jiff::Timestamp;
    #[test]
    fn every_entry_respects_pending_notice_even_in_silent_start() {
        let required = FirstRunStatus {
            notice: NoticeStatus::Required {
                revision: NoticeRevision(1),
                previous: None,
            },
        };
        let accepted = FirstRunStatus {
            notice: NoticeStatus::Accepted {
                revision: NoticeRevision(1),
                accepted_at: Timestamp::UNIX_EPOCH,
            },
        };
        for (trigger, silent_start, accepted_entry) in [
            (EntryTrigger::Startup, false, EntryWindow::Main),
            (EntryTrigger::Startup, true, EntryWindow::Nothing),
            (EntryTrigger::User, false, EntryWindow::Main),
            (EntryTrigger::User, true, EntryWindow::Main),
            (EntryTrigger::Hotkey, false, EntryWindow::Main),
            (EntryTrigger::Hotkey, true, EntryWindow::Main),
            (EntryTrigger::DeepLink, false, EntryWindow::Main),
            (EntryTrigger::DeepLink, true, EntryWindow::Main),
        ] {
            assert_eq!(
                entry_window(&required, trigger, silent_start),
                EntryWindow::FirstRun
            );
            assert_eq!(
                entry_window(&accepted, trigger, silent_start),
                accepted_entry
            );
        }
    }
    #[tokio::test]
    async fn presentation_failure_keeps_notice_open_for_retry() {
        let dismissed = std::cell::Cell::new(false);
        assert!(
            open_then_dismiss(async { anyhow::bail!("unavailable") }, || dismissed
                .set(true))
            .await
            .is_err()
        );
        assert!(!dismissed.get());
        open_then_dismiss(async { Ok(()) }, || dismissed.set(true))
            .await
            .unwrap();
        assert!(dismissed.get());
    }
}
