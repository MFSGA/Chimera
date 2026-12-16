//! The configuration status and retrying effects that failed.
use crate::registry::RpcState;
use chimera_core::client::ChimeraClient;

#[chimera_rpc::rpc(optional_capabilities(elevation, os_integration, presentation), expose = [http])]
pub async fn retry_configuration_runtime(
    client: RpcState<'_, ChimeraClient>,
) -> anyhow::Result<()> {
    client.retry_configuration_runtime().await
}

#[chimera_rpc::rpc(capabilities(http_server), query)]
pub async fn get_http_server_status(
    client: RpcState<'_, ChimeraClient>,
) -> anyhow::Result<chimera_core::client::http_server::HttpServerStatus> {
    Ok(client.http_server_status().await?)
}

#[chimera_rpc::rpc(query, expose = [http, local])]
pub fn get_configuration_status_summary(
    client: RpcState<'_, ChimeraClient>,
) -> anyhow::Result<chimera_runtime_values::observation::ConfigurationStatusSummary> {
    Ok((&client.configuration_status_snapshot()?).into())
}
