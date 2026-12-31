//! Browser sessions: opening one from the desktop, listing and closing them.

use chimera_contracts::auth::{BrowserSessionSummary, SessionId};
use chimera_core::client::ChimeraClient;

use crate::{error::Result, registry::RpcState};

#[chimera_rpc::rpc(query)]
#[specta::specta]
pub async fn list_remote_browser_sessions(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Vec<BrowserSessionSummary>> {
    Ok(client.remote_auth()?.list_browser_sessions().await?)
}

#[chimera_rpc::rpc]
#[specta::specta]
pub async fn revoke_remote_browser_session(
    client: RpcState<'_, ChimeraClient>,
    id: SessionId,
) -> Result<()> {
    Ok(client.remote_auth()?.revoke_browser_session(id).await?)
}

/// A URL that logs the caller into the running HTTP server. It is a credential, so it is a
/// desktop-only mutation: a query would keep it in a client cache, and no remote transport may
/// return it.
#[chimera_rpc::rpc(capabilities(http_server), expose = [])]
#[specta::specta]
pub async fn create_http_launch_url(client: RpcState<'_, ChimeraClient>) -> Result<Option<String>> {
    Ok(client.http_launch_url().await?)
}
