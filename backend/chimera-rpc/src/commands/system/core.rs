//! The core: its status, version, lifecycle, updates and directory.
use crate::{error::Result, registry::RpcState};
use chimera_config::{application::ClashCore, clash::features::ConfigFeatures};
use chimera_core::client::{
    ChimeraClient,
    agent_skills::{CoreAgentSkill, CoreAgentSkillSummary},
};
use chimera_runtime_values::{core_status::CoreStatusInfo, observation::CoreStatusSummary};

#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn get_config_features(client: RpcState<'_, ChimeraClient>) -> Result<ConfigFeatures> {
    Ok(client.config_features())
}

#[chimera_rpc::rpc(query, expose = [http, local])]
#[specta::specta]
pub async fn get_core_status_summary(
    client: RpcState<'_, ChimeraClient>,
) -> Result<CoreStatusSummary> {
    let status = client
        .routed_core_status()
        .ok_or_else(|| anyhow::anyhow!("CoreActor is not connected"))?;
    Ok(CoreStatusSummary::from(&CoreStatusInfo::from(status)))
}

#[chimera_rpc::rpc(expose = [http, local], query)]
#[specta::specta]
pub async fn clash_api_get_version(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_core::clash::api::ClashVersion> {
    Ok(client.clash_version().await?)
}

#[chimera_rpc::rpc(operation = chimera_rpc_protocol::operations::GetCoreStatus, query, sensitive, expose = [http, local])]
#[specta::specta]
pub async fn get_core_status(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_runtime_values::core_status::CoreStatusInfo> {
    Ok(client
        .routed_core_status()
        .ok_or_else(|| anyhow::anyhow!("CoreActor is not connected"))?
        .into())
}

/// The agent skills a core ships. Their folders are on the host that runs
/// Chimera, which is also where an agent driving the core has to run.
#[chimera_rpc::rpc(query, expose = [http], sensitive)]
#[specta::specta]
pub async fn get_core_agent_skills(
    client: RpcState<'_, ChimeraClient>,
    core_type: ClashCore,
) -> Result<Vec<CoreAgentSkill>> {
    Ok(client.core_agent_skills(core_type).await)
}

/// Safe agent skill names and availability without local filesystem directories.
/// The full skills (including `dir`) are returned by [`get_core_agent_skills`].
#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn get_core_agent_skills_summary(
    client: RpcState<'_, ChimeraClient>,
    core_type: ClashCore,
) -> Result<Vec<CoreAgentSkillSummary>> {
    Ok(client.core_agent_skills_summary(core_type).await)
}

#[chimera_rpc::rpc(query, expose = [http], sensitive)]
#[specta::specta]
pub fn get_core_dir(
    resolver: RpcState<'_, dyn crate::ports::CoreDirectoryResolver>,
) -> Result<String> {
    Ok(resolver.core_directory()?)
}

/// restart the sidecar
#[chimera_rpc::rpc(optional_capabilities(elevation, os_integration, presentation))]
#[specta::specta]
pub async fn restart_sidecar(client: RpcState<'_, ChimeraClient>) -> Result {
    client.reconcile_core().await?;
    Ok(())
}

/// Explicitly stops the proxy core and persists the stopped intent across restarts.
/// Local administration only; never exposed over HTTP.
#[chimera_rpc::rpc(expose = [local])]
#[specta::specta]
pub async fn stop_core(client: RpcState<'_, ChimeraClient>) -> Result {
    client.stop_core().await?;
    Ok(())
}

use chimera_core::client::core_catalog::{CoreSlot, CoreSlotSummary};
#[chimera_rpc::rpc(query, expose = [], sensitive)]
#[specta::specta]
pub async fn list_core_slots(client: RpcState<'_, ChimeraClient>) -> Result<Vec<CoreSlot>> {
    Ok(client.list_core_slots().await?)
}

#[chimera_rpc::rpc(query, expose = [])]
#[specta::specta]
pub async fn list_core_slots_summary(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Vec<CoreSlotSummary>> {
    Ok(client
        .list_core_slots()
        .await?
        .into_iter()
        .map(|slot| slot.summary)
        .collect())
}

use chimera_core::client::core_catalog::{CatalogSlot, CatalogSlotSummary};
use chimera_updater::UpdaterProgressSummary;
#[chimera_rpc::rpc(expose = [])]
#[specta::specta]
pub async fn refresh_core_catalog(client: RpcState<'_, ChimeraClient>) -> Result<()> {
    client.refresh_core_catalog().await?;
    Ok(())
}
#[chimera_rpc::rpc(query, expose = [http], sensitive)]
#[specta::specta]
pub async fn inspect_core_catalog(client: RpcState<'_, ChimeraClient>) -> Result<Vec<CatalogSlot>> {
    Ok(client.inspect_core_catalog().await?)
}
#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn inspect_core_catalog_summary(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Vec<CatalogSlotSummary>> {
    Ok(client
        .inspect_core_catalog()
        .await?
        .into_iter()
        .map(|slot| slot.summary)
        .collect())
}
#[chimera_rpc::rpc(query, expose = [http], sensitive)]
#[specta::specta]
pub async fn inspect_updater(
    client: RpcState<'_, ChimeraClient>,
    updater_id: usize,
) -> Result<chimera_updater::UpdaterSummary> {
    Ok(client.inspect_updater(updater_id).await?)
}
#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub async fn inspect_updater_summary(
    client: RpcState<'_, ChimeraClient>,
    updater_id: usize,
) -> Result<UpdaterProgressSummary> {
    Ok(UpdaterProgressSummary::from(
        &client.inspect_updater(updater_id).await?,
    ))
}
