//! Desktop-only acceptance of the usage notice.

use chimera_config::application::{I18nLanguage, NoticeRevision};
use chimera_core::client::ChimeraClient;
use chimera_rpc::error::Result;
use chimera_rpc_protocol::types::RpcUnitMutationOutcome;
use tauri::State;

#[chimera_rpc::rpc(privacy, expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn accept_usage_notice(
    client: State<'_, ChimeraClient>,
    revision: NoticeRevision,
    language: I18nLanguage,
) -> Result<RpcUnitMutationOutcome> {
    Ok(client.accept_usage_notice(revision, language).await?.into())
}
