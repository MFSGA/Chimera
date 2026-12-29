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
