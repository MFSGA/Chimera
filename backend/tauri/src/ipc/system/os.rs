//! The desktop-only `system.os` commands. The shared ones are in
//! `chimera_rpc::commands::system::os`.

use std::result::Result as StdResult;

use anyhow::anyhow;
use chimera_config::{
    application::{ChimeraAppConfigPatch, ProfileFileOpener, WindowType},
    profile::ProfileId,
};
use chimera_core::client::ChimeraClient;
use chimera_paths::PathResolver;
use chimera_rpc_protocol::types::RpcUnitMutationOutcome;
use log::debug;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State, Webview};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::{
    DialogExt, FileDialogBuilder, MessageDialogButtons as TauriDialogButtons,
    MessageDialogKind as TauriDialogKind, MessageDialogResult as TauriDialogResult,
};
use tauri_plugin_notification::NotificationExt;

use crate::{
    adapters::cli_install::{
        self, AgentSkillInstallation, CliInstallation, CliIntegration, SkillAgent,
    },
    client::ChimeraClient as DesktopClient,
    desktop::first_run::window_label,
    ipc::{Result, ensure_viewable_profile_file, native_shell_action},
    utils::{help, proxy_env, proxy_env::CopyEnvOption},
};

/// Emitted to the frontend after a `chimera` custom-scheme deep
/// link joins [`PendingDeepLinks`]. It carries no URL: it only asks a listening
/// frontend to take the queue through [`get_pending_deep_links`].
///
/// Event name: `scheme-request-received-event` (derived by `tauri_specta`).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
pub struct SchemeRequestReceivedEvent;

#[derive(Clone, Debug, serde::Serialize, specta::Type, PartialEq, Eq)]
pub struct PendingDeepLinkEntry {
    pub id: u32,
    pub url: String,
}

#[derive(Default)]
struct PendingDeepLinkState {
    next_id: u32,
    entries: std::collections::VecDeque<PendingDeepLinkEntry>,
}

/// Preserve independent claims across Main and Legacy. Until each entry is
/// claimed it must survive a listener reload or an open import dialog.
#[derive(Default)]
pub struct PendingDeepLinks(std::sync::Mutex<PendingDeepLinkState>);

impl PendingDeepLinks {
    pub fn push(&self, url: String) {
        self.store(url);
    }

    fn store(&self, url: String) -> PendingDeepLinkEntry {
        let mut pending = self.0.lock().unwrap();
        pending.next_id = pending.next_id.wrapping_add(1).max(1);
        let entry = PendingDeepLinkEntry {
            id: pending.next_id,
            url,
        };
        pending.entries.push_back(entry.clone());
        entry
    }

    pub(crate) fn has_pending(&self) -> bool {
        !self.0.lock().unwrap().entries.is_empty()
    }

    // A hidden UI can remain mounted after switching to the other one.
    // Check the native caller on both the initial read and every later claim.
    fn for_window(&self, caller: &str, selected: WindowType) -> Option<&Self> {
        (caller == window_label(selected)).then_some(self)
    }

    fn list_all(&self) -> Vec<PendingDeepLinkEntry> {
        self.0.lock().unwrap().entries.iter().cloned().collect()
    }

    fn claim(&self, id: u32) -> bool {
        let mut pending = self.0.lock().unwrap();
        let Some(index) = pending.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        pending.entries.remove(index);
        true
    }
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum NativeDialogKind {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NativeDialogButtons {
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
    OkCustom {
        ok: String,
    },
    OkCancelCustom {
        ok: String,
        cancel: String,
    },
    YesNoCancelCustom {
        yes: String,
        no: String,
        cancel: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileDialogFilter {
    pub name: String,
    pub extensions: Vec<String>,
}

#[chimera_rpc::rpc(capabilities(dialog), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn ask_native_dialog(
    app_handle: AppHandle,
    message: String,
    title: Option<String>,
    kind: NativeDialogKind,
) -> Result<bool> {
    let kind = match kind {
        NativeDialogKind::Info => TauriDialogKind::Info,
        NativeDialogKind::Warning => TauriDialogKind::Warning,
        NativeDialogKind::Error => TauriDialogKind::Error,
    };
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let mut dialog = app_handle
        .dialog()
        .message(message)
        .kind(kind)
        .buttons(TauriDialogButtons::YesNo);
    if let Some(title) = title {
        dialog = dialog.title(title);
    }
    dialog.show(move |confirmed| {
        let _ = sender.send(confirmed);
    });
    receiver
        .await
        .map_err(|error| error.to_string())
        .map_err(Into::into)
}

#[tauri::command]
#[specta::specta]
pub async fn collect_logs(
    app_handle: AppHandle,
    paths: State<'_, PathResolver>,
    client: State<'_, DesktopClient>,
) -> Result {
    let archive =
        chimera_rpc::commands::archive::logs_archive((*paths).clone(), (**client).clone()).await?;
    let now = jiff::ZonedDateTime::now().strftime("%Y-%m-%d");
    let fname = format!("{now}-log");
    let builder = FileDialogBuilder::new(app_handle.dialog().clone());
    builder
        .add_filter("archive files", &["zip"])
        .set_file_name(&fname)
        .set_title("Save log archive")
        .save_file(move |file_path| match file_path {
            Some(path) if path.as_path().is_some() => {
                debug!("{path:#?}");
                match std::fs::copy(&archive, path.as_path().unwrap()) {
                    Ok(_) => (),
                    Err(err) => {
                        log::error!(target: "app", "{err:?}");
                    }
                }
            }
            _ => (),
        });
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn copy_clash_env(
    app_handle: AppHandle,
    client: State<'_, DesktopClient>,
    window: tauri::Window,
    env_type: CopyEnvOption,
) -> Result {
    let port = client.clash_info().port;
    native_shell_action(&client, window.label(), "copy_clash_env", move || {
        app_handle
            .clipboard()
            .write_text(proxy_env::proxy_env_text(port, &env_type))?;
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn flush_system_dns_cache(client: State<'_, DesktopClient>) -> Result {
    client.flush_system_dns_cache().await?;
    Ok(())
}

/// Run native CLI operations under the same desktop-only capability and audit
/// checks as the shell's other filesystem operations. The shell resolves all paths.
async fn call_native_cli<T, F>(
    client: &DesktopClient,
    window: &str,
    method: &'static str,
    run: impl FnOnce(chimera_paths::PathResolver) -> F + Send + 'static,
) -> Result<T>
where
    T: serde::Serialize + serde::de::DeserializeOwned + Send + 'static,
    F: Future<Output = StdResult<T, cli_install::InstallCliError>> + Send + 'static,
{
    use chimera_rpc::{
        error::application_error_for,
        registry::{RpcCaller, RpcCompletion},
    };
    let rpc = client.rpc()?;
    let dependencies = rpc.dependencies();
    let result = rpc
        .call_native(method, RpcCaller::desktop(window), move |visibility| {
            Ok(Box::pin(async move {
                let result = run(dependencies.paths.clone())
                    .await
                    .map_err(anyhow::Error::from)
                    .and_then(|value| Ok(serde_json::to_value(value)?));
                RpcCompletion::unreported(
                    result.map_err(|error| application_error_for(visibility, error)),
                )
            }))
        })
        .await
        .map_err(|error| anyhow!(error.message))?;
    Ok(serde_json::from_value(result).map_err(anyhow::Error::from)?)
}

/// Links the bundled command-line tool onto the current user’s PATH.
#[tauri::command]
#[specta::specta]
pub async fn install_cli(
    client: State<'_, DesktopClient>,
    window: tauri::Window,
) -> Result<CliInstallation> {
    call_native_cli(
        &client,
        window.label(),
        "install_cli",
        move |paths| async move { cli_install::install_cli(&paths).await },
    )
    .await
}

/// Adds or removes only the bundled CLI's directory in the current Windows user's PATH.
#[tauri::command]
#[specta::specta]
pub async fn set_cli_user_path(
    client: State<'_, DesktopClient>,
    window: tauri::Window,
    enabled: bool,
) -> Result<()> {
    call_native_cli(
        &client,
        window.label(),
        "set_cli_user_path",
        move |paths| async move { cli_install::set_cli_user_path(&paths, enabled).await },
    )
    .await
}

/// Reports the bundled command-line tool and the agent skill on this computer.
#[tauri::command]
#[specta::specta]
pub async fn get_cli_integration(
    client: State<'_, DesktopClient>,
    window: tauri::Window,
) -> Result<CliIntegration> {
    call_native_cli(
        &client,
        window.label(),
        "get_cli_integration",
        move |paths| async move { cli_install::cli_integration(&paths).await },
    )
    .await
}

/// Links or copies the bundled agent skill into one agent's folder.
#[tauri::command]
#[specta::specta]
pub async fn install_agent_skill(
    client: State<'_, DesktopClient>,
    window: tauri::Window,
    agent: SkillAgent,
    force: bool,
) -> Result<AgentSkillInstallation> {
    call_native_cli(
        &client,
        window.label(),
        "install_agent_skill",
        move |paths| async move { cli_install::install_agent_skill(&paths, agent, force).await },
    )
    .await
}

#[chimera_rpc::rpc(capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
pub fn open_app_config_dir(paths: State<'_, PathResolver>) -> Result<()> {
    (crate::utils::open::that(paths.app_config_dir()))?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
pub fn open_app_data_dir(paths: State<'_, PathResolver>) -> Result<()> {
    (crate::utils::open::that(paths.app_data_dir()))?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
pub fn open_logs_dir(paths: State<'_, PathResolver>) -> Result<()> {
    (crate::utils::open::that(paths.app_logs_dir()))?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(dialog), expose = [])]
#[tauri::command]
#[specta::specta]
async fn open_native_file_dialog(
    app_handle: AppHandle,
    title: Option<String>,
    filters: Vec<FileDialogFilter>,
) -> Result<Option<String>> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let mut dialog = app_handle.dialog().file();
    if let Some(title) = title {
        dialog = dialog.set_title(title);
    }
    for filter in filters {
        let extensions = filter
            .extensions
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        dialog = dialog.add_filter(filter.name, &extensions);
    }
    dialog.pick_file(move |selected| {
        let path = selected
            .and_then(|selected| selected.into_path().ok())
            .map(|path| path.to_string_lossy().into_owned());
        let _ = sender.send(path);
    });
    receiver
        .await
        .map_err(|error| error.to_string())
        .map_err(Into::into)
}

/// Asks the user to pick a folder; `None` when the dialog was dismissed.
#[chimera_rpc::rpc(capabilities(dialog), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn open_native_folder_dialog(
    app_handle: AppHandle,
    title: Option<String>,
) -> Result<Option<String>> {
    #[cfg(mobile)]
    {
        let _ = (app_handle, title);
        Err("Folder selection is unavailable on mobile"
            .to_owned()
            .into())
    }
    #[cfg(desktop)]
    {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        let mut dialog = app_handle.dialog().file();
        if let Some(title) = title {
            dialog = dialog.set_title(title);
        }
        dialog.pick_folder(move |selected| {
            let path = selected
                .and_then(|selected| selected.into_path().ok())
                .map(|path| path.to_string_lossy().into_owned());
            let _ = sender.send(path);
        });
        receiver
            .await
            .map_err(|error| error.to_string())
            .map_err(Into::into)
    }
}

#[chimera_rpc::rpc(capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
pub fn open_that(path: String) -> Result {
    (crate::utils::open::that(path))?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
pub fn open_web_url(url: String) -> Result<()> {
    (crate::utils::open::that(url))?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(clipboard), query, expose = [], sensitive)]
#[tauri::command]
#[specta::specta]
pub async fn read_clipboard_text(app_handle: AppHandle) -> Result<String> {
    Ok(app_handle
        .clipboard()
        .read_text()
        .map_err(|error| error.to_string())?)
}

#[chimera_rpc::rpc(capabilities(dialog), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn show_native_message_dialog(
    app_handle: AppHandle,
    message: String,
    title: Option<String>,
    kind: NativeDialogKind,
    buttons: NativeDialogButtons,
) -> Result<String> {
    let kind = match kind {
        NativeDialogKind::Info => TauriDialogKind::Info,
        NativeDialogKind::Warning => TauriDialogKind::Warning,
        NativeDialogKind::Error => TauriDialogKind::Error,
    };
    let buttons = match buttons {
        NativeDialogButtons::Ok => TauriDialogButtons::Ok,
        NativeDialogButtons::OkCancel => TauriDialogButtons::OkCancel,
        NativeDialogButtons::YesNo => TauriDialogButtons::YesNo,
        NativeDialogButtons::YesNoCancel => TauriDialogButtons::YesNoCancel,
        NativeDialogButtons::OkCustom { ok } => TauriDialogButtons::OkCustom(ok),
        NativeDialogButtons::OkCancelCustom { ok, cancel } => {
            TauriDialogButtons::OkCancelCustom(ok, cancel)
        }
        NativeDialogButtons::YesNoCancelCustom { yes, no, cancel } => {
            TauriDialogButtons::YesNoCancelCustom(yes, no, cancel)
        }
    };
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let mut dialog = app_handle
        .dialog()
        .message(message)
        .kind(kind)
        .buttons(buttons);
    if let Some(title) = title {
        dialog = dialog.title(title);
    }
    dialog.show_with_result(move |result| {
        let result = match result {
            TauriDialogResult::Yes => "Yes".to_owned(),
            TauriDialogResult::No => "No".to_owned(),
            TauriDialogResult::Ok => "Ok".to_owned(),
            TauriDialogResult::Cancel => "Cancel".to_owned(),
            TauriDialogResult::Custom(label) => label,
        };
        let _ = sender.send(result);
    });
    receiver
        .await
        .map_err(|error| error.to_string())
        .map_err(Into::into)
}

#[chimera_rpc::rpc(capabilities(notification), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn show_native_notification(
    app_handle: AppHandle,
    title: String,
    body: Option<String>,
) -> Result {
    let mut notification = app_handle.notification().builder().title(title);
    if let Some(body) = body {
        notification = notification.body(body);
    }
    notification.show().map_err(|error| error.to_string())?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn view_profile(client: State<'_, ChimeraClient>, uid: ProfileId) -> Result {
    let path = client.get_profile_materialized_path(uid.clone()).await?;
    ensure_viewable_profile_file(uid, &path)?;
    help::reveal_in_file_manager(&path)?;
    Ok(())
}

#[chimera_rpc::rpc(capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn open_profile(client: State<'_, ChimeraClient>, uid: ProfileId) -> Result {
    let path = client.get_profile_materialized_path(uid.clone()).await?;
    ensure_viewable_profile_file(uid, &path)?;
    help::open_profile_file(&path, &client.get_app_config()?.profile_file_opener)?;
    Ok(())
}

/// The selected program is a desktop-only, device-local preference.
#[chimera_rpc::rpc(privacy, capabilities(opener), expose = [])]
#[tauri::command]
#[specta::specta]
async fn set_profile_file_opener(
    client: State<'_, ChimeraClient>,
    opener: ProfileFileOpener,
) -> Result<RpcUnitMutationOutcome> {
    help::validate_profile_file_opener(&opener)?;
    Ok(client
        .patch_app_config(ChimeraAppConfigPatch {
            profile_file_opener: Some(opener),
            ..Default::default()
        })
        .await?
        .into())
}

// The old Specta contract has a different degradation type. Project the
// typed outcome before serialization until the legacy receipts converge.
pub mod compat {
    use super::{ChimeraClient, ProfileFileOpener, Result, State};
    use crate::client::MutationOutcome;
    use chimera_rpc_protocol::types::RpcMutationOutcome;

    /// The selected program is a desktop-only, device-local preference.
    #[tauri::command]
    #[specta::specta]
    pub async fn set_profile_file_opener(
        client: State<'_, ChimeraClient>,
        opener: ProfileFileOpener,
    ) -> Result<MutationOutcome<()>> {
        match super::set_profile_file_opener(client, opener).await?.0 {
            RpcMutationOutcome::Full(outcome) => Ok(outcome.into()),
            RpcMutationOutcome::Public(_) => Err("expected a full desktop mutation receipt"
                .to_string()
                .into()),
        }
    }
}

#[tauri::command]
#[specta::specta]
pub async fn get_pending_deep_links(
    webview: Webview,
    client: State<'_, DesktopClient>,
    pending: State<'_, PendingDeepLinks>,
) -> Result<Vec<PendingDeepLinkEntry>> {
    Ok(pending
        .for_window(webview.label(), client.app_config_snapshot().window_type)
        .map(PendingDeepLinks::list_all)
        .unwrap_or_default())
}

#[tauri::command]
#[specta::specta]
pub async fn claim_pending_deep_link(
    webview: Webview,
    client: State<'_, DesktopClient>,
    pending: State<'_, PendingDeepLinks>,
    id: u32,
) -> Result<bool> {
    Ok(pending
        .for_window(webview.label(), client.app_config_snapshot().window_type)
        .is_some_and(|pending| pending.claim(id)))
}

#[chimera_rpc::rpc(capabilities(clipboard), expose = [])]
#[tauri::command]
#[specta::specta]
pub async fn write_clipboard_text(app_handle: AppHandle, text: String) -> Result {
    app_handle
        .clipboard()
        .write_text(text)
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{PendingDeepLinks, SchemeRequestReceivedEvent};
    use std::sync::{Arc, Barrier};

    #[cfg(desktop)]
    #[tokio::test]
    async fn profile_editor_command_is_unavailable_over_http_and_local() {
        use chimera_rpc::{audit::RpcTransport, registry::RpcCaller};
        use serde_json::json;

        let (client, _) = crate::client::tests::recording_client(false).await;
        let rpc = client.rpc().unwrap();
        for transport in [RpcTransport::Http, RpcTransport::Local] {
            let error = rpc
                .call(
                    transport,
                    "set_profile_file_opener",
                    RpcCaller::desktop("settings"),
                    json!({"opener": {"type": "custom", "path": "editor"}}),
                )
                .await
                .unwrap_err();
            // The inventory knows this desktop operation. Neither transport may run it.
            assert_eq!(error.kind, "unsupported");
        }
    }

    #[test]
    fn a_hidden_ui_cannot_read_or_claim_when_the_selection_changes() {
        use crate::consts::{LEGACY_WINDOW_LABEL, MAIN_WINDOW_LABEL, TRAY_MENU_WINDOW_LABEL};
        use chimera_config::application::WindowType;

        for (before, old, after, new) in [
            (
                WindowType::Main,
                MAIN_WINDOW_LABEL,
                WindowType::Legacy,
                LEGACY_WINDOW_LABEL,
            ),
            (
                WindowType::Legacy,
                LEGACY_WINDOW_LABEL,
                WindowType::Main,
                MAIN_WINDOW_LABEL,
            ),
        ] {
            let pending = PendingDeepLinks::default();
            pending.push("chimera://install-config?url=https%3A%2F%2Fexample.org".into());
            let entry = pending
                .for_window(old, before)
                .unwrap()
                .list_all()
                .pop()
                .unwrap();
            assert!(pending.for_window(new, before).is_none());
            for label in [old, "editor-1", TRAY_MENU_WINDOW_LABEL] {
                assert!(pending.for_window(label, after).is_none());
                assert!(
                    !pending
                        .for_window(label, after)
                        .is_some_and(|queue| queue.claim(entry.id))
                );
            }
            let active = pending.for_window(new, after).unwrap();
            assert_eq!(active.list_all(), [entry.clone()]);
            assert!(active.claim(entry.id));
            assert!(!pending.for_window(old, before).unwrap().claim(entry.id));
        }
    }

    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    #[tokio::test]
    async fn a_committed_switch_wakes_the_new_window_if_the_queue_is_not_empty() {
        use crate::{
            client::{
                event_sink::{StateChanged, StateChangedEvent, TauriUiEventSink, UiEventSink},
                tests::recording_client,
            },
            consts::{LEGACY_WINDOW_LABEL, MAIN_WINDOW_LABEL},
        };
        use tauri::{Listener as _, Manager as _, WebviewWindowBuilder};
        use tauri_specta::{Event as _, collect_events};

        use crate::desktop::test_process;
        const CASE: &str = "ipc::system::os::tests::a_committed_switch_wakes_the_new_window_if_the_queue_is_not_empty";
        const MARKER: &str = "selected window woken and client stopped";
        // MockRuntime destroys runtime windows without emitting Destroyed to
        // the manager. The parent owns the temporary database until child exit.
        let Some(mode) = test_process::mode(CASE) else {
            test_process::run(CASE, "windows", 0, MARKER).await;
            return;
        };
        assert_eq!(mode, "windows");
        let app = tauri::test::mock_app();
        tauri_specta::Builder::<tauri::test::MockRuntime>::new()
            .events(collect_events![
                SchemeRequestReceivedEvent,
                StateChangedEvent
            ])
            .mount_events(&app);
        let (client, events) = recording_client(false).await;
        app.manage(client.clone());
        app.manage(PendingDeepLinks::default());
        let pending = app.state::<PendingDeepLinks>();
        let sink =
            TauriUiEventSink::new(app.handle().clone(), chimera_rpc::events::EventBus::new());
        let (tx, rx) = std::sync::mpsc::channel();
        for label in [MAIN_WINDOW_LABEL, LEGACY_WINDOW_LABEL] {
            let window = WebviewWindowBuilder::new(&app, label, Default::default())
                .build()
                .unwrap();
            let tx = tx.clone();
            window.listen(SchemeRequestReceivedEvent::NAME, move |event| {
                tx.send((label, event.payload().to_string())).unwrap();
            });
        }
        // Both listeners predate the commit, as when the old UI is hidden.
        let entry = pending.store("chimera://install-config?url=https%3A%2F%2Fexample.org".into());
        for label in [MAIN_WINDOW_LABEL, LEGACY_WINDOW_LABEL] {
            let config = serde_json::from_value(serde_json::json!({"window_type": label})).unwrap();
            client.patch_app_config(config).await.unwrap();
            sink.state_changed(StateChanged::NyanpasuConfig);
            assert_eq!(rx.try_recv().unwrap(), (label, "null".to_owned()));
            assert!(matches!(
                rx.try_recv(),
                Err(std::sync::mpsc::TryRecvError::Empty)
            ));
        }
        assert!(pending.claim(entry.id));
        sink.state_changed(StateChanged::NyanpasuConfig);
        assert!(matches!(
            rx.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ));
        client.request_shutdown();
        tokio::time::timeout(std::time::Duration::from_secs(5), client.wait_shutdown())
            .await
            .expect("the recording client must release the window listener fixture")
            .expect("the recording core must stop");
        let mirror = crate::utils::dirs::chimera_config_path().unwrap();
        assert!(mirror.is_file(), "the legacy save must actually run");
        assert_eq!(events.lock().unwrap().last(), Some(&"stop"));
        println!("{MARKER}");
    }

    #[test]
    fn scheme_wakeup_is_the_desktop_event_without_a_url() {
        use tauri_specta::Event;
        assert_eq!(
            SchemeRequestReceivedEvent::NAME,
            chimera_rpc_protocol::EventName::SchemeRequestReceived.as_str(),
        );
        assert_eq!(
            serde_json::to_value(SchemeRequestReceivedEvent).unwrap(),
            serde_json::Value::Null,
        );
    }

    #[test]
    fn queued_links_survive_a_reload_before_their_claim() {
        let pending = PendingDeepLinks::default();
        let a = "chimera://install-config?url=https%3A%2F%2Fa";
        let b = "chimera://install-config?url=https%3A%2F%2Fb";
        for link in [a, b, a] {
            pending.push(link.into());
        }
        let before = pending.list_all();
        assert_eq!(
            before
                .iter()
                .map(|entry| entry.url.as_str())
                .collect::<Vec<_>>(),
            [a, b, a]
        );
        assert!(pending.claim(before[0].id));
        pending.push("chimera://language?locale=zh-cn".into());
        let remounted = pending.list_all();
        assert_eq!(&remounted[..2], &before[1..]);
        assert_eq!(remounted[2].url, "chimera://language?locale=zh-cn");
        for entry in remounted {
            assert!(pending.claim(entry.id));
        }
        assert!(!pending.has_pending());
    }

    #[test]
    fn pending_deep_links_are_listed_without_claiming() {
        let pending = PendingDeepLinks::default();
        let first = pending.store("chimera://install-config?url=https%3A%2F%2Fone.example".into());
        let second = pending.store("chimera://install-config?url=https%3A%2F%2Ftwo.example".into());

        assert_eq!(pending.list_all(), vec![first.clone(), second.clone()]);
        assert_eq!(pending.list_all(), vec![first.clone(), second.clone()]);
        assert!(pending.claim(first.id));
        assert_eq!(pending.list_all(), vec![second]);
    }

    #[test]
    fn pending_deep_link_can_only_be_claimed_once() {
        let pending = PendingDeepLinks::default();
        assert!(!pending.has_pending());
        let entry = pending.store("chimera://install-config?url=https%3A%2F%2Fexample.com".into());
        assert!(pending.has_pending());
        assert!(pending.claim(entry.id));
        assert!(!pending.has_pending());
        assert!(!pending.claim(entry.id));
    }

    #[test]
    fn identical_deep_links_have_independent_claims() {
        let pending = PendingDeepLinks::default();
        let url = "chimera://install-config?url=https%3A%2F%2Fexample.com";
        let first = pending.store(url.into());
        let second = pending.store(url.into());

        assert_ne!(first.id, second.id);
        assert!(pending.claim(first.id));
        assert!(!pending.claim(first.id));
        assert!(pending.claim(second.id));
    }

    #[test]
    fn competing_webviews_only_claim_a_deep_link_once() {
        let pending = Arc::new(PendingDeepLinks::default());
        let entry = pending.store("chimera://system-proxy?mode=on".into());
        let barrier = Arc::new(Barrier::new(3));

        let claims = (0..2)
            .map(|_| {
                let pending = Arc::clone(&pending);
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    pending.claim(entry.id)
                })
            })
            .collect::<Vec<_>>();

        barrier.wait();
        let successes = claims
            .into_iter()
            .map(|claim| claim.join().unwrap())
            .filter(|claimed| *claimed)
            .count();
        assert_eq!(successes, 1);
    }
}
