//! OS integration: files, dialogs, the clipboard, notifications and shell actions.

use crate::{error::Result, ports::HostEnvironment, registry::RpcState};

#[chimera_rpc::rpc(query, expose = [http])]
#[specta::specta]
pub fn is_appimage(environment: RpcState<'_, HostEnvironment>) -> Result<bool> {
    Ok(environment.is_appimage)
}
