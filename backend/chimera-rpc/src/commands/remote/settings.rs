//! The remote-access settings, the HTTPS certificate and the local socket's state.

use chimera_config::application::RemoteAccessConfig;
use chimera_contracts::auth::RemoteAccessCertificates;
use chimera_core::client::ChimeraClient;
use chimera_rpc_protocol::types::RpcUnitMutationOutcome;

use crate::{error::Result, registry::RpcState};

/// Remote access widens who can reach the application, so it has its own command, reachable from
/// the desktop and the same-user local socket but never over HTTP; `patch_app_config` rejects the
/// section.
#[chimera_rpc::rpc(privacy, capabilities(http_server))]
#[specta::specta]
pub async fn set_remote_access(
    client: RpcState<'_, ChimeraClient>,
    config: RemoteAccessConfig,
) -> Result<RpcUnitMutationOutcome> {
    Ok(client.set_remote_access(config).await?.into())
}

/// Replaces the HTTPS certificate and makes the listener present the new one. Clients that pinned
/// the old fingerprint refuse the server until they pin the new one, so it is a remote
/// administration command, never reachable over HTTP.
#[chimera_rpc::rpc(privacy, capabilities(http_server))]
#[specta::specta]
pub async fn reset_remote_access_tls(
    client: RpcState<'_, ChimeraClient>,
) -> Result<RpcUnitMutationOutcome> {
    Ok(client.reset_remote_access_tls().await?.into())
}

/// The fields of the local root clients trust and of the certificate it issued to the listener,
/// or `None` before HTTPS was first turned on. They are read without making either, so the
/// settings page shows them while nothing listens. Only the desktop settings page asks for them.
#[chimera_rpc::rpc(query, expose = [])]
#[specta::specta]
pub async fn get_remote_access_certificate(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Option<RemoteAccessCertificates>> {
    Ok(client.remote_access_certificates().await?)
}

/// The local socket's state. Its endpoint is a filesystem path, so only a remote administrator
/// reads it, and it is never offered over HTTP.
#[chimera_rpc::rpc(query)]
#[specta::specta]
pub async fn get_local_socket_status(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_core::client::local_socket::LocalSocketStatus> {
    Ok(client.local_socket_status().await?)
}

/// The host's IPv4 networks for the LAN allowlist; desktop only.
#[chimera_rpc::rpc(query, expose = [])]
#[specta::specta]
pub async fn list_local_networks(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Vec<chimera_config::application::LocalNetwork>> {
    Ok(client.local_networks().await?)
}
