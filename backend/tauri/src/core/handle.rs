use super::tray::Tray;
use crate::log_err;
use anyhow::{Result, bail};
use once_cell::sync::OnceCell;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub use crate::client::event_sink::StateChanged;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Wry};

#[derive(Debug, Default, Clone)]
pub struct Handle {
    pub app_handle: Arc<Mutex<Option<AppHandle>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Message {
    SetConfig(Result<(), String>),
}

// todo
const NOTIFY_MESSAGE_URI: &str = "nyanpasu://notice-message";

impl Handle {
    pub fn global() -> &'static Handle {
        static HANDLE: OnceCell<Handle> = OnceCell::new();

        HANDLE.get_or_init(|| Handle {
            app_handle: Arc::new(Mutex::new(None)),
        })
    }

    pub fn init(&self, app_handle: AppHandle) {
        *self.app_handle.lock() = Some(app_handle);
    }

    pub fn app_handle() -> Option<AppHandle> {
        Self::global().app_handle.lock().clone()
    }

    pub fn get_window(&self) -> Option<WebviewWindow<Wry>> {
        self.app_handle
            .lock()
            .as_ref()
            .and_then(|a| a.get_webview_window("main"))
    }

    pub fn notice_message(message: &Message) {
        log_err!(Self::emit(NOTIFY_MESSAGE_URI, message.clone()));
    }

    pub fn refresh_clash() {
        log_err!(Self::emit_state_changed(StateChanged::ClashConfig));
    }

    pub fn refresh_runtime_transform_diagnostics() {
        log_err!(Self::emit_state_changed(
            StateChanged::RuntimeTransformDiagnostics
        ));
    }

    pub fn refresh_verge() {
        log_err!(Self::emit_state_changed(StateChanged::NyanpasuConfig));
    }

    pub fn refresh_profiles() {
        log_err!(Self::emit_state_changed(StateChanged::Profiles {
            files: Vec::new()
        }));
    }

    pub fn mutate_proxies() {
        log_err!(Self::emit_state_changed(StateChanged::Proxies));
    }

    pub fn update_systray() -> Result<()> {
        Handle::emit("update_systray", ())?;
        Ok(())
    }

    pub fn update_systray_part() -> Result<()> {
        let app_handle = Self::global().app_handle.lock();
        if app_handle.is_none() {
            bail!("update_systray unhandled error");
        }
        Tray::update_part(app_handle.as_ref().unwrap())?;
        Ok(())
    }

    pub fn emit_state_changed(state: StateChanged) -> Result<()> {
        let app = Self::app_handle().ok_or_else(|| anyhow::anyhow!("app_handle is not exist"))?;
        app.try_state::<chimera_rpc::events::EventBus>()
            .ok_or_else(|| anyhow::anyhow!("event bus is not ready"))?
            .publish_serialized(chimera_rpc_protocol::EventName::StateChanged, &state)?;
        Ok(())
    }

    pub fn emit<S: Serialize + Clone>(event: &str, payload: S) -> Result<()> {
        let app_handle = Self::global().app_handle.lock();
        if app_handle.is_none() {
            bail!("app_handle is not exist");
        }

        app_handle.as_ref().unwrap().emit(event, payload)?;
        Ok(())
    }
}
