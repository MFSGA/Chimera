//! The desktop-only `system.window` commands. The shared ones are in
//! `chimera_rpc::commands::system::window`.

use tauri::{AppHandle, Manager, State, Webview};

use crate::{
    ipc::Result,
    utils::resolve,
    window::{
        WindowManager, kinds,
        kinds::{EditorWindow, EditorWindowType, LegacyWindow, MainWindow},
    },
};

#[chimera_rpc::rpc(capabilities(window))]
#[tauri::command]
#[specta::specta]
pub async fn create_debug_tray_menu_window(app_handle: AppHandle) -> Result<()> {
    kinds::create_debug_tray_menu_window(&app_handle)?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(window))]
#[tauri::command]
#[specta::specta]
async fn create_editor_window(
    windows: State<'_, WindowManager>,
    window_type: EditorWindowType,
    uid: Option<String>,
) -> Result<()> {
    let (window, params) = EditorWindow::for_type(window_type, uid.as_deref())?;
    windows.open(&window, params)?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(window))]
#[tauri::command]
#[specta::specta]
async fn create_main_window(webview: Webview, windows: State<'_, WindowManager>) -> Result<()> {
    // The tray asks for the dashboard. The UI switch explicitly requests
    // Main before committing the selection and must not be redirected.
    if webview.label() == crate::consts::TRAY_MENU_WINDOW_LABEL {
        use crate::desktop::first_run::{self, EntryTrigger};
        first_run::open_app_entry_and_wait(webview.app_handle(), EntryTrigger::User).await?;
    } else {
        windows.open_presented(&MainWindow)?.wait().await?;
    }
    Ok(())
}

#[chimera_rpc::rpc(capabilities(window))]
#[tauri::command]
#[specta::specta]
async fn create_legacy_window(windows: State<'_, WindowManager>) -> Result<()> {
    windows.open_presented(&LegacyWindow)?.wait().await?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(lifecycle))]
#[tauri::command]
#[specta::specta]
fn quit_application(app_handle: AppHandle) {
    crate::utils::help::quit_application(&app_handle);
}

/// The calling window has rendered. Its label comes from the invoking webview,
/// so a window can only report itself.
#[chimera_rpc::rpc(capabilities(caller_webview))]
#[tauri::command]
#[specta::specta]
async fn report_window_ready(windows: State<'_, WindowManager>, webview: Webview) -> Result<()> {
    windows.report_ready(webview.label());
    resolve::mark_frontend_mounted(webview.label());
    Ok(())
}

#[chimera_rpc::rpc(capabilities(lifecycle))]
#[tauri::command]
#[specta::specta]
fn restart_application(app_handle: tauri::AppHandle) -> Result {
    crate::utils::help::restart_application(&app_handle);
    Ok(())
}

#[chimera_rpc::rpc(capabilities(window))]
#[tauri::command]
#[specta::specta]
async fn save_window_size_state(windows: State<'_, WindowManager>, label: String) -> Result<()> {
    if !matches!(
        label.as_str(),
        crate::consts::LEGACY_WINDOW_LABEL | crate::consts::MAIN_WINDOW_LABEL
    ) {
        return Err(anyhow::anyhow!("unknown window label: {label}").into());
    }
    windows.save_window_geometry(&label).await?;
    Ok(())
}
