//! Shared declarations from the pinned ref proxy.groups.
use crate::{error::Result, registry::RpcState};
use chimera_core::client::ChimeraClient;
use indexmap::IndexMap;

#[chimera_rpc::rpc(expose = [http, local], optional_capabilities(presentation), query)]
#[specta::specta]
pub async fn get_proxies(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_core::clash::proxies::Proxies> {
    Ok(client.get_proxies().await?)
}

#[chimera_rpc::rpc(optional_capabilities(presentation), expose = [http])]
#[specta::specta]
pub async fn mutate_proxies(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_core::clash::proxies::Proxies> {
    Ok(client.refresh_proxies().await?)
}

#[chimera_rpc::rpc(expose = [http, local], optional_capabilities(presentation), privacy)]
#[specta::specta]
pub async fn select_proxy(
    client: RpcState<'_, ChimeraClient>,
    group: String,
    name: String,
) -> Result<chimera_rpc_protocol::types::RpcUnitMutationOutcome> {
    Ok(client.select_proxy(group, name).await?.into())
}

#[chimera_rpc::rpc(optional_capabilities(presentation), privacy, expose = [http])]
#[specta::specta]
pub async fn clear_proxy_fixed(
    client: RpcState<'_, ChimeraClient>,
    group: String,
) -> Result<chimera_rpc_protocol::types::RpcUnitMutationOutcome> {
    Ok(client.clear_proxy_fixed(group).await?.into())
}

#[chimera_rpc::rpc(optional_capabilities(presentation), query, expose = [http], sensitive)]
#[specta::specta]
pub async fn get_proxy_group_icons(
    client: RpcState<'_, ChimeraClient>,
) -> Result<IndexMap<clash_api::ProxyName, String>> {
    Ok(client.proxy_group_icons().await?)
}
