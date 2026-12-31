//! Application composition root.

use std::sync::Arc;

use chimera_core::logs::UnavailableCoreLogStore;
use chimera_core::traffic::{Profile, TrafficFileStorage, TrafficOwnerFactory};
use chimera_os::system_dns::OsSystemDnsCache;
use chimera_owner_support::shutdown::track_until_shutdown;
use chimera_paths::PathResolver;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use chimera_rpc_protocol::ShellCapability;
use snafu::ResultExt as _;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::{
    bridge::{clash::LegacyClashBridge, verge::LegacyVergeBridge, window::LegacyWindowBridge},
    client::{ChimeraClient, ClientSetupArgs, LegacyBridgeSet, RuntimePaths, TauriUiEventSink},
    utils::init,
};

const RESTART_BUDGET: u8 = 3;

#[cfg(test)]
#[path = "setup_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "setup_actor_tests.rs"]
mod actor_tests;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod local_rpc;
use crate::utils::init::logging::ReloadSignal;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::{
    adapters::{
        hotkey::{
            ChannelActionSink, PlatformAcceleratorValidator, TauriShortcutRegistrar,
            TauriWindowControl,
        },
        main_thread::TauriMainThread,
        ui_effects::adapters::{
            RustI18nLocaleSink, TauriTrayRefresher, TauriWidgetController, TracingLoggerRefresher,
        },
    },
    client::system_proxy::{SystemProxyArgs, SystemProxyClient},
    desktop::{
        effects::{ports::LocaleSink, presentation::PresentationEffectExecutor},
        hotkey::{HotkeyArgs, HotkeyClient},
        main_thread::MainThreadExecutor,
    },
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use chimera_contracts::system_proxy::OsProxyPort;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use chimera_core::client::{
    effects::executor::ApplicationEffectExecutor, hotkey::ports::WindowControl,
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use chimera_os::{
    autostart::{AutoLaunchBackend, AutoLaunchConfig},
    pac::HttpPacBackend,
    system_proxy::SysproxyOsProxy,
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use chimera_runtime_values::hotkey::HotkeyAction;

#[cfg(test)]
use crate::utils::path::PathResolver as LegacyPathResolver;

#[cfg(test)]
fn migrate_before_legacy_defaults(
    paths: &LegacyPathResolver,
    capture: &parking_lot::Mutex<Option<crate::startup_failure::Report>>,
) -> anyhow::Result<Option<crate::core::backup::BackupInfo>> {
    let backup = init::migrate_in_process(paths, capture)?;
    let resolved = chimera_paths::PathResolver::with_base_dirs(
        camino::Utf8PathBuf::from_path_buf(paths.app_config_dir().into()).unwrap(),
        camino::Utf8PathBuf::from_path_buf(paths.app_data_dir().into()).unwrap(),
    );
    init::init_config(&resolved)?;
    Ok(backup)
}

struct LegacySelfProxyPort;

impl chimera_contracts::net::SelfProxyPortSource for LegacySelfProxyPort {
    fn mixed_port(&self) -> Option<u16> {
        Some(
            crate::config::core::Config::clash()
                .latest()
                .get_mixed_port(),
        )
    }
}

/// The composition root retains these owners even when construction stops early.
#[derive(Clone, Default)]
pub(crate) struct StartupOwners {
    pub(crate) shutdown: CancellationToken,
    pub(crate) tasks: TaskTracker,
    core: Option<chimera_core::actor_v2::CoreClient>,
    // The routed actor proves the core stopped; the separate CoreControl
    // executor still needs to be drained after the actor terminates.
    core_executor: Option<chimera_core_manager::CoreControl>,
}

impl StartupOwners {
    /// Transfer the same cancellation authority to the composed client.
    fn client_shutdown_token(&self) -> CancellationToken {
        self.shutdown.clone()
    }

    pub(crate) fn request_shutdown(&self) {
        self.shutdown.cancel();
        self.tasks.close();
    }

    pub(crate) async fn wait_shutdown(&self) {
        self.tasks.wait().await;
        if let Some(core) = &self.core {
            core.finish_shutdown().await;
        }
        if let Some(executor) = &self.core_executor {
            if let Err(error) = executor.shutdown().await {
                tracing::error!(%error, "failed to stop the CoreControl executor");
            }
            if executor.until_closed().await == chimera_core_manager::ExecutorExit::Died {
                tracing::error!("CoreControl executor exited unexpectedly");
            }
        }
    }

    fn ensure_available(&self) -> Result<(), Error> {
        snafu::ensure!(
            self.core.is_none() && self.core_executor.is_none(),
            RuntimeAlreadyStartedSnafu
        );
        Ok(())
    }
}

/// Keeps the error out of Tauri's panic-producing setup boundary. The failure
/// handler shows the dialog and hands ownership to the event-loop exit path.
pub(crate) fn run_setup(
    mut owners: StartupOwners,
    setup: impl FnOnce(&mut StartupOwners) -> Result<(), crate::startup_failure::StartupFailure>,
    host: &impl StartupFailureHost,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Err(failure) = setup(&mut owners) {
        tracing::error!(error = %failure.detail, path = ?failure.path, kind = ?failure.kind, "application startup failed");
        host.show(failure);
        host.retain(owners);
        host.exit(1);
    }
    Ok(())
}

/// Presentation and event-loop ownership transfer at the setup boundary.
pub(crate) trait StartupFailureHost {
    fn show(&self, failure: crate::startup_failure::StartupFailure);
    fn retain(&self, owners: StartupOwners);
    fn exit(&self, code: i32);
}

pub(crate) struct TauriStartupFailureHost {
    pub handle: tauri::AppHandle,
    pub paths: PathResolver,
    pub backup: Option<crate::core::backup::BackupInfo>,
}

impl StartupFailureHost for TauriStartupFailureHost {
    fn show(&self, failure: crate::startup_failure::StartupFailure) {
        use tauri::Manager as _;
        if let Some(logging) = self
            .handle
            .try_state::<crate::utils::init::logging::LoggingShutdown>()
        {
            logging.record_startup_failure(failure.detail.clone());
        }
        let report =
            crate::startup_failure::Report::for_setup(failure, &self.paths, self.backup.as_ref());
        crate::startup_failure::show_report(&report);
    }

    fn retain(&self, owners: StartupOwners) {
        use tauri::Manager as _;
        if self.handle.try_state::<StartupOwners>().is_none() {
            self.handle.manage(owners);
        }
    }

    fn exit(&self, code: i32) {
        // Partially initialized owners still need the endpoint until exit.
        use tauri::Manager as _;
        self.handle
            .state::<crate::utils::exit::ExitBoundary>()
            .notify_shutdown();
        self.handle.exit(code);
    }
}

#[derive(Debug, snafu::Snafu)]
pub(crate) enum Error {
    #[snafu(display("failed to locate install directory"))]
    LocateInstallDirectory {
        source: chimera_paths::InstallDirError,
    },
    #[snafu(display("failed to build core host"))]
    BuildCoreHost {
        source: chimera_core::actor_v2::local_host::Error,
    },
    #[snafu(display("failed to spawn activity log"))]
    SpawnActivity { source: ractor::SpawnErr },
    #[snafu(display("failed to spawn core actor"))]
    SpawnCoreActor { source: ractor::SpawnErr },
    #[snafu(display("failed to spawn service actor"))]
    SpawnServiceActor { source: ractor::SpawnErr },
    #[snafu(display("failed to start jobs"))]
    StartJobs {
        source: chimera_core::client::jobs::Error,
    },
    #[snafu(display("failed to build auto launch"))]
    BuildAutoLaunch {
        source: chimera_contracts::system_proxy::AutoLaunchError,
    },
    #[snafu(display("failed to build pac"))]
    BuildPac {
        source: chimera_contracts::system_proxy::PacError,
    },
    #[snafu(display("failed to spawn system proxy"))]
    SpawnSystemProxy {
        source: chimera_core::client::system_proxy::Error,
    },
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[snafu(display("failed to spawn hotkeys"))]
    SpawnHotkeys {
        source: crate::desktop::hotkey::Error,
    },
    #[snafu(display("failed to open storage"))]
    OpenStorage {
        source: chimera_core::storage::StorageOperationError,
    },
    #[snafu(display("failed to open script storage"))]
    OpenScriptStorage {
        source: chimera_core::script_storage::ScriptStorageOpenError,
    },
    #[snafu(display("failed to build client"))]
    BuildClient {
        #[snafu(source(from(
            anyhow::Error,
            anyhow::Error::reallocate_into_boxed_dyn_error_without_backtrace
        )))]
        source: chimera_contracts::BoxedCause,
    },
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[snafu(display("failed to install widget"))]
    InstallWidget {
        source: crate::adapters::ui_effects::adapters::InstallError,
    },
    #[snafu(display("failed to resolve the desktop shutdown helper"))]
    LocateShutdownHelper { source: std::io::Error },
    #[snafu(display("runtime owners cannot be spawned while another Core owner is active"))]
    RuntimeAlreadyStarted,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[snafu(display("failed to start local RPC"))]
    StartRpc {
        #[snafu(source(from(
            anyhow::Error,
            anyhow::Error::reallocate_into_boxed_dyn_error_without_backtrace
        )))]
        source: chimera_contracts::BoxedCause,
    },
}

#[tracing::instrument(skip_all)]
pub fn setup<M: tauri::Manager<tauri::Wry>>(
    app: &M,
    bundle_metadata: chimera_contracts::bundle_metadata::BundleMetadata,
    logger_reload: std::sync::mpsc::Sender<ReloadSignal>,
    jobs_capture: chimera_jobs::LogCapture,
    paths: PathResolver,
    owners: &mut StartupOwners,
) -> Result<(), Error> {
    let app_handle = app.app_handle().clone();
    let rpc_events = chimera_rpc::events::EventBus::new_with_native(Arc::new(
        crate::adapters::event_delivery::TauriEventDelivery::new(app_handle.clone()),
    ));
    app.manage(rpc_events.clone());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let main_thread_handoff = Arc::new(crate::desktop::main_thread::MainThreadHandoff::default());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    app.manage(main_thread_handoff.clone());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let main_thread: Arc<dyn MainThreadExecutor> = Arc::new(TauriMainThread::new(
        app_handle.clone(),
        main_thread_handoff,
    ));
    // The root of the shutdown. Created here rather than in the client: the
    // system proxy, hotkey and widget owners are built outside it.
    let shutdown = owners.shutdown.clone();
    let tasks = owners.tasks.clone();
    let desktop_notifications = Arc::new(crate::adapters::os_notification::TauriOsNotification {
        app: app_handle.clone(),
        executor: main_thread.clone(),
        portable: bundle_metadata.is_portable,
        shutdown: shutdown.clone(),
    });
    app.manage(desktop_notifications.clone());
    let notifications = Arc::new(
        tauri::async_runtime::block_on(
            chimera_core::client::activity::policy::NotificationClient::spawn(
                desktop_notifications,
                shutdown.child_token(),
                &tasks,
            ),
        )
        .context(SpawnActivitySnafu)?,
    );
    let activity =
        tauri::async_runtime::block_on(chimera_core::client::activity::ActivityLogClient::spawn(
            chimera_core::client::activity::ActivityArgs {
                shutdown: shutdown.child_token(),
                events: Some(Arc::new(chimera_rpc::events::BusActivityEventSink::new(
                    rpc_events.clone(),
                ))),
                notifications: Some(notifications.clone()),
                notifications_enabled: true,
            },
            &tasks,
        ))
        .context(SpawnActivitySnafu)?;
    let stop_strategy = Arc::new(chimera_utils::process::AtomicStopStrategy::new(
        chimera_utils::process::StopStrategy::default(),
    ));
    #[cfg(target_os = "windows")]
    {
        let shutdown_handle = app_handle.clone();
        let stop_strategy = Arc::clone(&stop_strategy);
        if let Err(error) = super::shutdown_hook::setup_shutdown_hook(move |trigger| {
            use tauri::Manager as _;

            trigger.request_exit(
                &stop_strategy,
                || {
                    shutdown_handle
                        .state::<crate::utils::exit::ExitBoundary>()
                        .mark_session_end()
                },
                || shutdown_handle.exit(0),
            );
        }) {
            tracing::warn!(error = %snafu::Report::from_error(&error), "shutdown hook unavailable; continuing without it");
        }
    }

    let system_proxy_source: Arc<dyn chimera_contracts::net::SystemProxySource> =
        Arc::new(chimera_os::system_proxy_source::OsSystemProxySource);
    // Migrations and backup verification already ran before the Tauri builder.
    let resources_dir = init::bundled_resources_dir(app)
        .inspect_err(|error| tracing::error!(%error, "failed to locate the bundled resources"))
        .ok();
    crate::log_err!(crate::utils::init::init_resources(
        paths.app_data_dir().as_std_path(),
        resources_dir.as_deref()
    ));
    // For the desktop commands that need a path.
    app.manage(paths.clone());
    let runtime_paths = RuntimePaths::from_resolver(&paths);
    let legacy_lock = Arc::new(parking_lot::Mutex::new(()));
    let bridges = LegacyBridgeSet {
        verge: Arc::new(LegacyVergeBridge::new(legacy_lock.clone())),
        window: Arc::new(LegacyWindowBridge::new(legacy_lock.clone())),
        clash: Arc::new(LegacyClashBridge::new(legacy_lock)),
    };
    let product_updater = crate::core::updater::UpdaterManager::new();
    let service_binary = chimera_os::service::service_binary(
        paths
            .app_install_dir()
            .context(LocateInstallDirectorySnafu)?
            .as_std_path(),
    );
    let service_ipc = chimera_ipc::client::Client::service_default();
    let span = tracing::info_span!("spawn_core_actors").entered();
    let (control, core_v2, service, jobs) = tauri::async_runtime::block_on(async {
        owners.ensure_available()?;
        // This desktop executable implements windows_shutdown_helper_entry.
        let shutdown_helper = std::env::current_exe().context(LocateShutdownHelperSnafu)?;
        let control =
            chimera_core::actor_v2::local_host::build(&paths, &shutdown_helper, stop_strategy)
                .await
                .context(BuildCoreHostSnafu)?;
        let local: chimera_core::actor_v2::endpoint::EndpointHandle = Arc::new(
            chimera_core::actor_v2::endpoint::LocalEndpoint::new(control.clone()),
        );
        let adapter = Arc::new(chimera_os::service::OsServiceProcessControl::new(
            service_binary,
            paths.clone(),
            Arc::new(crate::adapters::elevation::InteractiveElevationConsent),
        ));
        let started = start_runtime_owners(
            &activity,
            owners,
            local,
            Arc::new(crate::core::service::control::HealthMonitorStopAdapter::new(adapter)),
            Arc::new(
                crate::core::actor_v2::service_endpoint_factory::ipc_service_endpoint_factory(
                    service_ipc,
                ),
            ),
            &paths,
            jobs_capture,
        )
        .await;
        // Chimera's executor also needs draining if any of the spawns failed.
        owners.core_executor = Some(control.clone());
        let (core_v2, service, jobs) = started?;
        Ok::<_, Error>((control, core_v2, service, jobs))
    })?;
    drop(span);
    let service_commands: Arc<
        dyn chimera_core::actor_v2::service_command_port::ServiceCommandPort,
    > = Arc::new(
        chimera_core::actor_v2::service_command_port::ServiceClientCommandPort::new(
            service.clone(),
        ),
    );
    let script_storage = Arc::new(
        chimera_core::script_storage::ScriptStorage::try_new(
            paths.script_storage_path().as_std_path(),
        )
        .context(OpenScriptStorageSnafu)?,
    );

    #[cfg(not(feature = "script-javascript"))]
    let scripts = crate::client::reconciler::composition::host_script_runner_factory();
    #[cfg(feature = "script-javascript")]
    let scripts: Arc<chimera_core::client::reconciler::ports::ScriptRunnerFactory> = {
        use crate::adapters::script_extensions::DesktopScriptExtensions;
        let dirs = chimera_scripts::ScriptDirs::new(
            paths.scripts_dir().into_std_path_buf(),
            paths.cache_dir().into_std_path_buf(),
        );
        let script_storage_port: Option<
            Arc<dyn chimera_config::script_storage::ScriptStoragePort>,
        > = Some(script_storage.clone());
        Arc::new(move || {
            let extensions =
                DesktopScriptExtensions::new(dirs.cache.clone(), script_storage_port.clone());
            Ok(Box::new(chimera_scripts::EnhanceScriptRunner::with_dirs(
                dirs.clone(),
                Arc::new(extensions),
            )?))
        })
    };
    let core_versions = Arc::new(chimera_os::core_version::CorePrograms::filesystem(
        chimera_os::core_version::SidecarCoreVersionReader::new(Arc::new(
            crate::adapters::core_version::TauriCoreVersionExecutableSource,
        )),
        paths.clone(),
    ));
    let sidecar = crate::client::reconciler::composition::host_core_spec_resolver();
    let resolver =
        chimera_core::actor_v2::local_host::resolver(sidecar.clone(), core_versions.clone());
    let runtime_build = Arc::new(
        chimera_core::client::runtime_build::RuntimeBuildService::new(
            Arc::new(
                chimera_profile_io::content_source::FsProfileContentSource::new(
                    paths.app_profiles_dir().into_std_path_buf(),
                ),
            ),
            sidecar,
            runtime_paths.clone(),
            scripts,
        )
        .with_core_resolver(resolver),
    );
    let core_facade = Arc::new(crate::core::actor_v2::CoreFacade::new_local_with_control(
        control,
        runtime_paths.clone(),
        core_v2.clone(),
        service_commands,
        runtime_build.clone(),
        shutdown.child_token(),
        &tasks,
    ));
    let service_recovery_facade =
        chimera_core::actor_v2::facade::CoreFacade::new(core_v2.clone(), service.clone());
    let core_bridge: Arc<dyn crate::client::core_lifecycle::CoreLifecyclePort> = Arc::new(
        crate::client::core_lifecycle::LegacyCoreBridge::with_service_recovery(
            core_facade.clone(),
            service_recovery_facade,
        ),
    );

    let traffic_store = open_traffic_store(&paths);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let (hotkey_tx, hotkey_rx) = tokio::sync::mpsc::unbounded_channel();
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let os_proxy: Arc<dyn OsProxyPort> = Arc::new(SysproxyOsProxy);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let (effects, widget_controller, system_proxy) = build_application_effects(
        activity.reporter(chimera_core::client::activity::Producer::Guard),
        &app_handle,
        main_thread,
        os_proxy,
        &paths,
        hotkey_tx,
        logger_reload,
        &shutdown,
        &tasks,
    )?;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let accelerators = Arc::new(PlatformAcceleratorValidator);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let window: Arc<dyn WindowControl> = Arc::new(TauriWindowControl::new(app_handle.clone()));

    let update_proxy_port = Arc::new(LegacySelfProxyPort);
    let app_update_backend: Arc<dyn chimera_core::client::app_update::AppUpdateBackend> =
        Arc::new(crate::adapters::app_update::TauriAppUpdateBackend::new(
            app_handle.clone(),
            update_proxy_port.clone(),
            bundle_metadata,
            system_proxy_source.clone(),
        ));
    let app_update_events: Arc<dyn chimera_core::client::app_update::AppUpdateEventSink> = Arc::new(
        chimera_rpc::events::BusAppUpdateEventSink::new(rpc_events.clone()),
    );
    let storage = chimera_core::storage::Storage::try_new(paths.storage_path().as_std_path())
        .context(OpenStorageSnafu)?;
    app.manage(storage.clone());

    let network = Arc::new(chimera_net::net_adapters::ReqwestNetworkAdapter::new(
        bundle_metadata,
        system_proxy_source.clone(),
    ));
    let host_adapters = chimera_core::client::host_adapters::ClientHostAdapters {
        managed_installer: Arc::new(chimera_os::core_install::managed::FsBinaryInstaller::new(
            paths.clone(),
        )),
        allow_external_profiles: true,
        rule_provider_files: Arc::new(
            chimera_profile_io::rule_provider_fs::FsRuleProviderFileReader::new(paths.clone()),
        ),
        icon_fetcher: network.clone(),
        network_environment: Some(Arc::new(
            chimera_os::network_environment::NetdevNetworkEnvironment::new(),
        )),
        network_diagnostics: network,
        core_versions,

        profile_files: {
            let paths = paths.clone();
            let system_proxy_source = system_proxy_source.clone();
            Arc::new(move |proxy_port| {
                let service = Arc::new(
                    crate::service::profile_file::ProfileFileService::new_with_system_proxy(
                        paths.clone(),
                        proxy_port,
                        system_proxy_source.clone(),
                        bundle_metadata,
                        crate::service::profile_file::subscription_device_headers(),
                    ),
                );
                chimera_core::client::host_adapters::ProfileFilePorts {
                    fs: service.clone(),
                    fetcher: service.clone(),
                    materialization: service,
                }
            })
        },
        changelog_http: Arc::new(move |proxy_port| {
            Arc::new(chimera_net::changelog_http::ReqwestChangelogHttp::new(
                proxy_port,
                bundle_metadata,
                system_proxy_source.clone(),
            ))
        }),
    };
    let ui_sink: Arc<dyn chimera_core::client::UiEventSink> =
        Arc::new(chimera_rpc::events::BusUiEventSink::new(rpc_events.clone()));
    let client = tauri::async_runtime::block_on(ChimeraClient::try_new(ClientSetupArgs {
        activity,
        direct_egress: Arc::new(chimera_net::direct_egress::NetworkDirectEgressProbe::default()),
        geo_index: Arc::new(chimera_core::geo::FsCountryIndexSource::new(
            paths.geodata_dir().into_std_path_buf(),
            paths.cache_dir().join("geodata").into_std_path_buf(),
        )),
        node_entry_resolver: Arc::new(chimera_net::node_probe::NetworkNodeEntryResolver::default()),
        sync_adapters: build_sync_adapters(&paths, bundle_metadata.clone()),
        logging: chimera_core::client::logs::LoggingSetup {
            core: match chimera_core::logs::RedbCoreLogStore::open(
                paths.app_logs_dir().join("core").into_std_path_buf(),
            ) {
                Ok(store) => Box::new(store),
                Err(error) => {
                    tracing::warn!(%error, "Core log storage unavailable");
                    Box::new(UnavailableCoreLogStore(format!("{error:#}")))
                }
            },
            files: Arc::new(chimera_logging::FsLogFiles::new(
                paths.app_logs_dir().into_std_path_buf(),
                "clash-chimera".into(),
            )),
            clock: Arc::new(chimera_logging::MonotonicClock::default()),
            service: Arc::new(chimera_core::client::logs::IpcServiceLogs::new(
                service_ipc.clone(),
            )),
            frontend: Arc::new(chimera_core::client::frontend_events::TracingFrontendLogSink),
        },
        #[cfg(any(test, target_os = "android", target_os = "ios"))]
        storage: storage.clone(),
        script_storage: Some(script_storage),
        paths: paths.clone(),
        runtime_paths,
        bundle_metadata,
        app_update_backend,
        app_update_events,
        host_adapters,
        runtime_build,
        self_proxy_port: update_proxy_port,
        bridges,
        core_v2,
        service_v2: service.clone(),
        core: core_bridge,
        service: Arc::new(
            crate::client::core_lifecycle::LegacyServiceBridge::with_actor(core_facade, service),
        ),
        system_dns: Arc::new(OsSystemDnsCache::new(Arc::new(
            crate::adapters::elevation::InteractiveElevationConsent,
        ))),
        traffic_store,
        jobs,
        // The composed client inherits the root shutdown authority, as in
        // ref. A child would leave setup-owned sibling tasks alive while
        // the client waits on their shared TaskTracker.
        shutdown: owners.client_shutdown_token(),
        tasks: tasks.clone(),
        ui_sink: Arc::new(TauriUiEventSink::new(
            app_handle.clone(),
            rpc_events.clone(),
        )),
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        effects,
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        system_proxy,
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        accelerators,
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        window,
    }))
    .context(BuildClientSnafu)?;
    client
        .install_product_progress(product_updater.product_progress())
        .context(BuildClientSnafu)?;
    app.manage(tokio::sync::RwLock::new(product_updater));
    // The tray menu and the first window render with the process locale, so
    // the configured language replaces the system default before either exists.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    RustI18nLocaleSink.set_locale(client.app_config_snapshot().language);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    rust_i18n::set_locale(client.app_config_snapshot().language.as_str());
    // Seeded before anything can build the tray, so the first menu is rendered
    // from the committed configuration rather than from defaults.
    app.manage(crate::core::tray::TrayState::<tauri::Wry>::new(
        client.tray_view(),
    ));
    // The normal logo follows the bar behind the tray until the shutdown.
    match crate::core::tray::watch_bar_appearance(app_handle.clone()) {
        // Held by a task that the shutdown drops, which ends the watch.
        Ok(watch) => {
            tauri::async_runtime::spawn(track_until_shutdown(&tasks, &shutdown, async move {
                let _watch = watch;
                std::future::pending::<()>().await;
            }));
        }
        Err(error) => tracing::warn!(%error, "cannot watch the tray bar appearance"),
    }
    app.manage(crate::desktop::section_windows::SectionWindows::default());
    app.manage(crate::window::WindowManager::new(app_handle.clone()));
    app.manage(crate::window::kinds::TrayMenuWindowController::default());
    // Construction takes the shared subscriptions before reconciliation, stream
    // activation or listener admission. The root owns every forwarding task.
    for forwarder in chimera_rpc::forward::forwarders(&client, &storage, &rpc_events, ui_sink) {
        tauri::async_runtime::spawn(track_until_shutdown(&tasks, &shutdown, forwarder));
    }
    app.manage(crate::adapters::connection_details::ConnectionDetailSubscriptions::new());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    tauri::async_runtime::spawn(track_until_shutdown(
        &tasks,
        &shutdown,
        hotkey_action_pump(hotkey_rx, client.clone()),
    ));
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        // Install the runtime before the startup reconcile publishes desired effects.
        let widget_manager = tauri::async_runtime::block_on(crate::widget::setup(
            client.subscribe_clash_connections(),
            shutdown.child_token(),
            &tasks,
        ));
        widget_controller
            .install(Arc::new(widget_manager))
            .context(InstallWidgetSnafu)?;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let socket = tauri::async_runtime::block_on(local_rpc::start(
            &app_handle,
            &client,
            &paths,
            local_rpc::endpoint_override_from_environment(),
            Some(http_server_frontend(&app_handle)),
        ))
        .context(StartRpcSnafu)?;
        app.manage(socket);
    }
    crate::core::clash::register_legacy_connections(app_handle.clone(), &client);
    // Upstream consumers use the same Arc as the desktop compatibility adapter.
    app.manage(chimera_core::client::ChimeraClient::clone(&client));
    app.manage(client);
    notifications.activate();
    owners.core = None;
    owners.core_executor = None;
    Ok(())
}

async fn start_runtime_owners(
    activity: &chimera_core::client::activity::ActivityLogClient,
    owners: &mut StartupOwners,
    local: chimera_core::actor_v2::endpoint::EndpointHandle,
    process_control: Arc<dyn chimera_contracts::service::ServiceProcessControl>,
    endpoint_factory: Arc<dyn chimera_core::actor_v2::service_actor::ServiceEndpointFactory>,
    paths: &PathResolver,
    jobs_capture: chimera_jobs::LogCapture,
) -> Result<
    (
        chimera_core::actor_v2::CoreClient,
        chimera_core::actor_v2::service_actor::ServiceClient,
        chimera_jobs::JobsClient,
    ),
    Error,
> {
    owners.ensure_available()?;
    use chimera_core::client::activity::Producer;
    let core = chimera_core::actor_v2::CoreClient::spawn_observed(
        local,
        Arc::new(activity.reporter(Producer::Core)),
    )
    .await
    .context(SpawnCoreActorSnafu)?;
    owners.core = Some(core.clone());
    let service = chimera_core::actor_v2::service_actor::ServiceClient::spawn_observed(
        process_control,
        endpoint_factory,
        RESTART_BUDGET,
        chimera_contracts::service::ServiceHostManagement::Installable,
        paths.app_config_dir().as_std_path().to_owned(),
        Arc::new(activity.reporter(Producer::Service)),
    )
    .await
    .context(SpawnServiceActorSnafu)?;
    service.drain_on_shutdown(&owners.tasks, owners.shutdown.child_token());
    let jobs = chimera_core::client::jobs::start(
        paths.jobs_path().into_std_path_buf(),
        jobs_capture,
        owners.shutdown.child_token(),
        &owners.tasks,
    )
    .await
    .context(StartJobsSnafu)?;
    Ok((core, service, jobs))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[derive(Debug, snafu::Snafu)]
pub(crate) enum UnifiedRpcError {
    #[snafu(display("failed to build unified RPC"))]
    BuildRpc {
        source: chimera_rpc::registry::SetupError,
    },
    #[snafu(display("failed to install HTTP routes"))]
    InstallHttpRoutes {
        source: chimera_rpc::registry::SetupError,
    },
    #[snafu(display("failed to install local RPC routes"))]
    InstallLocalRoutes {
        source: chimera_rpc::registry::SetupError,
    },
    #[snafu(display("failed to install HTTP authenticator"))]
    InstallHttpAuthenticator {
        source: chimera_rpc::registry::SetupError,
    },
    #[snafu(display("failed to install the HTTP TLS identity source"))]
    InstallHttpTls {
        source: chimera_rpc::registry::SetupError,
    },
    #[snafu(display("unified RPC state was already registered"))]
    RegisterState,
}

/// Mobile and isolated tests use the same ports without a desktop Tauri state.
pub(crate) fn rpc_dependencies(
    client: chimera_core::client::ChimeraClient,
    storage: chimera_core::storage::Storage,
    paths: PathResolver,
    events: chimera_rpc::events::EventBus,
) -> chimera_rpc::registry::RpcDependencies {
    chimera_rpc::registry::RpcDependencies {
        icon_files: Some(Arc::new(crate::adapters::rpc_host::DesktopIconFiles)),
        core_directory: Some(Arc::new(crate::adapters::rpc_host::DesktopCoreDirectory)),
        service_prompt: Some(Arc::new(crate::adapters::rpc_host::OsServiceInstallPrompt)),
        host_environment: chimera_rpc::ports::HostEnvironment {
            is_appimage: *crate::consts::IS_APPIMAGE,
        },
        audit: chimera_rpc::audit::RpcAudit::new(Arc::new(chimera_rpc::audit::TracingRpcAuditSink)),
        client,
        storage,
        paths,
        events,
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
/// Registers the unified RPC command table after `resolve_setup` has managed
/// storage and the other Tauri state dependencies.
pub(crate) fn setup_unified_rpc<R: tauri::Runtime, M: tauri::Manager<R>>(
    app: &M,
    owners: &StartupOwners,
) -> Result<(), UnifiedRpcError> {
    let dependencies = rpc_dependencies(
        (*app.state::<chimera_core::client::ChimeraClient>()).clone(),
        (*app.state::<chimera_core::storage::Storage>()).clone(),
        (*app.state::<PathResolver>()).clone(),
        (*app.state::<chimera_rpc::events::EventBus>()).clone(),
    );
    let rpc = chimera_rpc::registry::UnifiedRpc::new(
        dependencies,
        chimera_rpc_protocol::ServerInfo::desktop(env!("CHIMERA_VERSION")),
        DESKTOP_RPC_CAPABILITIES,
    )
    .context(BuildRpcSnafu)?;
    // Check native linkage before installing any route. Duplicate registration
    // must fail before persisted listeners can start.
    let desktop = crate::unified_rpc::native::DesktopRpc::new(
        rpc,
        owners.tasks.clone(),
        owners.shutdown.clone(),
    )
    .context(BuildRpcSnafu)?;
    let rpc = desktop.rpc().clone();
    app.state::<Arc<chimera_rpc::http::auth::RpcHttpAuthenticator>>()
        .install(Arc::new(
            chimera_rpc::http::auth::ChimeraClientHttpAuthenticator::new(
                &rpc.dependencies().client,
            ),
        ))
        .context(InstallHttpAuthenticatorSnafu)?;
    app.state::<Arc<chimera_rpc::http::tls::RpcHttpTls>>()
        .install(Arc::new(chimera_rpc::http::tls::ChimeraClientHttpTls::new(
            &rpc.dependencies().client,
        )))
        .context(InstallHttpTlsSnafu)?;
    app.state::<Arc<chimera_rpc::http::routes::RpcHttpRoutes>>()
        .install(&rpc)
        .context(InstallHttpRoutesSnafu)?;
    app.state::<Arc<chimera_rpc::local::control::RpcLocalRoutes>>()
        .install(&rpc)
        .context(InstallLocalRoutesSnafu)?;
    // Chimera's typed IPC and icon adapters still receive the managed client.
    // Give them the same registry before any listener starts.
    snafu::ensure!(app.manage(desktop), RegisterStateSnafu);
    snafu::ensure!(
        app.state::<ChimeraClient>().install_rpc(rpc),
        RegisterStateSnafu
    );
    Ok(())
}
#[cfg(desktop)]
/// Lets both listeners follow the persisted remote-access settings. It reads
/// certificates and binds ports, so the first window does not wait for it. A
/// listener that cannot start degrades the feature, never the application's
/// startup.
pub(crate) fn start_remote_access(client: &crate::client::ChimeraClient) {
    match tauri::async_runtime::block_on(client.reconcile_remote_access()) {
        Ok(outcome) => {
            for degradation in outcome.degradations() {
                tracing::warn!(message = %degradation.message, "remote-access listener startup degraded");
            }
        }
        Err(error) => tracing::warn!(%error, "remote-access listener startup failed"),
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
/// Facilities supplied by the desktop composition, not per-call authorization.
pub(crate) const DESKTOP_RPC_CAPABILITIES: &[ShellCapability] = &[
    ShellCapability::Clipboard,
    ShellCapability::Dialog,
    ShellCapability::Notification,
    ShellCapability::Opener,
    ShellCapability::Window,
    ShellCapability::CallerWebview,
    ShellCapability::Lifecycle,
    ShellCapability::Presentation,
    ShellCapability::OsIntegration,
    ShellCapability::HttpServer,
];

#[derive(Debug, snafu::Snafu)]
enum TrafficStoreError {
    #[snafu(display("failed to create traffic directory {}", path.display()))]
    CreateTrafficDirectory {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("failed to inspect traffic directory {}", path.display()))]
    InspectTrafficDirectory {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("traffic path is not a private directory: {}", path.display()))]
    InvalidTrafficDirectory { path: std::path::PathBuf },
    #[cfg(unix)]
    #[snafu(display("failed to secure traffic directory {}", path.display()))]
    SecureTrafficDirectory {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[cfg(windows)]
    #[snafu(display("failed to harden traffic directory {}", path.display()))]
    HardenTrafficDirectory {
        path: std::path::PathBuf,
        source: chimera_utils::io::atomic_fs::AtomicFsError,
    },
}

/// Recording is optional. Never change permissions through a directory link.
fn open_traffic_store(paths: &PathResolver) -> Option<Arc<dyn TrafficOwnerFactory>> {
    let dir = paths.traffic_dir().into_std_path_buf();
    let open = || -> Result<TrafficFileStorage, TrafficStoreError> {
        std::fs::create_dir_all(&dir).context(CreateTrafficDirectorySnafu { path: &dir })?;
        let metadata =
            std::fs::symlink_metadata(&dir).context(InspectTrafficDirectorySnafu { path: &dir })?;
        snafu::ensure!(
            metadata.is_dir() && !chimera_persistence::is_link(&metadata),
            InvalidTrafficDirectorySnafu { path: &dir }
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut options = std::fs::OpenOptions::new();
            options.read(true);
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.custom_flags(nix::libc::O_DIRECTORY | nix::libc::O_NOFOLLOW);
            }
            options
                .open(&dir)
                .and_then(|directory| {
                    directory.set_permissions(std::fs::Permissions::from_mode(0o700))
                })
                .context(SecureTrafficDirectorySnafu { path: &dir })?;
        }
        #[cfg(windows)]
        chimera_utils::io::atomic_fs::harden_windows_directory_acl(&dir)
            .context(HardenTrafficDirectorySnafu { path: &dir })?;
        let profile = Profile::desktop();
        Ok(TrafficFileStorage::new(
            dir.join("traffic.tsdb"),
            profile.backend_cache,
        ))
    };
    match open() {
        Ok(store) => Some(Arc::new(store)),
        Err(error) => {
            tracing::error!(%error, "failed to open the traffic store; recording is disabled");
            None
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn hotkey_action_pump(
    mut actions: tokio::sync::mpsc::UnboundedReceiver<HotkeyAction>,
    client: ChimeraClient,
) {
    while let Some(action) = actions.recv().await {
        if let Err(error) = client.dispatch_hotkey_action(action).await {
            tracing::warn!(%error, %action, "hotkey action failed");
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
/// Builds the effect executor and the actors behind it. The desktop
/// transaction facade still reads the same proxy actor directly.
#[allow(clippy::too_many_arguments)]
fn build_application_effects(
    activity: chimera_core::client::activity::ActivityReporter,
    app_handle: &tauri::AppHandle,
    main_thread: Arc<dyn MainThreadExecutor>,
    os_proxy: Arc<dyn OsProxyPort>,
    paths: &PathResolver,
    hotkey_tx: tokio::sync::mpsc::UnboundedSender<HotkeyAction>,
    logger_reload: std::sync::mpsc::Sender<ReloadSignal>,
    shutdown: &CancellationToken,
    tasks: &TaskTracker,
) -> Result<
    (
        Arc<ApplicationEffectExecutor>,
        Arc<TauriWidgetController>,
        SystemProxyClient,
    ),
    Error,
> {
    // The AppImage path is read here, at the only place that legitimately has
    // the Tauri environment, and handed to the adapter as a plain value.
    #[cfg(target_os = "linux")]
    let appimage = {
        use tauri::Manager as _;
        app_handle
            .env()
            .appimage
            .and_then(|path| path.into_string().ok())
    };
    #[cfg(not(target_os = "linux"))]
    let appimage = {
        let _ = app_handle;
        None
    };

    let auto_launch = tauri::utils::platform::current_exe()
        .context(chimera_contracts::system_proxy::LocateExecutableSnafu)
        .and_then(|executable| AutoLaunchConfig::resolve(&executable, appimage))
        .and_then(AutoLaunchBackend::new)
        .context(BuildAutoLaunchSnafu)?;
    let pac = build_pac(paths, HttpPacBackend::new)?;

    let system_proxy = tauri::async_runtime::block_on(SystemProxyClient::spawn(
        SystemProxyArgs {
            os: os_proxy,
            auto_launch: Arc::new(auto_launch),
            pac: Arc::new(pac),
            schedule_guard_ticks: true,
            activity: Some(activity),
            shutdown: shutdown.child_token(),
        },
        tasks,
    ))
    .context(SpawnSystemProxySnafu)?;
    let hotkeys = tauri::async_runtime::block_on(HotkeyClient::spawn(
        HotkeyArgs {
            registrar: Arc::new(TauriShortcutRegistrar::new(app_handle.clone(), main_thread)),
            sink: Arc::new(ChannelActionSink::new(hotkey_tx)),
            shutdown: shutdown.child_token(),
        },
        tasks,
    ))
    .context(SpawnHotkeysSnafu)?;

    let widget = Arc::new(TauriWidgetController::new(paths.clone()));
    let presentation = Arc::new(PresentationEffectExecutor::new(
        hotkeys,
        Arc::new(PlatformAcceleratorValidator),
        Arc::new(RustI18nLocaleSink),
        widget.clone(),
        Arc::new(TauriTrayRefresher::<tauri::Wry>::new(app_handle.clone())),
    ));
    let executor = Arc::new(ApplicationEffectExecutor::new(
        Some(system_proxy.clone()),
        Arc::new(TracingLoggerRefresher::new(logger_reload)),
        Some(presentation),
    ));
    Ok((executor, widget, system_proxy))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn http_server_frontend<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> chimera_rpc::http::Frontend {
    use chimera_rpc::http::{Frontend, FrontendAssets};
    // Chimera uses Tauri's compile-time dev flag directly.
    if tauri::is_dev() {
        if let Some(url) = &app.config().build.dev_url {
            return Frontend::Dev(url.clone());
        }
    }
    struct TauriFrontendAssets<R: tauri::Runtime>(tauri::AssetResolver<R>);
    impl<R: tauri::Runtime> FrontendAssets for TauriFrontendAssets<R> {
        fn get(&self, path: &str) -> Option<(String, Vec<u8>)> {
            if !self
                .0
                .iter()
                .any(|(key, _)| key.as_ref().trim_start_matches('/') == path)
            {
                return None;
            }
            self.0
                .get(path.to_owned())
                .map(|asset| (asset.mime_type, asset.bytes))
        }
    }
    Frontend::Embedded(Arc::new(TauriFrontendAssets(app.asset_resolver())))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn build_pac(
    paths: &PathResolver,
    new: impl FnOnce(
        camino::Utf8PathBuf,
    ) -> Result<HttpPacBackend, chimera_contracts::system_proxy::PacError>,
) -> Result<HttpPacBackend, Error> {
    new(paths.cache_dir().join("pac.js")).context(BuildPacSnafu)
}

pub(crate) fn build_sync_adapters(
    paths: &chimera_paths::PathResolver,
    bundle_metadata: chimera_contracts::bundle_metadata::BundleMetadata,
) -> chimera_core::client::sync::SyncAdapters {
    let http = chimera_net::policy::get_reqwest_client(
        0,
        &bundle_metadata,
        &chimera_os::system_proxy_source::OsSystemProxySource,
    )
    .unwrap_or_else(|error| {
        tracing::warn!("sync falls back to a default HTTP client: {error}");
        reqwest::Client::new()
    });
    chimera_core::client::sync::SyncAdapters {
        remote: Arc::new(chimera_sync_opendal::OpendalStoreFactory::new(http)),
        secrets: Arc::new(chimera_sync_opendal::FileSecretStore::new(
            paths
                .app_data_dir()
                .join("sync/credentials.json")
                .into_std_path_buf(),
        )),
    }
}
