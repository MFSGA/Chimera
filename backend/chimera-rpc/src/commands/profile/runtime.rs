//! The runtime configuration the profiles produce.

use chimera_core::client::ChimeraClient;
use chimera_profile_transform::PostProcessingOutput;
use chimera_runtime_values::candidate::CandidateSnapshotId;

use crate::{error::Result, registry::RpcState};

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
#[specta::specta]
pub async fn get_postprocessing_output(
    client: RpcState<'_, ChimeraClient>,
) -> Result<PostProcessingOutput> {
    Ok(client
        .promoted_runtime()
        .await
        .as_ref()
        .map(|state| state.postprocessing_output.clone())
        .unwrap_or_default())
}

/// get the runtime config
#[chimera_rpc::rpc(query, sensitive, expose = [http])]
#[specta::specta]
// TODO: specta 2.0.0-rc.25 cannot export recursive inline types (serde_json::Value). Wrapped in
// Any<> to avoid infinite type expansion. Replace with a typed ClashConfig struct if desired.
pub async fn get_runtime_config(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Option<specta_typescript::Any<serde_json::Value>>> {
    Ok(client
        .runtime_config()
        .await?
        .map(|config| serde_json::from_value(config).expect("a JSON value deserializes as itself")))
}

#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn get_runtime_exists(client: RpcState<'_, ChimeraClient>) -> Result<Vec<String>> {
    Ok(client
        .promoted_runtime()
        .await
        .as_ref()
        .map(|state| state.exists_keys.clone())
        .unwrap_or_default())
}

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
#[specta::specta]
pub async fn get_runtime_yaml(client: RpcState<'_, ChimeraClient>) -> Result<String> {
    Ok(client.runtime_yaml().await?)
}

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
#[specta::specta]
pub async fn inspect_applied_runtime(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Option<chimera_core::client::runtime_inspection::RuntimeInspection>> {
    Ok(client.inspect_applied_runtime().await)
}

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
#[specta::specta]
pub async fn inspect_runtime(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Option<chimera_core::client::runtime_inspection::RuntimeInspection>> {
    Ok(client.inspect_runtime().await)
}

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
#[specta::specta]
pub async fn inspect_runtime_node(
    client: RpcState<'_, ChimeraClient>,
    snapshot_id: String,
    node_id: u32,
) -> Result<chimera_core::client::runtime_inspection::RuntimeInspectionContent> {
    Ok(client.inspect_runtime_node(&snapshot_id, node_id).await?)
}

/// A candidate kept after a failed configuration change in this session. It
/// holds content that was never committed and unredacted step logs, so only
/// the desktop reaches it.
#[chimera_rpc::rpc(query, expose = [], sensitive)]
#[specta::specta]
pub async fn inspect_candidate_runtime(
    client: RpcState<'_, ChimeraClient>,
    snapshot_id: CandidateSnapshotId,
) -> Result<chimera_core::client::runtime_inspection::CandidateInspection> {
    Ok(client.inspect_candidate_runtime(&snapshot_id).await?)
}

/// One node of a kept candidate; desktop only, like the candidate itself.
#[chimera_rpc::rpc(query, expose = [], sensitive)]
#[specta::specta]
pub async fn inspect_candidate_node(
    client: RpcState<'_, ChimeraClient>,
    snapshot_id: CandidateSnapshotId,
    node_id: u32,
) -> Result<chimera_core::client::runtime_inspection::RuntimeInspectionContent> {
    Ok(client.inspect_candidate_node(&snapshot_id, node_id).await?)
}
