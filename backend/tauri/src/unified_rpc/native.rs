//! Native wrappers and desktop binding over the shared audited registry.

use std::{collections::HashMap, sync::Arc};

use chimera_rpc_protocol::{
    ResponseVisibility, RpcDescribeResponse, RpcError, RpcTarget, RpcValue,
};
use serde_json::Value;
use tauri::Manager as _;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use chimera_rpc::{
    audit::RpcTransport,
    registry::{RpcCaller, RpcFuture, SetupError, UnifiedRpc},
};

pub type TauriRpcHandler = fn(
    tauri::AppHandle,
    tauri::Window,
    tauri::Webview,
    ResponseVisibility,
    Value,
) -> Result<RpcFuture, RpcError>;

pub struct TauriCommandEntry {
    pub name: &'static str,
    pub handler: TauriRpcHandler,
}

inventory::collect!(TauriCommandEntry);

/// Native handler inventory is separate from the neutral registry and HTTP routes.
#[derive(Clone)]
pub struct DesktopRpc {
    rpc: UnifiedRpc,
    handlers: Arc<HashMap<&'static str, TauriRpcHandler>>,
    pub(super) tasks: TaskTracker,
    pub(super) shutdown: CancellationToken,
}

pub(super) fn register_native_commands(
    entries: impl IntoIterator<Item = &'static TauriCommandEntry>,
) -> Result<Arc<HashMap<&'static str, TauriRpcHandler>>, SetupError> {
    let mut handlers = HashMap::new();
    for entry in entries {
        if handlers.insert(entry.name, entry.handler).is_some() {
            return Err(SetupError::RegisterCommand { name: entry.name });
        }
    }
    Ok(Arc::new(handlers))
}

#[cfg(test)]
/// Return the names of all native Tauri wrappers linked into this desktop binary.
pub(crate) fn linked_command_names() -> impl Iterator<Item = &'static str> {
    inventory::iter::<TauriCommandEntry>
        .into_iter()
        .map(|entry| entry.name)
}

impl DesktopRpc {
    pub fn new(
        mut rpc: UnifiedRpc,
        tasks: TaskTracker,
        shutdown: CancellationToken,
    ) -> Result<Self, SetupError> {
        let handlers = register_native_commands(inventory::iter::<TauriCommandEntry>)?;
        rpc.mark_native_linked(handlers.keys().copied());
        Ok(Self {
            rpc,
            tasks,
            shutdown,
            handlers,
        })
    }

    /// What `rpc_describe` answers the window labelled `window`.
    #[must_use]
    pub(crate) fn describe(&self, window: &str) -> RpcDescribeResponse {
        self.rpc
            .describe(RpcTarget::Desktop, RpcCaller::desktop(window).auth())
    }

    pub(super) fn icon_dependencies(&self) -> Arc<chimera_rpc::registry::RpcDependencies> {
        self.rpc.dependencies()
    }

    pub(crate) fn rpc(&self) -> &UnifiedRpc {
        &self.rpc
    }

    pub(super) async fn call(
        &self,
        app: tauri::AppHandle,
        window: tauri::Window,
        webview: tauri::Webview,
        method: &str,
        params: Value,
    ) -> Result<Value, RpcError> {
        let caller = RpcCaller::desktop(window.label());
        if let Some(handler) = self.handlers.get(method) {
            return self
                .rpc
                .call_native(method, caller, |visibility| {
                    authorize_native_command(&webview, method)?;
                    handler(app, window, webview, visibility, params)
                })
                .await;
        }
        self.rpc
            .call(RpcTransport::TauriIpc, method, caller, params)
            .await
    }
}

fn authorize_native_command(webview: &tauri::Webview, method: &str) -> Result<(), RpcError> {
    // Keep the caller's original Tauri plugin ACL (including
    // the origin and webview) when crossing the native bridge.
    if let Some((plugin, command)) = plugin_command(method) {
        if !matches!(
            webview.resolve_command_scope::<Value>(plugin, command),
            Ok(Some(_))
        ) {
            return Err(RpcError::forbidden(
                "native operation unavailable in this window",
            ));
        }
    } else if !is_application_command(method) {
        return Err(RpcError::unsupported(method));
    }
    Ok(())
}

// These operations use application APIs directly. Keep unknown native
// entries closed until their plugin or application boundary is explicit.
fn is_application_command(method: &str) -> bool {
    matches!(
        method,
        "set_tray_icon"
            | "set_widget_icon"
            | "install_cli"
            | "set_cli_user_path"
            | "get_cli_integration"
            | "install_agent_skill"
            | "open_app_config_dir"
            | "open_app_data_dir"
            | "get_core_version"
            | "open_core_dir"
            | "open_logs_dir"
            | "open_that"
            | "open_web_url"
            | "view_profile"
            | "open_profile"
            | "set_profile_file_opener"
            | "create_debug_tray_menu_window"
            | "create_editor_window"
            | "accept_usage_notice"
            | "get_detached_sections"
            | "open_section_window"
            | "open_section_in_main_window"
            | "open_candidate_config_window"
            | "create_main_window"
            | "create_legacy_window"
            | "quit_application"
            | "report_window_ready"
            | "restart_application"
            | "save_window_size_state"
    )
}

fn plugin_command(method: &str) -> Option<(&'static str, &'static str)> {
    match method {
        "ask_native_dialog" | "show_native_message_dialog" => Some(("dialog", "message")),
        "open_native_file_dialog" | "open_native_folder_dialog" => Some(("dialog", "open")),
        "collect_logs" => Some(("dialog", "save")),
        "read_clipboard_text" => Some(("clipboard-manager", "read_text")),
        "copy_clash_env" | "write_clipboard_text" => Some(("clipboard-manager", "write_text")),
        "show_native_notification" => Some(("notification", "notify")),
        _ => None,
    }
}

// Transport entrypoint for shared RPC and migrated native operations.
#[tauri::command]
#[specta::specta]
pub async fn call_rpc(
    app: tauri::AppHandle,
    window: tauri::Window,
    webview: tauri::Webview,
    method: String,
    params: RpcValue,
) -> Result<RpcValue, RpcError> {
    #[cfg(mobile)]
    ensure_mobile_rpc(&app).map_err(|_| RpcError::unsupported(&method))?;
    let rpc = app
        .try_state::<DesktopRpc>()
        .ok_or_else(|| RpcError::new("unsupported", "RPC registry unavailable"))?;
    rpc.call(app.clone(), window, webview, &method, params.0)
        .await
        .map(RpcValue)
}

// Mobile has no remote listeners. The icon protocol can arrive before the
// first typed command. Bind both entries to the same lazy client registry.
#[cfg(mobile)]
pub(super) fn ensure_mobile_rpc(app: &tauri::AppHandle) -> anyhow::Result<()> {
    if app.try_state::<DesktopRpc>().is_none() {
        let client = app
            .try_state::<crate::client::ChimeraClient>()
            .ok_or_else(|| anyhow::anyhow!("client not installed"))?;
        let desktop = DesktopRpc::new(
            client.rpc()?.clone(),
            client.tasks().clone(),
            client.shutdown().clone(),
        )?;
        app.manage(desktop);
    }
    Ok(())
}
