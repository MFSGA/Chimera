use std::{
    collections::HashSet,
    sync::{
        OnceLock, RwLock,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::Result;
use chimera_core::client::reconciler::startup::StartupOutcome;
use tauri::{App, AppHandle, Listener, Manager};

use crate::{
    config::chimera::ClashCore,
    core::{
        handle,
        tray::{self, proxies},
    },
    desktop::first_run::{self, EntryTrigger},
    log_err,
    utils::init,
    window::{
        WindowManager,
        kinds::{EditorWindow, EditorWindowType},
    },
};

static FRONTEND_READY_WINDOWS: OnceLock<RwLock<HashSet<String>>> = OnceLock::new();

/// A GUI-only indicator for the initial startup orchestration, not an
/// alternative core lifecycle authority. It is never used to control the core.
#[derive(Default)]
pub struct AppStartupStatus(AtomicU8);

impl AppStartupStatus {
    pub fn phase(&self) -> &'static str {
        match self.0.load(Ordering::Acquire) {
            1 => "ready",
            2 => "failed",
            _ => "starting",
        }
    }

    fn finish(&self, succeeded: bool) {
        self.0
            .store(if succeeded { 1 } else { 2 }, Ordering::Release);
    }
}

fn frontend_ready_windows() -> &'static RwLock<HashSet<String>> {
    FRONTEND_READY_WINDOWS.get_or_init(|| RwLock::new(HashSet::new()))
}

fn is_primary_window_label(label: &str) -> bool {
    label == crate::consts::LEGACY_WINDOW_LABEL || label == crate::consts::MAIN_WINDOW_LABEL
}

pub(crate) fn mark_frontend_mounted(label: &str) {
    if is_primary_window_label(label) {
        frontend_ready_windows()
            .write()
            .unwrap()
            .insert(label.to_string());
    }
}

pub fn create_profile_editor_window(app_handle: &AppHandle, uid: &str) -> Result<()> {
    let (window, params) = EditorWindow::for_type(EditorWindowType::Profile, Some(uid))?;
    app_handle.state::<WindowManager>().open(&window, params)?;
    Ok(())
}

pub fn create_css_editor_window(app_handle: &AppHandle) -> Result<()> {
    let (window, params) = EditorWindow::for_type(EditorWindowType::CssEditor, None)?;
    app_handle.state::<WindowManager>().open(&window, params)?;
    Ok(())
}

pub fn mark_frontend_unmounted(label: &str) {
    frontend_ready_windows().write().unwrap().remove(label);
}

pub fn wait_for_frontend_ready(label: &str, timeout: Duration) -> bool {
    let start_at = Instant::now();

    while !frontend_ready_windows().read().unwrap().contains(label) {
        if start_at.elapsed() >= timeout {
            return false;
        }

        std::thread::sleep(Duration::from_millis(100));
    }

    true
}

/// Keep old window listeners and Service preparation at the desktop boundary.
fn prepare_desktop(app: &mut App) {
    handle::Handle::global().init(app.app_handle().clone());
    crate::consts::setup_app_handle(app.app_handle().clone());

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    {
        let app_handle = app.app_handle().clone();
        app.listen("update_systray", move |_| {
            let app_handle_clone = app_handle.clone();
            log_err!(app_handle.run_on_main_thread(move || {
                log_err!(
                    tray::Tray::update_systray(&app_handle_clone),
                    "failed to update systray"
                );
            }));
        });
    }

    let app_shutdown = app.state::<crate::setup::StartupOwners>().clone();
    crate::core::storage::register_web_storage_listener(
        app.app_handle(),
        app_shutdown.shutdown.child_token(),
        app_shutdown.tasks.clone(),
    );

    let client = app.state::<crate::client::ChimeraClient>();
    tauri::async_runtime::block_on(async {
        if let Err(error) = init::init_service(client.inner().clone()).await {
            tracing::warn!(%error, "Service startup preparation failed");
        }
        log_err!(crate::client::ports::resolve_random_mixed_port(&client).await);
    });
}

/// handle something when start app
#[tracing_attributes::instrument(skip_all)]
pub fn resolve_setup(app: &mut App) {
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    log::trace!("init system tray");
    crate::core::tray::icon::resize_images(
        &app.state::<chimera_paths::PathResolver>(),
        tray::Tray::max_scale_factor(app.app_handle()),
    ); // generate latest cache icon by current scale factor

    prepare_desktop(app);
    {
        let client = app.state::<chimera_core::client::ChimeraClient>();
        // TODO(startup): resolve_setup needs restructuring; startup_reconcile
        // should not block setup. See
        // docs/plan/2026-09-28-workflow-lifecycle-simplification.md §9.
        let report = tracing::info_span!("startup_reconcile")
            .in_scope(|| tauri::async_runtime::block_on(client.startup_reconcile()));
        tauri::async_runtime::block_on(
            app.state::<crate::client::ChimeraClient>()
                .publish_startup_effects(),
        );
        if let Some(observation) = &report.observation {
            log::info!(
                target: "app",
                "startup reconcile {} observed: desired {:?}, service {:?}, runtime {:?}",
                report.operation_id,
                observation.desired,
                observation.service,
                observation.runtime
            );
        }
        app.state::<AppStartupStatus>()
            .finish(matches!(&report.outcome, StartupOutcome::Ready));
        match &report.outcome {
            StartupOutcome::Ready => {
                log::info!(target: "app", "startup reconcile {}: ready", report.operation_id)
            }
            outcome => log::warn!(
                target: "app",
                "startup reconcile {}: {outcome:?}",
                report.operation_id
            ),
        }
        // Background sources may commit after any startup conclusion.
        log_err!(tauri::async_runtime::block_on(
            client.start_background_sources()
        ));
    }

    log_err!(tauri::async_runtime::block_on(
        app.state::<chimera_core::client::ChimeraClient>()
            .start_clash_streams()
    ));

    log_err!(first_run::open_app_entry(
        app.handle(),
        EntryTrigger::Startup
    ));

    proxies::setup_proxies(app.app_handle());
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    log_err!(tray::Tray::request(
        app.app_handle(),
        tray::TrayWork::REBUILD
    ));
}

/// Resolve a sidecar version through the same typed OS reader as ref.
/// The legacy UI's historical `v` prefix remains only at this presentation boundary.
pub async fn resolve_core_version(
    _app_handle: &AppHandle,
    core_type: &ClashCore,
) -> Result<String> {
    use chimera_contracts::core_version::CoreVersionReader as _;

    let reader = chimera_os::core_version::SidecarCoreVersionReader::new(std::sync::Arc::new(
        crate::adapters::core_version::TauriCoreVersionExecutableSource,
    ));
    let version = reader.read(*core_type).await?;
    Ok(format_core_version(core_type, &version))
}

fn format_core_version(core_type: &ClashCore, version: &str) -> String {
    match core_type {
        ClashCore::ClashRs | ClashCore::ChimeraClient => format!("v{version}"),
        _ => version.to_owned(),
    }
}

#[cfg(test)]
mod core_version_tests {
    use super::format_core_version;
    use crate::config::chimera::ClashCore;

    #[test]
    fn alpha_version_matches_its_manifest_without_a_false_update_badge() {
        let version = "0.26.3-alpha+sha.229218a";

        assert_eq!(
            format_core_version(&ClashCore::ChimeraClientAlpha, version),
            version
        );
        assert_eq!(
            format_core_version(&ClashCore::ChimeraClient, "0.26.3"),
            "v0.26.3"
        );
    }
}

#[cfg(test)]
mod frontend_ready_tests {
    use super::*;

    #[test]
    fn app_startup_phase_tracks_initial_task_completion() {
        let startup = AppStartupStatus::default();
        assert_eq!(startup.phase(), "starting");
        startup.finish(true);
        assert_eq!(startup.phase(), "ready");
        startup.finish(false);
        assert_eq!(startup.phase(), "failed");
    }

    use std::sync::{Mutex, OnceLock};

    fn test_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(())).lock().unwrap()
    }

    #[test]
    fn primary_frontend_ready_survives_other_primary_window_destroy() {
        let _guard = test_lock();
        frontend_ready_windows().write().unwrap().clear();

        mark_frontend_mounted(crate::consts::MAIN_WINDOW_LABEL);
        mark_frontend_mounted(crate::consts::LEGACY_WINDOW_LABEL);
        assert!(wait_for_frontend_ready(
            crate::consts::MAIN_WINDOW_LABEL,
            Duration::ZERO
        ));

        mark_frontend_unmounted(crate::consts::LEGACY_WINDOW_LABEL);
        assert!(wait_for_frontend_ready(
            crate::consts::MAIN_WINDOW_LABEL,
            Duration::ZERO
        ));

        mark_frontend_unmounted(crate::consts::MAIN_WINDOW_LABEL);
        assert!(!wait_for_frontend_ready(
            crate::consts::MAIN_WINDOW_LABEL,
            Duration::ZERO
        ));
    }

    #[test]
    fn editor_frontend_does_not_mark_primary_frontend_ready() {
        let _guard = test_lock();
        frontend_ready_windows().write().unwrap().clear();

        mark_frontend_mounted("editor-css");
        mark_frontend_mounted("profile-editor-example");

        assert!(!wait_for_frontend_ready(
            crate::consts::MAIN_WINDOW_LABEL,
            Duration::ZERO
        ));
    }

    #[test]
    fn waiting_for_main_does_not_accept_ready_legacy_window() {
        let _guard = test_lock();
        frontend_ready_windows().write().unwrap().clear();

        mark_frontend_mounted(crate::consts::LEGACY_WINDOW_LABEL);

        assert!(!wait_for_frontend_ready(
            crate::consts::MAIN_WINDOW_LABEL,
            Duration::ZERO
        ));
        assert!(wait_for_frontend_ready(
            crate::consts::LEGACY_WINDOW_LABEL,
            Duration::ZERO
        ));
    }
}
