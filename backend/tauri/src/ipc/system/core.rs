//! The desktop-only `system.core` commands. The shared ones are in
//! `chimera_rpc::commands::system::core`.

use crate::ipc::Result;
use chimera_config::application::ClashCore;
use chimera_core::client::ChimeraClient;
use tauri::State;

#[chimera_rpc::rpc(query, expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn get_core_version(
    client: State<'_, ChimeraClient>,
    core_type: ClashCore,
) -> Result<String> {
    let version = client.get_core_version(core_type).await?;
    Ok(format_core_version(&core_type, &version))
}

#[chimera_rpc::rpc(capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
pub fn open_core_dir() -> Result<()> {
    let core_dir = (tauri::utils::platform::current_exe())?;
    let core_dir = core_dir
        .parent()
        .ok_or("failed to get core dir".to_string())?;
    (crate::utils::open::that(core_dir))?;
    Ok(())
}

/// Keep the stable desktop IPC prefix. Diagnostics use the raw core banner token.
fn format_core_version(core_type: &ClashCore, version: &str) -> String {
    match core_type {
        ClashCore::ClashRs | ClashCore::ChimeraClient if !version.starts_with('v') => {
            format!("v{version}")
        }
        _ => version.to_owned(),
    }
}

#[cfg(test)]
mod core_version_tests {
    use super::format_core_version;
    use crate::config::chimera::ClashCore;

    #[test]
    fn alpha_version_matches_its_manifest_without_a_false_update_badge() {
        let version = "0.26.3-alpha+sha.229218a";

        assert_eq!(
            format_core_version(&ClashCore::ChimeraClientAlpha, version),
            version
        );
        assert_eq!(
            format_core_version(&ClashCore::ChimeraClient, "0.26.3"),
            "v0.26.3"
        );
        assert_eq!(
            format_core_version(&ClashCore::ClashRs, "v0.22.0"),
            "v0.22.0"
        );
    }
}

#[chimera_rpc::rpc(expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn set_core_variant(
    client: State<'_, ChimeraClient>,
    core_type: ClashCore,
    tags: std::collections::BTreeSet<String>,
) -> Result<()> {
    client.set_core_variant(core_type, tags).await?;
    Ok(())
}
#[chimera_rpc::rpc(optional_capabilities(elevation,presentation),expose=[])]
#[tauri::command]
#[specta::specta]
pub async fn update_core(
    client: State<'_, crate::client::ChimeraClient>,
    updater: State<'_, tokio::sync::RwLock<crate::core::updater::UpdaterManager>>,
    core_type: ClashCore,
) -> Result<usize> {
    if core_type.has_compatibility_policy() {
        return Ok(client.download_core_update(core_type).await?);
    }
    let event_id = updater
        .write()
        .await
        .update_product_core(&client, &core_type)
        .await?;
    Ok(event_id)
}
