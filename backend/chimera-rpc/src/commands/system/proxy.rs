//! The system proxy, TUN and transparent proxy switches.
use crate::{error::Result, registry::RpcState};
use chimera_config::{
    application::SystemSettingsPatch,
    clash::config::{ClashSystemPatch, overrides::ClashAccessPatch},
};
use chimera_core::client::ChimeraClient;
use chimera_rpc_protocol::types::RpcUnitMutationOutcome;

#[chimera_rpc::rpc(privacy, optional_capabilities(elevation, os_integration, presentation), expose = [http, local])]
#[specta::specta]
pub async fn patch_clash_system_config(
    client: RpcState<'_, ChimeraClient>,
    patch: ClashSystemPatch,
) -> Result<RpcUnitMutationOutcome> {
    Ok(client.patch_clash_config(patch.into()).await?.into())
}

#[chimera_rpc::rpc(privacy, optional_capabilities(elevation, os_integration, presentation), expose = [http])]
#[specta::specta]
pub async fn patch_runtime_access(
    client: RpcState<'_, ChimeraClient>,
    patch: ClashAccessPatch,
) -> Result<RpcUnitMutationOutcome> {
    Ok(client.patch_runtime_overrides(patch.into()).await?.into())
}

#[chimera_rpc::rpc(privacy, optional_capabilities(os_integration, presentation, elevation), expose = [http, local])]
#[specta::specta]
pub async fn patch_system_settings(
    client: RpcState<'_, ChimeraClient>,
    patch: SystemSettingsPatch,
) -> Result<RpcUnitMutationOutcome> {
    // Chimera has not installed the dedicated network-policy authorization flow.
    if patch.network_automation.is_some() {
        return Err(anyhow::anyhow!(
            "network automation policy edits require the dedicated authorized settings command"
        )
        .into());
    }
    Ok(client.patch_app_config(patch.into()).await?.into())
}
