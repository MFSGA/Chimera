//! The desktop-only `system.update` commands. The shared ones are in
//! `chimera_rpc::commands::system::update`.

use chimera_core::client::ChimeraClient;
use chimera_rpc::error::Result;
use tauri::State;

#[chimera_rpc::rpc(privacy, capabilities(app_update), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn cancel_app_update_download(
    client: State<'_, ChimeraClient>,
) -> Result<chimera_rpc_protocol::types::RpcAppUpdateOutcome> {
    Ok(client.cancel_app_update_download().await?.into())
}

#[chimera_rpc::rpc(privacy, capabilities(app_update), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn check_app_update(
    client: State<'_, ChimeraClient>,
) -> Result<chimera_rpc_protocol::types::RpcAppUpdateOutcome> {
    Ok(client.check_app_update().await?.into())
}

#[chimera_rpc::rpc(privacy, capabilities(app_update), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn discard_app_update_package(
    client: State<'_, ChimeraClient>,
) -> Result<chimera_rpc_protocol::types::RpcAppUpdateOutcome> {
    Ok(client.discard_app_update_package().await?.into())
}

#[chimera_rpc::rpc(privacy, capabilities(app_update), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn download_app_update(
    client: State<'_, ChimeraClient>,
) -> Result<chimera_rpc_protocol::types::RpcAppUpdateOutcome> {
    Ok(client.download_app_update().await?.into())
}

#[chimera_rpc::rpc(capabilities(app_update), query, expose = [], sensitive)]
#[tauri::command]
#[specta::specta]
pub async fn get_app_update_state(
    client: State<'_, ChimeraClient>,
) -> Result<chimera_runtime_values::app_update::AppUpdateSnapshot> {
    Ok(client.get_app_update_state().await?)
}

/// Safe application update phase, progress, and release metadata without raw error diagnostics.
/// The full snapshot is [`get_app_update_state`].
#[chimera_rpc::rpc(capabilities(app_update), query, expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn get_app_update_summary(
    client: State<'_, ChimeraClient>,
) -> Result<chimera_runtime_values::app_update::AppUpdateSummary> {
    Ok(chimera_runtime_values::app_update::AppUpdateSummary::from(
        &client.get_app_update_state().await?,
    ))
}

#[chimera_rpc::rpc(privacy, capabilities(app_update), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn install_app_update(
    client: State<'_, ChimeraClient>,
) -> Result<chimera_rpc_protocol::types::RpcAppUpdateOutcome> {
    Ok(client.install_app_update().await?.into())
}

#[chimera_rpc::rpc(query,expose=[])]
#[tauri::command]
#[specta::specta]
pub async fn get_app_update_changelog(
    client: State<'_, ChimeraClient>,
    from: String,
    to: String,
) -> Result<chimera_core::client::app_update::changelog::AppUpdateChangelog> {
    Ok(client.get_app_update_changelog(&from, &to).await?)
}
