//! The runtime configuration the profiles produce.

use chimera_core::client::ChimeraClient;
use chimera_profile_transform::PostProcessingOutput;
use chimera_runtime_values::candidate::CandidateSnapshotId;

use crate::registry::RpcState;
use anyhow::Result;

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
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
pub async fn get_runtime_config(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Option<serde_json::Value>> {
    Ok(client.runtime_config().await?)
}

#[chimera_rpc::rpc(query, expose = [http])]
pub async fn get_runtime_exists(client: RpcState<'_, ChimeraClient>) -> Result<Vec<String>> {
    Ok(client
        .promoted_runtime()
        .await
        .as_ref()
        .map(|state| state.exists_keys.clone())
        .unwrap_or_default())
}

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
pub async fn get_runtime_yaml(client: RpcState<'_, ChimeraClient>) -> Result<String> {
    Ok(client.runtime_yaml().await?)
}

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
pub async fn inspect_applied_runtime(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Option<chimera_core::client::runtime_inspection::RuntimeInspection>> {
    Ok(client.inspect_applied_runtime().await)
}

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
pub async fn inspect_runtime(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Option<chimera_core::client::runtime_inspection::RuntimeInspection>> {
    Ok(client.inspect_runtime().await)
}

#[chimera_rpc::rpc(query, sensitive, expose = [http])]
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
pub async fn inspect_candidate_runtime(
    client: RpcState<'_, ChimeraClient>,
    snapshot_id: CandidateSnapshotId,
) -> Result<chimera_core::client::runtime_inspection::CandidateInspection> {
    Ok(client.inspect_candidate_runtime(&snapshot_id).await?)
}

/// One node of a kept candidate; desktop only, like the candidate itself.
#[chimera_rpc::rpc(query, expose = [], sensitive)]
pub async fn inspect_candidate_node(
    client: RpcState<'_, ChimeraClient>,
    snapshot_id: CandidateSnapshotId,
    node_id: u32,
) -> Result<chimera_core::client::runtime_inspection::RuntimeInspectionContent> {
    Ok(client.inspect_candidate_node(&snapshot_id, node_id).await?)
}

#[cfg(test)]
mod tests {
    use crate::permission::Authority;
    use chimera_config::application::{Access, Permission, Permissions, Resource};
    use chimera_rpc_protocol::{CommandEffect, RpcTarget, permission::RESOURCES};

    #[test]
    fn a_kept_candidate_is_sensitive_and_only_admitted_on_desktop() {
        let authority = Authority::new(&[]);
        let read = Permissions::NONE.with(Resource::Profile, Access::Read);
        for name in ["inspect_candidate_node", "inspect_candidate_runtime"] {
            let resource = RESOURCES.iter().find(|item| item.name == name).unwrap();
            assert_eq!(resource.namespace, "profile.runtime");
            assert_eq!(resource.effect, CommandEffect::Query);
            assert_eq!(
                resource.permission,
                Permission::new(Resource::Profile, Access::Read)
            );
            assert!(resource.sensitive);
            assert_eq!(resource.targets, &[RpcTarget::Desktop]);
            authority
                .admit(resource, RpcTarget::Desktop, Some(&read))
                .unwrap();
            assert!(
                authority
                    .admit(resource, RpcTarget::Desktop, Some(&Permissions::NONE))
                    .is_err()
            );
            assert!(authority.admit(resource, RpcTarget::Desktop, None).is_err());
            for target in [RpcTarget::Http, RpcTarget::Local] {
                assert!(!authority.visible(resource, target, &read));
                assert!(authority.admit(resource, target, Some(&read)).is_err());
            }
        }
    }
}
