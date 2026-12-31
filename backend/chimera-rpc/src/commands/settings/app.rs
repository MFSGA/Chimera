//! Ordinary and sensitive application settings from the committed owner.
use crate::{error::Result, registry::RpcState};
use chimera_config::application::{ApplicationSettings, ChimeraAppConfig};
use chimera_core::client::ChimeraClient;

#[chimera_rpc::rpc(query, expose = [http], sensitive)]
#[specta::specta]
pub async fn get_app_config(client: RpcState<'_, ChimeraClient>) -> Result<ChimeraAppConfig> {
    Ok(client.get_app_config().await?)
}

#[chimera_rpc::rpc(query, expose = [http, local])]
#[specta::specta]
pub async fn get_app_settings(client: RpcState<'_, ChimeraClient>) -> Result<ApplicationSettings> {
    Ok(client.get_app_settings().await?)
}

use chimera_config::application::ApplicationPreferencesPatch;
use chimera_rpc_protocol::types::RpcUnitMutationOutcome;

#[chimera_rpc::rpc(privacy, optional_capabilities(os_integration, presentation, elevation), expose = [http, local])]
#[specta::specta]
pub async fn patch_app_config(
    client: RpcState<'_, ChimeraClient>,
    patch: ApplicationPreferencesPatch,
) -> Result<RpcUnitMutationOutcome> {
    Ok(client.patch_app_config(patch.into()).await?.into())
}
