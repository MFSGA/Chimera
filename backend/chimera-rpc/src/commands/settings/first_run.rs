//! First-run notice status for the desktop and remote settings views.

use chimera_core::client::{ChimeraClient, first_run::FirstRunStatus};

use crate::registry::RpcState;

#[chimera_rpc::rpc(query)]
#[specta::specta]
pub fn get_first_run_status(client: RpcState<'_, ChimeraClient>) -> FirstRunStatus {
    client.first_run_status()
}
