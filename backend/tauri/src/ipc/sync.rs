//! Typed desktop entry points for the shared, desktop-only sync namespace.
use super::{ChimeraClient, Result, State};
use chimera_contracts::sync::{ProviderKind, SyncSettings};
use chimera_core::sync::SnapshotSummary;
use chimera_rpc::commands::settings::sync::{SyncRunView, SyncSecrets, SyncSettingsView};
use chimera_runtime_values::sync::{
    SyncConflict, SyncConnectionReport, SyncDevice, SyncResolution, SyncStatus,
};

#[tauri::command]
#[specta::specta]
pub async fn get_sync_status(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
) -> Result<SyncStatus> {
    Ok(client
        .call_shared_rpc(window.label(), "get_sync_status", serde_json::json!({}))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_sync_settings(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
) -> Result<SyncSettingsView> {
    Ok(client
        .call_shared_rpc(window.label(), "get_sync_settings", serde_json::json!({}))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn get_sync_provider_kinds(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
) -> Result<Vec<ProviderKind>> {
    Ok(client
        .call_shared_rpc(
            window.label(),
            "get_sync_provider_kinds",
            serde_json::json!({}),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn list_sync_conflicts(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
) -> Result<Vec<SyncConflict>> {
    Ok(client
        .call_shared_rpc(window.label(), "list_sync_conflicts", serde_json::json!({}))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn list_sync_snapshots(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
) -> Result<Vec<SnapshotSummary>> {
    Ok(client
        .call_shared_rpc(window.label(), "list_sync_snapshots", serde_json::json!({}))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn list_sync_devices(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
) -> Result<Vec<SyncDevice>> {
    Ok(client
        .call_shared_rpc(window.label(), "list_sync_devices", serde_json::json!({}))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn configure_sync(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
    settings: SyncSettings,
    secrets: Option<SyncSecrets>,
) -> Result<()> {
    Ok(client
        .call_shared_rpc(
            window.label(),
            "configure_sync",
            serde_json::json!({"settings":settings,"secrets":secrets}),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn test_sync_connection(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
    settings: SyncSettings,
    secrets: Option<SyncSecrets>,
) -> Result<SyncConnectionReport> {
    Ok(client
        .call_shared_rpc(
            window.label(),
            "test_sync_connection",
            serde_json::json!({"settings":settings,"secrets":secrets}),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn enable_sync(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
) -> Result<SyncRunView> {
    Ok(client
        .call_shared_rpc(window.label(), "enable_sync", serde_json::json!({}))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn disable_sync(client: State<'_, ChimeraClient>, window: tauri::Window) -> Result<()> {
    Ok(client
        .call_shared_rpc(window.label(), "disable_sync", serde_json::json!({}))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn sync_now(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
) -> Result<SyncRunView> {
    Ok(client
        .call_shared_rpc(window.label(), "sync_now", serde_json::json!({}))
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn resolve_sync_conflicts(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
    resolutions: Vec<SyncResolution>,
) -> Result<SyncRunView> {
    Ok(client
        .call_shared_rpc(
            window.label(),
            "resolve_sync_conflicts",
            serde_json::json!({"resolutions":resolutions}),
        )
        .await?)
}

#[tauri::command]
#[specta::specta]
pub async fn restore_sync_snapshot(
    client: State<'_, ChimeraClient>,
    window: tauri::Window,
    snapshot_id: String,
) -> Result<()> {
    Ok(client
        .call_shared_rpc(
            window.label(),
            "restore_sync_snapshot",
            serde_json::json!({"snapshotId":snapshot_id}),
        )
        .await?)
}
