//! Typed desktop entry points for existing views and the E2E harness.
//! Remove a forwarder when the last direct caller uses call_rpc. Tauri
//! still supplies all three caller arguments, never the request body.

use std::path::PathBuf;

use chimera_rpc_protocol::values::TrayIcon;

use crate::{
    adapters::cli_install::{AgentSkillInstallation, CliInstallation, CliIntegration, SkillAgent},
    ipc::{IpcError, Result, system::os::FileDialogFilter},
    utils::proxy_env::CopyEnvOption,
    window::kinds::EditorWindowType,
};

macro_rules! forward {
    (@method $name:ident) => { stringify!($name) };
    (@method $name:ident $method:literal) => { $method };
    ($(#[$meta:meta])* $name:ident $(as $method:literal)? ($($field:ident : $ty:ty => $key:literal),*) -> $result:ty) => {
        $(#[$meta])*
        #[tauri::command($(rename = $method)?)]
        #[specta::specta]
        pub async fn $name(
            app_handle: tauri::AppHandle,
            window: tauri::Window,
            webview: tauri::Webview,
            $($field: $ty),*
        ) -> Result<$result> {
            let answer = super::native::call_rpc(
                app_handle, window, webview, forward!(@method $name $($method)?).into(),
                chimera_rpc_protocol::RpcValue(serde_json::json!({ $($key: $field),* })),
            ).await.map_err(|error| IpcError::Custom(error.message))?;
            serde_json::from_value(answer.0).map_err(|error| IpcError::Custom(error.to_string()))
        }
    };
}

forward!(is_tray_icon_set(mode: TrayIcon => "mode") -> bool);
forward!(is_widget_icon_set(mode: TrayIcon => "mode") -> bool);
forward!(set_tray_icon(mode: TrayIcon => "mode", path: Option<PathBuf> => "path") -> ());
forward!(set_widget_icon(mode: TrayIcon => "mode", path: Option<PathBuf> => "path") -> ());
forward!(set_tray_icon_from_bytes(mode: TrayIcon => "mode", bytes_base64: String => "bytesBase64") -> ());
forward!(set_widget_icon_from_bytes(mode: TrayIcon => "mode", bytes_base64: String => "bytesBase64") -> ());
forward!(collect_logs() -> ());
forward!(copy_clash_env(env_type: CopyEnvOption => "envType") -> ());
forward!(
    /// Links the bundled command-line tool onto the current user’s PATH.
    install_cli() -> CliInstallation
);
forward!(
    /// Adds or removes only the bundled CLI's directory in the current Windows user's PATH.
    set_cli_user_path(enabled: bool => "enabled") -> ()
);
forward!(
    /// Reports the bundled command-line tool and the agent skill on this computer.
    get_cli_integration() -> CliIntegration
);
forward!(
    /// Links or copies the bundled agent skill into one agent's folder.
    install_agent_skill(agent: SkillAgent => "agent", force: bool => "force") -> AgentSkillInstallation
);
forward!(open_native_file_dialog(title: Option<String> => "title", filters: Vec<FileDialogFilter> => "filters") -> Option<String>);

// Native compatibility invocations must go through call_rpc even when the schema
// comes directly from the window command. Keep wire names independent of Rust aliases.
forward!(direct_create_editor_window as "create_editor_window"(window_type: EditorWindowType => "windowType", uid: Option<String> => "uid") -> ());
forward!(direct_create_main_window as "create_main_window"() -> ());
forward!(direct_create_legacy_window as "create_legacy_window"() -> ());
forward!(direct_quit_application as "quit_application"() -> ());
forward!(direct_report_window_ready as "report_window_ready"() -> ());
forward!(direct_restart_application as "restart_application"() -> ());
forward!(direct_save_window_size_state as "save_window_size_state"(label: String => "label") -> ());
