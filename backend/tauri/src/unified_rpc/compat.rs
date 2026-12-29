//! Typed desktop entry points for existing views and the E2E harness.
//! Remove a forwarder when the last direct caller uses call_rpc. Tauri
//! still supplies all three caller arguments, never the request body.

use crate::{
    ipc::{IpcError, Result, system::os::FileDialogFilter},
    window::kinds::EditorWindowType,
};

macro_rules! forward {
    ($(#[$meta:meta])* $name:ident ($($field:ident : $ty:ty => $key:literal),*) -> $result:ty) => {
        $(#[$meta])*
        #[tauri::command]
        #[specta::specta]
        pub async fn $name(
            app_handle: tauri::AppHandle,
            window: tauri::Window,
            webview: tauri::Webview,
            $($field: $ty),*
        ) -> Result<$result> {
            let answer = super::native::call_rpc(
                app_handle, window, webview, stringify!($name).into(),
                chimera_rpc_protocol::RpcValue(serde_json::json!({ $($key: $field),* })),
            ).await.map_err(|error| IpcError::Custom(error.message))?;
            serde_json::from_value(answer.0).map_err(|error| IpcError::Custom(error.to_string()))
        }
    };
}

forward!(open_native_file_dialog(title: Option<String> => "title", filters: Vec<FileDialogFilter> => "filters") -> Option<String>);
forward!(create_editor_window(window_type: EditorWindowType => "windowType", uid: Option<String> => "uid") -> ());
forward!(create_main_window() -> ());
forward!(create_legacy_window() -> ());
forward!(quit_application() -> ());
forward!(
    /// The invoking webview can only report its own readiness.
    report_window_ready() -> ()
);
forward!(restart_application() -> ());
forward!(save_window_size_state(label: String => "label") -> ());
