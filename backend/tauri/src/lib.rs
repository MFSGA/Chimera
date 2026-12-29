use tauri::Manager;
#[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
use tauri_plugin_deep_link::DeepLinkExt;

use crate::utils::{init, path::PathResolver, resolve};

#[cfg(feature = "e2e")]
mod e2e_test;
mod ipc;
// Mobile platforms cannot launch a copy of the desktop executable; they
// retain the in-process Runner and do not compile the child-process entry.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod migration_child;
mod network_info;
mod network_probe;

mod adapters;
mod bridge;
mod client;
#[cfg(desktop)]
mod cmds;
#[cfg(not(desktop))]
mod cmds {
    pub(crate) mod startup_failed;
}
mod config;
mod consts;
mod core;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod desktop;
mod enhance;
mod feat;
mod features;
mod service;
mod setup;
#[cfg(windows)]
mod shutdown_hook;
mod specta_export;
mod startup_failure;
// Standalone desktop panic dialog, dispatched before Tauri and storage setup.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod panic_reporter;
// The reporter is a separate desktop process, not a Tauri window/owner.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod startup_reporter;
mod state;
mod utils;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod widget;
mod window;

mod host_paths;

mod bundle;

rust_i18n::i18n!("./locales");

#[cfg(feature = "deadlock-detection")]
fn deadlock_detection() {
    use parking_lot::deadlock;
    use std::{thread, time::Duration};
    use tracing::error;
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(10));
            let deadlocks = deadlock::check_deadlock();
            if deadlocks.is_empty() {
                continue;
            }

            error!("{} deadlocks detected", deadlocks.len());
            for (i, threads) in deadlocks.iter().enumerate() {
                error!("Deadlock #{}", i);
                for t in threads {
                    error!("Thread Id {:#?}", t.thread_id());
                    error!("{:#?}", t.backtrace());
                }
            }
        }
    });
}

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
#[specta::specta]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> std::process::ExitCode {
    // Nothing before the logger reaches a trace, so its share is logged.
    let started = std::time::Instant::now();
    #[cfg(desktop)]
    if let Some(code) = cmds::run_if_asked() {
        return code;
    }
    #[cfg(desktop)]
    panic_reporter::install_main_thread_hook();

    rust_i18n::set_locale(utils::help::detect_system_i18n_key());

    // The one resolver: every later stage is given it, none looks the directories up again.
    // Every stage needs both roots, so a host that has none ends the process here.
    let Some(paths) = startup_failure::discover_paths(
        host_paths::discover,
        startup_failure::ask_retry_unavailable_dir,
    ) else {
        return std::process::ExitCode::FAILURE;
    };
    let mut profilers = utils::profiling::Profilers::default();
    #[cfg(feature = "dhat-heap")]
    profilers.start_heap(&paths);
    #[cfg(feature = "deadlock-detection")]
    deadlock_detection();

    #[cfg(desktop)]
    let custom_scheme = desktop::deep_link::from_args(std::env::args_os());
    #[cfg(desktop)]
    if custom_scheme.is_none() {
        match cmds::parse(&paths) {
            Ok(true) => return std::process::ExitCode::SUCCESS,
            Ok(false) => {}
            Err(error) => {
                eprintln!("{}", snafu::Report::from_error(&error));
                return std::process::ExitCode::FAILURE;
            }
        }
    }

    #[cfg(all(desktop, not(feature = "e2e")))]
    let launches = {
        let runtime = chimera_utils::runtime::get_runtime_handle();
        tauri::async_runtime::set(runtime.clone());
        let root = paths.app_config_dir().as_std_path();
        // Unlike the reference directory helper, never remove a blocking file.
        if let Err(error) = std::fs::create_dir_all(root) {
            startup_failure::show_one_shot(
                startup_failure::FailureKind::Directories,
                Some(root.to_owned()),
                &error,
                None,
            );
            return std::process::ExitCode::FAILURE;
        }
        match runtime.block_on(desktop::instance::acquire(
            host_paths::INSTANCE_NAMESPACE,
            root,
        )) {
            Ok(desktop::instance::Acquired::Primary(launches)) => launches,
            Ok(desktop::instance::Acquired::HandedOff) => return std::process::ExitCode::SUCCESS,
            // Never run migrations without primary ownership.
            Ok(desktop::instance::Acquired::Unchecked(error)) => {
                startup_failure::show_one_shot(
                    startup_failure::FailureKind::Internal,
                    Some(root.to_owned()),
                    &error,
                    None,
                );
                return std::process::ExitCode::FAILURE;
            }
            Err(error) => {
                eprintln!("{}", snafu::Report::from_error(&error));
                return std::process::ExitCode::FAILURE;
            }
        }
    };

    // A secondary launch has already handed off, so only the owner can
    // initialize these roots and migrate the user's original documents.
    if let Err(error) = paths.create_base_dirs() {
        startup_failure::show_one_shot(
            startup_failure::FailureKind::Directories,
            Some(error.path.clone().into_std_path_buf()),
            &error,
            None,
        );
        return std::process::ExitCode::FAILURE;
    }
    host_paths::install(&paths);
    let startup_paths = PathResolver::from(&paths);
    let setup_failure_capture = parking_lot::Mutex::new(None);
    let backup = match init::run_pending_migrations(&paths, &setup_failure_capture) {
        Ok(backup) => backup,
        Err(error) => {
            let report = setup_failure_capture.lock().take().unwrap_or_else(|| {
                startup_failure::Report::from_error(
                    error.as_ref(),
                    startup_failure::StartupStage::MigrationRun,
                    &startup_paths,
                )
            });
            if report.failure.kind == startup_failure::FailureKind::Logging {
                startup_failure::show_one_shot(
                    report.failure.kind,
                    report.failure.path,
                    error.as_ref(),
                    None,
                );
            } else {
                startup_failure::show_report(&report);
            }
            return std::process::ExitCode::FAILURE;
        }
    };

    let (logger_reload, jobs_capture) = match init::logging::init(&mut profilers, &paths) {
        Ok(logging) => logging,
        Err(error) => {
            let path = match &error {
                init::logging::Error::CreateWriter { path, .. }
                | init::logging::Error::CreateDirectory { path, .. } => path.clone(),
                _ => paths.app_logs_dir().into_std_path_buf(),
            };
            let mut report = startup_failure::Report::from_error_with_backup(
                &error,
                startup_failure::StartupStage::Setup,
                &startup_paths,
                backup.as_ref(),
            );
            report.failure.kind = startup_failure::FailureKind::Logging;
            report.failure.path = Some(path);
            startup_failure::show_report(&report);
            return std::process::ExitCode::FAILURE;
        }
    };
    let startup_logging = init::logging::LoggingShutdown(logger_reload.clone());
    tracing::info!(
        pre_logging_ms = started.elapsed().as_millis(),
        "logging initialized"
    );
    let prepare_span = tracing::info_span!("prepare_app").entered();
    if let Err(error) = init::init_config(&paths) {
        startup_failure::show_internal(
            error.as_ref(),
            &startup_paths,
            backup.as_ref(),
            &startup_logging,
        );
        return std::process::ExitCode::FAILURE;
    }
    init::logging::refresh_from_config();

    let mut context = tauri::generate_context!();
    let executable_dir = match paths.app_install_dir() {
        Ok(directory) => directory.as_std_path(),
        Err(error) => {
            let path = match &error {
                chimera_paths::InstallDirError::NotUtf8 { path } => Some(path.clone()),
                _ => None,
            };
            startup_logging.record_startup_failure(snafu::Report::from_error(&error).to_string());
            startup_failure::show_one_shot(
                startup_failure::FailureKind::Directories,
                path,
                &error,
                None,
            );
            startup_logging.finish_blocking();
            return std::process::ExitCode::FAILURE;
        }
    };
    let metadata =
        match bundle::resolve(cfg!(windows), context.config_mut(), executable_dir, || {
            tauri::webview_version().is_ok()
        }) {
            Ok(metadata) => metadata,
            Err(error) => {
                let path = match &error {
                    bundle::Error::InspectWebview { path, .. }
                    | bundle::Error::ValidateWebview { path } => Some(path.clone()),
                    _ => None,
                };
                let recovery = if bundle::is_portable(executable_dir) {
                    "web_view2.portable_recovery"
                } else {
                    "web_view2.installed_recovery"
                };
                startup_logging
                    .record_startup_failure(snafu::Report::from_error(&error).to_string());
                startup_failure::show_one_shot(
                    startup_failure::FailureKind::WebView2,
                    path,
                    &error,
                    Some(recovery),
                );
                startup_logging.finish_blocking();
                return std::process::ExitCode::FAILURE;
            }
        };
    let updater = match bundle::setup(&metadata, context.config_mut()) {
        Ok(updater) => updater,
        Err(error) => {
            startup_failure::show_internal(
                &error,
                &startup_paths,
                backup.as_ref(),
                &startup_logging,
            );
            return std::process::ExitCode::FAILURE;
        }
    };

    let specta_builder = specta_export::build_specta_builder();

    #[cfg(all(desktop, not(feature = "e2e")))]
    let exit_boundary = utils::exit::ExitBoundary::with_primary(launches.primary());
    #[cfg(any(not(desktop), feature = "e2e"))]
    let exit_boundary = utils::exit::ExitBoundary::default();
    let setup_paths = startup_paths.clone();
    let setup_backup = backup.clone();
    let setup_logging = init::logging::LoggingShutdown(logger_reload);
    let mut builder = tauri::Builder::default()
        .manage(exit_boundary)
        // Deep links wait here until a frontend takes them; macOS can deliver
        // one before setup runs.
        .manage(crate::ipc::PendingDeepLink::default());

    #[cfg(feature = "e2e")]
    {
        builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    }

    #[cfg(desktop)]
    {
        // Keep the existing package registration. Delivery happens through
        // from_args, instance::serve and the macOS Opened event only.
        builder = builder.plugin(tauri_plugin_deep_link::init());
    }

    let specta_invoke_handler = specta_builder.invoke_handler();
    #[cfg(feature = "e2e")]
    let e2e_invoke_handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
        crate::e2e_test::e2e_arm_widget_storage_failure,
        crate::e2e_test::e2e_widget_storage_failure_status,
        crate::e2e_test::e2e_clear_widget_storage_failure
    ];
    let invoke_handler = move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
        #[cfg(feature = "e2e")]
        if matches!(
            invoke.message.command(),
            "e2e_arm_widget_storage_failure"
                | "e2e_widget_storage_failure_status"
                | "e2e_clear_widget_storage_failure"
        ) {
            return e2e_invoke_handler(invoke);
        }

        specta_invoke_handler(invoke)
    };

    builder = builder
        .register_asynchronous_uri_scheme_protocol("chimera-icons", adapters::icons::handle)
        .invoke_handler(invoke_handler)
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(updater.build())
        .plugin(tauri_plugin_global_shortcut::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .on_page_load(|webview, payload| {
            // A reloaded page keeps the same webview, so `Channel::send`
            // cannot tell its old connection-detail subscriptions are gone.
            if payload.event() == tauri::webview::PageLoadEvent::Started {
                if let Some(registry) = webview.app_handle().try_state::<
                    crate::core::clash::connection_details::ConnectionDetailSubscriptions,
                >() {
                    registry.cancel_for_webview(webview.label());
                }
            }
        })
        .setup(move |app| {
            let failure_host = setup::TauriStartupFailureHost {
                handle: app.handle().clone(),
            };

            let result = setup::run_setup(
                setup::StartupOwners::default(),
                |owners| {
                    #[cfg(all(debug_assertions, not(feature = "e2e")))]
                    {
                        const SPECTA_BINDINGS_PATH: &str = "../../frontend/interface/src/ipc/bindings.ts";
                        let bindings_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join(SPECTA_BINDINGS_PATH);
                        specta_builder.export(
                            specta_typescript::Typescript::default()
                                .header("/* oxlint-disable */\n// @ts-nocheck"),
                            &bindings_path,
                        )?;
                        let prettier_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("../../node_modules/.bin")
                            .join(if cfg!(target_os = "windows") {
                                "prettier.cmd"
                            } else {
                                "prettier"
                            });
                        let mut prettier = if cfg!(target_os = "windows") {
                            let mut command = std::process::Command::new("cmd");
                            command.arg("/C").arg(prettier_path);
                            command
                        } else {
                            std::process::Command::new(prettier_path)
                        };
                        let _ = prettier.args(["--write"]).arg(&bindings_path).output();
                        specta_export::normalize_typescript_bindings(&bindings_path)?;
                        log::debug!(
                            "Exported TypeScript bindings, path: {}",
                            bindings_path.display()
                        );
                    }

                    specta_builder.mount_events(app);
                    setup::setup(
                        app,
                        paths,
                        jobs_capture,
                        setup_backup.as_ref(),
                        metadata,
                        owners,
                        &setup_failure_capture,
                    )?;
                    app.manage(owners.clone());
                    core::updater::recover_interrupted_update();
                    core::clash::setup(app)?;

                    #[cfg(feature = "agent")]
                    features::agent::setup(app);

                    // All window/IPC state must exist before the first webview loads.
                    app.manage(crate::window::WindowManager::new(app.handle().clone()));
                    app.manage(crate::window::kinds::TrayMenuWindowController::default());
                    app.manage(crate::utils::resolve::AppStartupStatus::default());

                    #[cfg(target_os = "macos")]
                    {
                        use tauri::menu::{MenuBuilder, SubmenuBuilder};
                        let menu = (|| -> tauri::Result<()> {
                            let submenu = SubmenuBuilder::new(app, "Edit")
                                .undo()
                                .redo()
                                .copy()
                                .paste()
                                .cut()
                                .select_all()
                                .close_window()
                                .quit()
                                .build()?;
                            let menu = MenuBuilder::new(app).item(&submenu).build()?;
                            app.set_menu(menu)?;
                            Ok(())
                        })();
                        if let Err(error) = menu {
                            tracing::warn!(%error, "Edit menu unavailable; continuing without it");
                        }
                    }

                    resolve::resolve_setup(app);

                    #[cfg(windows)]
                    {
                        let app_handle = app.handle().clone();
                        let stop_strategy = std::sync::Arc::clone(
                            app.state::<std::sync::Arc<chimera_utils::process::AtomicStopStrategy>>()
                                .inner(),
                        );
                        shutdown_hook::setup_shutdown_hook(move || {
                            // Forced Windows session shutdown must not wait for a graceful core exit.
                            stop_strategy.store(
                                chimera_utils::process::StopStrategy::Kill,
                                std::sync::atomic::Ordering::Release,
                            );
                            crate::log_err!(utils::exit::shutdown_before_exit_blocking(
                                &app_handle
                            ));
                        })?;
                    }

                    #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
                    app.deep_link().register_all()?;

                    #[cfg(desktop)]
                    if let Some(url) = &custom_scheme {
                        desktop::deep_link::deliver(app.handle(), url);
                    }

                    Ok(())
                },
                |error| {
                    let report = setup_failure_capture.lock().take().unwrap_or_else(|| {
                        startup_failure::Report::from_error_with_backup(
                            error.as_ref(),
                            startup_failure::StartupStage::Setup,
                            &setup_paths,
                            setup_backup.as_ref(),
                        )
                    });
                    setup_logging.record_startup_failure(report.failure.detail.clone());
                    report
                },
                &failure_host,
            );
            #[cfg(all(desktop, not(feature = "e2e")))]
            desktop::instance::serve(app.handle().clone(), launches);
            result
        });

    drop(prepare_span);
    let app = match builder.build(context) {
        Ok(app) => app,
        Err(error) => {
            startup_failure::show_internal(
                &error,
                &startup_paths,
                backup.as_ref(),
                &startup_logging,
            );
            return std::process::ExitCode::FAILURE;
        }
    };

    app.run(move |app_handle, e| match e {
        tauri::RunEvent::ExitRequested { api, code, .. } => {
            if code.is_some() {
                profilers.finish_heap();
            }
            utils::exit::on_exit_requested(app_handle, code, &api);
        }
        tauri::RunEvent::Exit => {
            profilers.finish();
            startup_logging.finish_blocking();
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            // The event loop can no longer complete scheduled UI work.
            // Release hotkey actors awaiting a main-thread result.
            if let Some(handoff) = app_handle
                .try_state::<std::sync::Arc<crate::client::hotkey::main_thread::MainThreadHandoff>>(
                )
            {
                handoff.mark_event_loop_lost();
            }
        }
        tauri::RunEvent::WindowEvent { label, event, .. } => {
            if label == crate::consts::LEGACY_WINDOW_LABEL
                || label == crate::consts::MAIN_WINDOW_LABEL
            {
                match &event {
                    tauri::WindowEvent::CloseRequested { .. } => {
                        // WindowManager queues geometry through SessionState.
                        log::debug!(target: "app", "window close requested: {label}");
                    }
                    tauri::WindowEvent::Destroyed => {
                        log::debug!(target: "app", "window destroyed");
                    }
                    _ => {}
                }
            }
            #[cfg(any(windows, target_os = "linux"))]
            if matches!(event, tauri::WindowEvent::ScaleFactorChanged { .. }) {
                crate::log_err!(crate::core::tray::Tray::on_scale_factor_changed(app_handle));
            }

            // Every webview's connection-detail subscriptions must end on
            // destroy, not just "main"'s: `Channel::send` cannot detect it.
            if matches!(event, tauri::WindowEvent::Destroyed) {
                if let Some(registry) = app_handle.try_state::<
                    crate::core::clash::connection_details::ConnectionDetailSubscriptions,
                >() {
                    registry.cancel_for_webview(&label);
                }
                resolve::mark_frontend_unmounted(&label);
            }
        }
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Opened { urls } => {
            for url in urls.into_iter().filter_map(desktop::deep_link::accepted) {
                desktop::deep_link::deliver(app_handle, &url);
            }
        }
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { .. } => {
            resolve::create_window(app_handle);
        }
        _ => {}
    });

    std::process::ExitCode::SUCCESS
}

mod cli_install;
