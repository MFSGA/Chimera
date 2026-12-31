//! The system service: its status, installation and mode.
use crate::error::Result;
use crate::{ports::ServiceInstallPrompt, registry::RpcState};
use chimera_core::client::ChimeraClient;
use chimera_paths::PathResolver;
use chimera_runtime_values::observation::ServiceStatusSummary;

#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub fn get_service_status_summary(
    client: RpcState<'_, ChimeraClient>,
) -> Result<ServiceStatusSummary> {
    Ok(ServiceStatusSummary::from(&client.service_status()))
}

#[chimera_rpc::rpc(query, expose = [http], sensitive)]
#[specta::specta]
pub async fn status_service(
    client: RpcState<'_, ChimeraClient>,
) -> Result<chimera_runtime_values::core_status::ServiceHostStatus> {
    Ok(client.service_status())
}

/// Format the install command for the current host without executing it.
#[chimera_rpc::rpc(query, expose = [http], sensitive)]
#[specta::specta]
pub async fn get_service_install_prompt(
    prompt: RpcState<'_, dyn ServiceInstallPrompt>,
    paths: RpcState<'_, PathResolver>,
) -> Result<String> {
    Ok(prompt.service_install_prompt(paths).await?)
}
