//! Shared declarations from the pinned ref profile.providers.
use crate::{error::Result, registry::RpcState};
use chimera_core::client::ChimeraClient;

#[chimera_rpc::rpc(expose = [http])]
#[specta::specta]
pub async fn clash_api_update_providers_rules(
    client: RpcState<'_, ChimeraClient>,
    name: String,
) -> Result<()> {
    Ok(client.update_clash_rule_provider(name).await?)
}

#[chimera_rpc::rpc(expose = [http], optional_capabilities(presentation))]
#[specta::specta]
pub async fn update_proxy_provider(
    client: RpcState<'_, ChimeraClient>,
    name: String,
) -> Result<()> {
    Ok(client.update_proxy_provider(name).await?)
}
