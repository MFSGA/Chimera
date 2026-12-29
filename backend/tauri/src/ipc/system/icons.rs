//! The desktop-only `system.icons` commands. The shared ones are in
//! `chimera_rpc::commands::system::icons`.

use std::path::PathBuf;

use crate::ipc::{IpcError, Result};
use chimera_core::client::ChimeraClient;
use chimera_paths::PathResolver;
use chimera_rpc_protocol::values::TrayIcon;
use tauri::State;

#[chimera_rpc::rpc(capabilities(presentation), expose = [])]
#[tauri::command]
#[specta::specta]
async fn set_tray_icon(
    app_handle: tauri::AppHandle,
    client: State<'_, ChimeraClient>,
    paths: State<'_, PathResolver>,
    mode: TrayIcon,
    path: Option<PathBuf>,
) -> Result {
    if client.shutdown().is_cancelled() {
        return Err(IpcError::Custom("client is shutting down".into()));
    }
    let scale = crate::core::tray::Tray::max_scale_factor(&app_handle);
    (crate::core::tray::icon::set_icon(&paths, mode, path, scale))?;
    // Checked here, so a bad icon reaches the caller; only applying it to the
    // tray is queued.
    (crate::core::tray::icon::check_icon(&crate::core::tray::icon::get_icon(&paths, &mode)))?;
    crate::core::tray::Tray::request(&app_handle, crate::core::tray::TrayWork::PART)
        .map_err(IpcError::unknown)?;
    // The widget logo may show the tray's icons.
    client.request_widget_logo_refresh()?;
    Ok(())
}

/// Sets the statistic widget's own icon for `mode` from a file, or resets it
/// to the bundled one when `path` is `None`.
#[chimera_rpc::rpc(capabilities(presentation), expose = [])]
#[tauri::command]
#[specta::specta]
async fn set_widget_icon(
    client: State<'_, ChimeraClient>,
    paths: State<'_, PathResolver>,
    mode: TrayIcon,
    path: Option<PathBuf>,
) -> Result {
    if client.shutdown().is_cancelled() {
        return Err(IpcError::Custom("client is shutting down".into()));
    }
    crate::core::widget_logo::set_icon(&paths, mode, path)?;
    client.request_widget_logo_refresh()?;
    Ok(())
}
