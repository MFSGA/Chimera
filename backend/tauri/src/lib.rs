use tauri::Manager;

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
#[cfg(all(feature = "script-javascript", desktop))]
pub use adapters::script_extensions::run_script_child;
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
mod desktop;
mod enhance;
mod feat;
mod features;
mod service;
mod setup;
#[cfg(any(windows, test))]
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
mod unified_rpc;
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

/// Shows a panic dialog and saves logs, then exits once the app has shut down
/// when a handle exists, or at once otherwise.
#[cfg(desktop)]
fn install_panic_hook(app_handle: Option<tauri::AppHandle>) {
    chimera_panics::setup_panic_hook(move |report| {
        let chimera_panics::PanicReport {
            payload,
            location,
            backtrace,
        } = report;

        // This is a workaround for the upstream issue: https://github.com/tauri-apps/tauri/issues/10546
        if let Some(s) = payload
            && s.contains("PostMessage failed ; is the messages queue full?")
        {
            return;
        }

        let details = panic_reporter::PanicDetails {
            parent_pid: std::process::id(),
            payload: payload.map(|text| text.chars().take(8192).collect()),
            location: location.clone(),
            backtrace: backtrace.to_string().chars().take(500_000).collect(),
        };
        panic_reporter::exit_after_panic(
            app_handle.as_ref(),
            utils::main_thread::is_main_thread(),
            || panic_reporter::spawn_from_hook(&details),
            || utils::dialog::panic_dialog(&panic_reporter::format_report(&details)),
            tauri::AppHandle::exit,
        );
    });
}

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
#[specta::specta]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg(all(desktop, not(feature = "e2e")))]
/// Runs a relocation scheduled from the storage page before any store opens. Only the
/// primary instance owns the directories it moves. The launch then goes on with the
/// directories it resolves now; `Err` is the exit code when it must not.
fn relocate_storage(
    paths: chimera_paths::PathResolver,
    launches: Option<chimera_single_instance::instance::Launches>,
    runtime: &tokio::runtime::Handle,
) -> Result<
    (
        chimera_paths::PathResolver,
        Option<chimera_single_instance::instance::Launches>,
    ),
    std::process::ExitCode,
> {
    use init::relocation::{Claimed, Relocation, Resume};
    if launches.is_none() {
        return Ok((paths, launches));
    }
    match init::relocation::run_pending_relocation(&paths) {
        Ok(Relocation::NotPending) => return Ok((paths, launches)),
        Ok(Relocation::Finished(result)) => eprintln!("storage relocation finished: {result:?}"),
        Ok(Relocation::NoResult(status)) => {
            eprintln!("the storage relocation ended without a result: {status}");
        }
        // Nothing switches without the child; the relocation waits for the next launch.
        Err(error) => {
            eprintln!("{}", snafu::Report::from_error(&error));
            return Ok((paths, launches));
        }
    }
    let Some(moved) = startup_failure::discover_paths(
        host_paths::discover,
        startup_failure::ask_retry_unavailable_dir,
    ) else {
        return Err(std::process::ExitCode::FAILURE);
    };
    let resume = init::relocation::hand_over(
        launches,
        paths.app_config_dir(),
        moved.app_config_dir(),
        || {
            if let Err(error) = std::fs::create_dir_all(moved.app_config_dir()) {
                eprintln!("failed to initialize relocated directory: {error}");
                return Claimed::Failed;
            }
            match runtime.block_on(desktop::instance::acquire(
                host_paths::INSTANCE_NAMESPACE,
                moved.app_config_dir().as_std_path(),
            )) {
                Ok(desktop::instance::Acquired::Primary(launches)) => Claimed::Primary(launches),
                Ok(desktop::instance::Acquired::HandedOff) => Claimed::HandedOff,
                Ok(desktop::instance::Acquired::Unchecked(error)) => {
                    eprintln!(
                        "single-instance check unavailable; stopping: {}",
                        snafu::Report::from_error(&error)
                    );
                    Claimed::Unchecked
                }
                Err(error) => {
                    eprintln!("{}", snafu::Report::from_error(&error));
                    Claimed::Failed
                }
            }
        },
        |launches, queued| launches.take_over(queued),
    );
    let launches = match resume {
        Resume::Continue(launches) => launches,
        Resume::HandedOff => return Err(std::process::ExitCode::SUCCESS),
        Resume::Failed => return Err(std::process::ExitCode::FAILURE),
    };
    Ok((moved, launches))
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
    install_panic_hook(None);

    rust_i18n::set_locale(utils::help::detect_system_i18n_key());

    // Resolve again after relocation, before installing the process-wide paths.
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
    let (paths, launches) = {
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
        let launches = match runtime.block_on(desktop::instance::acquire(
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
        };
        match relocate_storage(paths, Some(launches), &runtime) {
            Ok((paths, Some(launches))) => (paths, launches),
            Ok((_, None)) => return std::process::ExitCode::FAILURE,
            Err(code) => return code,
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
    let migration_failure_capture = parking_lot::Mutex::new(None);
    let backup = match init::run_pending_migrations(&paths, &migration_failure_capture) {
        Ok(backup) => backup,
        Err(error) => {
            let report = migration_failure_capture.lock().take().unwrap_or_else(|| {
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
    init::logging::refresh_from_config(&logger_reload);

    let transport_builder = specta_export::build_transport_builder();
    #[cfg(all(debug_assertions, not(feature = "e2e")))]
    let rpc_schema_builder = specta_export::build_specta_builder();
    #[cfg(all(debug_assertions, not(feature = "e2e")))]
    if let Err(error) = specta_export::export_typescript_bindings(
        &rpc_schema_builder,
        std::path::Path::new(specta_export::SPECTA_BINDINGS_PATH),
    ) {
        startup_failure::show_internal(
            error.as_ref(),
            &startup_paths,
            backup.as_ref(),
            &startup_logging,
        );
        return std::process::ExitCode::FAILURE;
    }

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

    #[cfg(all(desktop, not(feature = "e2e")))]
    let exit_boundary = utils::exit::ExitBoundary::with_primary(launches.primary());
    #[cfg(any(not(desktop), feature = "e2e"))]
    let exit_boundary = utils::exit::ExitBoundary::default();
    let setup_backup = backup.clone();
    let invoke_handler = specta_export::invoke_handler(transport_builder.invoke_handler());
    #[cfg(feature = "e2e")]
    let invoke_handler = e2e_test::invoke_handler(invoke_handler);

    let builder = tauri::Builder::default();
    #[cfg(feature = "e2e")]
    let builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    let builder = builder
        .register_asynchronous_uri_scheme_protocol("chimera-icons", unified_rpc::icons::handle)
        .manage(exit_boundary)
        .manage(init::logging::LoggingShutdown(logger_reload.clone()))
        // Deep links wait here until a frontend takes them; macOS can deliver
        // one before setup runs.
        .manage(crate::ipc::system::os::PendingDeepLinks::default())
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
        .on_page_load(|webview, payload| {
            // A reloaded page keeps the same webview, so `Channel::send`
            // cannot tell its old connection-detail subscriptions are gone.
            if payload.event() == tauri::webview::PageLoadEvent::Started {
                adapters::connection_details::cancel_for_webview(webview, webview.label());
            }
        })
        .setup(move |app| {
            #[cfg(all(desktop, not(feature = "e2e")))]
            let mut launches = Some(launches);
            let failure_host = setup::TauriStartupFailureHost {
                handle: app.handle().clone(),
                paths: paths.clone(),
                backup: setup_backup,
            };

            let result = setup::run_setup(
                setup::StartupOwners::default(),
                |owners| {
                    transport_builder.mount_events(app);
                    setup::setup(
                        app,
                        metadata,
                        logger_reload,
                        jobs_capture,
                        paths.clone(),
                        owners,
                    )
                    .map_err(|error| startup_failure::StartupFailure::from_setup(&error, &paths))?;
                    app.manage(owners.clone());
                    core::updater::recover_interrupted_update();

                    #[cfg(feature = "agent")]
                    features::agent::setup(app);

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

                    #[cfg(desktop)]
                    install_panic_hook(Some(app.handle().clone()));
                    #[cfg(desktop)]
                    setup::setup_unified_rpc(app, owners)
                        .map_err(|error| startup_failure::StartupFailure::from_rpc(&error))?;
                    resolve::resolve_setup(app);
                    #[cfg(desktop)]
                    setup::start_remote_access(&app.state::<crate::client::ChimeraClient>());

                    #[cfg(desktop)]
                    if let Some(url) = &custom_scheme {
                        desktop::deep_link::deliver(app.handle(), url);
                    }
                    #[cfg(all(desktop, not(feature = "e2e")))]
                    if let Some(launches) = launches.take() {
                        desktop::instance::serve(app.handle().clone(), launches);
                    }
                    // The Windows installer owns release registration. E2E
                    // binaries must never become the desktop's scheme handler.
                    #[cfg(all(desktop, not(feature = "e2e"), any(not(windows), debug_assertions)))]
                    match tauri::utils::platform::current_exe() {
                        Ok(executable) => {
                            if let Err(error) = desktop::deep_link::register(
                                &executable,
                                &app.config().identifier,
                                app.package_info().name.as_str(),
                            ) {
                                tracing::warn!(
                                    error = %snafu::Report::from_error(&error),
                                    "deep links are not registered"
                                );
                            }
                        }
                        Err(error) => {
                            tracing::warn!(%error, "deep links are not registered");
                        }
                    }
                    Ok(())
                },
                &failure_host,
            );
            // Failed setup has signalled shutdown. Keep the primary endpoint
            // draining until the partially initialized owners finish exiting.
            #[cfg(all(desktop, not(feature = "e2e")))]
            if let Some(launches) = launches {
                desktop::instance::serve(app.handle().clone(), launches);
            }
            result
        });

    // Desktop WebUI launch still uses OpenerExt. Plugins initialize before setup.
    let builder = builder.plugin(tauri_plugin_opener::init());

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

    drop(prepare_span);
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
                .try_state::<std::sync::Arc<crate::desktop::main_thread::MainThreadHandoff>>()
            {
                handoff.event_loop_lost().cancel();
            }
        }
        tauri::RunEvent::WindowEvent { label, event, .. } => {
            if label == crate::consts::LEGACY_WINDOW_LABEL
                || label == crate::consts::MAIN_WINDOW_LABEL
            {
                match &event {
                    tauri::WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                        core::tray::on_scale_factor_changed(
                            &app_handle.state::<chimera_paths::PathResolver>(),
                            *scale_factor,
                        );
                        // The tray owns a copy of the image. Publish the resized
                        // cache even if no configuration or proxy change follows.
                        log_err!(core::tray::Tray::request(
                            app_handle,
                            core::tray::TrayWork::PART
                        ));
                    }
                    tauri::WindowEvent::Destroyed => {
                        log::debug!(target: "app", "window destroyed");
                    }
                    _ => {}
                }
            }

            // Every webview's connection-detail subscriptions must end on
            // destroy, not just "main"'s: `Channel::send` cannot detect it.
            if matches!(event, tauri::WindowEvent::Destroyed) {
                adapters::connection_details::cancel_for_webview(app_handle, &label);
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
            log_err!(desktop::first_run::open_app_entry(
                app_handle,
                desktop::first_run::EntryTrigger::User,
            ));
        }
        _ => {}
    });

    std::process::ExitCode::SUCCESS
}
