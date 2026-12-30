//! The system service: its status, installation and mode.
use crate::{ports::ServiceInstallPrompt, registry::RpcState};
use anyhow::Result;
use chimera_core::client::ChimeraClient;
use chimera_paths::PathResolver;
use chimera_runtime_values::observation::ServiceStatusSummary;

#[chimera_rpc::rpc(query, expose = [http])]
pub fn get_service_status_summary(
    client: RpcState<'_, ChimeraClient>,
) -> Result<ServiceStatusSummary> {
    Ok(ServiceStatusSummary::from(&client.service_status()))
}

#[chimera_rpc::rpc(query, expose = [http], sensitive)]
pub async fn status_service(
    client: RpcState<'_, ChimeraClient>,
) -> anyhow::Result<chimera_runtime_values::core_status::ServiceHostStatus> {
    Ok(client.service_status())
}

/// Format the install command for the current host without executing it.
#[chimera_rpc::rpc(query, expose = [http], sensitive)]
pub async fn get_service_install_prompt(
    prompt: RpcState<'_, dyn ServiceInstallPrompt>,
    paths: RpcState<'_, PathResolver>,
) -> Result<String> {
    prompt.service_install_prompt(paths).await
}
