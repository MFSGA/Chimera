//! Application logs: log files, log sessions and frontend event reports.

use chimera_core::client::ChimeraClient;

use crate::error::Result;
use crate::registry::{RpcCaller, RpcState};

chimera_rpc::resource!(route "logs_archive", targets = [http], sensitive);

#[chimera_rpc::rpc(expose = [http, local], result, owner, operation = chimera_rpc_protocol::operations::CloseLogSession, access = read)]
#[specta::specta]
pub async fn close_log_session(
    window: RpcCaller,
    client: RpcState<'_, ChimeraClient>,
    source: chimera_contracts::logs::LogSource,
    session: String,
) -> chimera_logging::LogResult<()> {
    client
        .close_log_session(source, window.label().to_string(), session)
        .await
}

#[chimera_rpc::rpc(expose = [http, local], result, operation = chimera_rpc_protocol::operations::ListLogFiles, query)]
#[specta::specta]
pub async fn list_log_files(
    client: RpcState<'_, ChimeraClient>,
    source: chimera_contracts::logs::LogSource,
) -> chimera_logging::LogResult<Vec<chimera_logging::LogFileInfo>> {
    client.list_log_files(source).await
}

#[chimera_rpc::rpc(expose = [http, local], result, owner, operation = chimera_rpc_protocol::operations::OpenLogSession, access = read)]
#[specta::specta]
pub async fn open_log_session(
    window: RpcCaller,
    client: RpcState<'_, ChimeraClient>,
    source: chimera_contracts::logs::LogSource,
    request: chimera_logging::OpenLogs,
) -> chimera_logging::LogResult<chimera_logging::LogSession> {
    client
        .open_log_session(source, window.label().to_string(), request)
        .await
}

#[chimera_rpc::rpc(expose = [http, local], result, owner, operation = chimera_rpc_protocol::operations::QueryLogs, access = read, sensitive)]
#[specta::specta]
pub async fn query_logs(
    window: RpcCaller,
    client: RpcState<'_, ChimeraClient>,
    source: chimera_contracts::logs::LogSource,
    request: chimera_logging::QueryLogs,
) -> chimera_logging::LogResult<chimera_logging::LogPage> {
    client
        .query_logs(source, window.label().to_string(), request)
        .await
}

/// Public app and service log page summary without message text, raw lines, target strings, or text filters.
#[chimera_rpc::rpc(result, owner, access = read, expose = [http])]
#[specta::specta]
pub async fn query_logs_summary(
    window: RpcCaller,
    client: RpcState<'_, ChimeraClient>,
    source: chimera_contracts::logs::LogSource,
    request: chimera_core::client::logs::QueryLogSummary,
) -> chimera_logging::LogResult<chimera_core::client::logs::LogPageSummary> {
    client
        .query_logs_summary(source, window.label().to_string(), request)
        .await
}

#[chimera_rpc::rpc(owner, expose = [http])]
#[specta::specta]
pub fn report_frontend_events(
    window: RpcCaller,
    client: RpcState<'_, ChimeraClient>,
    batch: chimera_core::client::frontend_events::FrontendEventBatch,
) -> Result {
    client.report_frontend_events(window.label(), batch);
    Ok(())
}
