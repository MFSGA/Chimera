//! Named access tokens for HTTP callers.

use chimera_contracts::auth::{
    AccessTokenSummary, CreateAccessTokenRequest as CoreCreateAccessTokenRequest, Grant, TokenId,
    TokenName,
};
use chimera_core::client::ChimeraClient;
use serde::{Deserialize, Serialize};

use crate::{error::Result, registry::RpcState};

/// Request payload for minting a named remote-access bearer token.
#[derive(Debug, Clone, Deserialize, Serialize, specta::Type)]
pub struct CreateRemoteAccessTokenRequest {
    pub name: TokenName,
    /// A role (`viewer`, `operator` or `admin`) or a custom permission map without `remote`.
    pub grant: Grant,
    #[serde(default)]
    #[specta(optional)]
    pub expires_at_ms: Option<i64>,
}

/// Newly minted access token returned once at creation time.
///
/// Subsequent `list_remote_access_tokens` calls return only non-secret metadata.
#[derive(Clone, Serialize, Deserialize, specta::Type)]
pub struct CreatedRemoteAccessToken {
    pub summary: AccessTokenSummary,
    pub token: String,
}

#[chimera_rpc::rpc(query)]
#[specta::specta]
pub async fn list_remote_access_tokens(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Vec<AccessTokenSummary>> {
    Ok(client.remote_auth()?.list_access_tokens().await?)
}

#[chimera_rpc::rpc]
#[specta::specta]
pub async fn create_remote_access_token(
    client: RpcState<'_, ChimeraClient>,
    request: CreateRemoteAccessTokenRequest,
) -> Result<CreatedRemoteAccessToken> {
    let issued = client
        .remote_auth()?
        .create_access_token(CoreCreateAccessTokenRequest {
            name: request.name,
            grant: request.grant,
            expires_at_ms: request.expires_at_ms,
        })
        .await?;
    Ok(CreatedRemoteAccessToken {
        summary: issued.summary,
        token: issued.token.expose_secret().to_owned(),
    })
}

#[chimera_rpc::rpc]
#[specta::specta]
pub async fn revoke_remote_access_token(
    client: RpcState<'_, ChimeraClient>,
    id: TokenId,
) -> Result<()> {
    Ok(client.remote_auth()?.revoke_access_token(id).await?)
}
