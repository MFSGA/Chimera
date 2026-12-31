//! Shared declarations from the pinned ref logs.core.
use crate::error::Result;
use crate::registry::RpcState;
use chimera_contracts::logs::{CoreLogCursor, CoreLogStatus, CoreLogStatusSummary};
use chimera_core::client::ChimeraClient;
use chimera_core::logs::query::{
    CoreLogPage, CoreLogPageSummary, CoreLogQuery, CoreLogRecord, CoreLogResult,
    CoreLogSummaryQuery,
};

#[chimera_rpc::rpc(result, expose = [http])]
#[specta::specta]
pub async fn clear_core_logs(
    client: RpcState<'_, ChimeraClient>,
) -> std::result::Result<(), crate::error::CoreLogCommandError> {
    client.clear_core_logs().await.map_err(Into::into)
}

#[chimera_rpc::rpc(result, query, expose = [http], sensitive)]
#[specta::specta]
pub async fn get_core_log(
    client: RpcState<'_, ChimeraClient>,
    cursor: CoreLogCursor,
) -> CoreLogResult<CoreLogRecord> {
    client.get_core_log(cursor).await
}

#[chimera_rpc::rpc(result, query, expose = [http], sensitive)]
#[specta::specta]
pub async fn get_core_log_status(
    client: RpcState<'_, ChimeraClient>,
) -> CoreLogResult<CoreLogStatus> {
    client.get_core_log_status().await
}

#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn get_core_log_status_summary(
    client: RpcState<'_, ChimeraClient>,
) -> Result<CoreLogStatusSummary> {
    Ok(client.get_core_log_status_summary().await?)
}

#[chimera_rpc::rpc(expose = [http, local], result, query, sensitive)]
#[specta::specta]
pub async fn query_core_logs(
    client: RpcState<'_, ChimeraClient>,
    query: CoreLogQuery,
) -> CoreLogResult<CoreLogPage> {
    client.query_core_logs(query).await
}

#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn query_core_logs_summary(
    client: RpcState<'_, ChimeraClient>,
    query: CoreLogSummaryQuery,
) -> Result<CoreLogPageSummary> {
    Ok(client.query_core_logs_summary(query).await?)
}
