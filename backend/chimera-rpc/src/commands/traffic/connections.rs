//! Shared declarations from the pinned ref traffic.connections.
use crate::{error::Result, registry::RpcState};
use chimera_core::client::ChimeraClient;

#[chimera_rpc::rpc(expose = [http])]
#[specta::specta]
pub async fn clear_clash_ws_history(
    client: RpcState<'_, ChimeraClient>,
    kind: chimera_core::clash::ws::ClashWsKind,
) -> Result {
    client.clear_clash_ws_history(kind).await?;
    Ok(())
}

#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn get_clash_ws_snapshot(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_core::clash::ws::ClashWsSnapshot> {
    Ok(client.clash_ws_snapshot().await?)
}

#[chimera_rpc::rpc(expose = [http, local], query)]
#[specta::specta]
pub async fn query_traffic_active_connection_ids(
    client: RpcState<'_, ChimeraClient>,
    filters: Vec<chimera_traffic::TrafficFilter>,
) -> Result<Vec<String>> {
    Ok(client.query_traffic_active_connection_ids(filters).await?)
}

#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn query_traffic_closed_connections(
    client: RpcState<'_, ChimeraClient>,
    range: chimera_traffic::TrafficRange,
    filters: Vec<chimera_traffic::TrafficFilter>,
    before: Option<chimera_traffic::ClosedCursor>,
    limit: usize,
) -> Result<chimera_traffic::ClosedPage> {
    Ok(client
        .query_traffic_closed_connections(range, filters, before, limit)
        .await?)
}

#[chimera_rpc::rpc(expose = [http])]
#[specta::specta]
pub async fn set_clash_ws_recording(
    client: RpcState<'_, ChimeraClient>,
    kind: chimera_core::clash::ws::ClashWsKind,
    enabled: bool,
) -> Result<chimera_core::clash::ws::ClashWsRecording> {
    Ok(client.set_clash_ws_recording(kind, enabled).await?)
}
