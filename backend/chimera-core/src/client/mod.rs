//! Shared application facade over the already-composed actor owners.
//! Legacy desktop mutation orchestration is still supplied by the shell.
use self::{
    app_update::{AppUpdateClient, AppUpdateSnapshot},
    application::ApplicationClient,
    clash_config::ClashConfigClient,
    clash_info::ClashInfo,
    core_lifecycle::ports::CoreLifecyclePort,
    geo_mode::CoreModeSource,
    session_state::SessionStateClient,
    traffic::{SelectedProfile, SettingsRetention, SystemClock},
};
use crate::{
    actor_v2::{
        CoreClient as CoreClientV2, router::CoreStatusProjection, service_actor::ServiceClient,
        service_router::ServiceHostStatus,
    },
    geo::GeoIndexClient,
    traffic::{TrafficArgs, TrafficClient},
};
use anyhow::{Context as _, Result, anyhow};
use chimera_config::{
    application::{ApplicationSettings, ChimeraAppConfig, ReleaseChannel},
    clash::{
        config::{ClashConfig, ClashSettings},
        features::ConfigFeatures,
    },
    profile::{Profiles, ProxyGroupLayout},
};
use chimera_contracts::{
    bundle_metadata::BundleMetadata,
    net::{ChangelogHttp, DirectEgress, DirectEgressProbe, NetworkDiagnostics, StunServerTest},
    system_dns::SystemDnsCache,
};
use chimera_runtime_values::runtime_error::RuntimeError;
use std::sync::Arc;
use tokio::sync::watch;

pub mod activity;
pub mod agent_skills;
pub mod clash_api;
pub mod clash_info;
mod clash_streams;
mod error;

pub use error::{ClashReadError, CoreLogReadError, ProfileSyncReadError};
pub mod convergence;
pub mod core_catalog;
pub mod first_run;
pub mod rule_provider_content;

pub mod app_update;

pub mod traffic_frames;

mod candidate_inspection;
pub mod runtime_inspection;

pub mod artifact_snapshot;

pub mod runtime_build;

pub mod reconciler;
pub mod refused_changes;

mod core_run_intent;
pub mod core_spec;

pub mod core_lifecycle;

pub mod ports;
pub use ports::SessionPortResolver;
pub mod runtime;
mod runtime_error;
pub mod runtime_recovery;

pub mod logs;

pub mod frontend_events;
pub mod session_state;
pub mod storage;

pub mod core_events;
pub mod event_sink;
pub use event_sink::{StateChanged, UiEventSink};

pub mod application;
pub mod clash_config;

pub mod mutation_outcome;

pub mod profiles;

pub mod effects;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod system_proxy;

pub mod hotkey;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod sync;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod network_automation;

pub mod configuration;

pub mod configuration_observation;
pub mod configuration_status;

pub mod app_lifecycle;
pub mod composition;

pub mod direct_egress;
pub mod geo_mode;
pub mod traffic;

pub mod host_adapters;

pub mod application_operations;

pub mod clash_operations;

pub mod jobs;

// Compatibility for consumers of the earlier read-only module path.
pub mod profile_sync_summary {
    pub use super::jobs::{
        ProfileSyncSummary, SyncOutcomeKind, SyncRunPageSummary, SyncRunStateSummary,
        SyncRunSummary,
    };
}

pub mod configuration_mutations;

pub mod local_socket;

pub mod http_server;
pub mod remote_access;

mod profile_operations;
pub use profile_operations::auto_activation_failure_degradation;

use crate::state::mutation::MutationCoordinator;
struct MutationCoordinators {
    application: MutationCoordinator,
    clash: MutationCoordinator,
    profiles: MutationCoordinator,
}

impl MutationCoordinators {
    fn pending() -> Self {
        Self {
            application: MutationCoordinator::pending(),
            clash: MutationCoordinator::pending(),
            profiles: MutationCoordinator::pending(),
        }
    }
}

pub struct ClientSetupArgs<N, F> {
    pub activity: activity::ActivityLogClient,
    pub runtime_paths: runtime::RuntimePaths,
    pub logging: crate::client::logs::LoggingSetup,
    pub script_storage: Option<Arc<crate::script_storage::ScriptStorage>>,
    pub paths: chimera_paths::PathResolver,
    pub bundle_metadata: BundleMetadata,
    pub app_update_backend: Arc<dyn app_update::AppUpdateBackend>,
    pub app_update_events: Arc<dyn app_update::AppUpdateEventSink>,
    pub runtime_build: Arc<crate::client::runtime_build::RuntimeBuildService>,
    pub host_adapters: crate::client::host_adapters::ClientHostAdapters,
    pub self_proxy_port: Arc<dyn chimera_contracts::net::SelfProxyPortSource>,
    pub bridges: composition::LegacyBridgeSet,
    pub core_v2: CoreClientV2,
    pub service_v2: ServiceClient,
    pub core: Arc<dyn CoreLifecyclePort>,
    pub system_dns: Arc<dyn SystemDnsCache>,
    pub traffic_store: Option<Arc<dyn crate::traffic::TrafficOwnerFactory>>,
    pub jobs: chimera_jobs::JobsClient,
    pub shutdown: tokio_util::sync::CancellationToken,
    pub tasks: tokio_util::task::TaskTracker,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub effects: Arc<dyn effects::ports::ApplicationEffectsPort>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub window: Arc<dyn hotkey::ports::WindowControl>,

    pub ui_sink: Arc<dyn UiEventSink>,
    pub configuration_mutations: Arc<dyn configuration_mutations::ConfigurationMutations>,
    pub notifications: N,
    pub spawn_reconciler: F,
    pub sync_adapters: sync::SyncAdapters,
    pub direct_egress: Arc<dyn chimera_contracts::net::DirectEgressProbe>,
    pub geo_index: Arc<dyn crate::geo::CountryIndexSource>,
    pub node_entry_resolver: Arc<dyn chimera_contracts::node_probe::NodeEntryResolver>,
}

pub struct ClientParts {
    pub updater: Option<chimera_updater::UpdaterClient>,
    pub geo_index: Option<GeoIndexClient>,
    pub node_probe: Option<node_probe::NodeProbeClient>,
    pub paths: chimera_paths::PathResolver,
    pub activity: activity::ActivityLogClient,
    pub configuration_mutations: Option<Arc<dyn configuration_mutations::ConfigurationMutations>>,
    pub window: Option<Arc<dyn hotkey::ports::WindowControl>>,
    pub effects: Option<effects::actor::EffectsClient>,
    #[cfg(any(test, feature = "test-support"))]
    pub reconciler: Option<Arc<reconciler::facade::Handle>>,
    #[cfg(not(any(test, feature = "test-support")))]
    pub reconciler: Arc<reconciler::facade::Handle>,
    #[cfg(not(any(test, feature = "test-support")))]
    runtime_host: Arc<crate::actor_v2::local_runtime::LocalRuntimeHost>,
    pub script_storage: Option<Arc<crate::script_storage::ScriptStorage>>,
    pub runtime_build: Option<Arc<runtime_build::RuntimeBuildService>>,
    pub profile_fs: Arc<dyn crate::state::profiles::ports::ProfileFsPort>,
    pub profile_paths: chimera_profile_io::fs_service::ProfileFileService,
    pub ui_sink: Arc<dyn event_sink::UiEventSink>,
    pub application: ApplicationClient,
    pub session_state: SessionStateClient,
    pub app_updater: Option<AppUpdateClient>,
    pub changelog_http: Option<Arc<dyn ChangelogHttp>>,
    pub network_diagnostics: Arc<dyn NetworkDiagnostics>,
    pub core_versions: Arc<dyn chimera_contracts::core_version::CoreVersionReader>,
    pub rule_provider_files: Arc<dyn chimera_contracts::rule_providers::RuleProviderFilePort>,
    pub icons: crate::service::icon::IconService,
    pub bundle_metadata: Option<BundleMetadata>,
    #[cfg(any(test, feature = "test-support"))]
    pub core_api: Option<CoreClientV2>,
    #[cfg(not(any(test, feature = "test-support")))]
    pub core_api: CoreClientV2,
    pub service: ServiceClient,
    pub core: Arc<dyn CoreLifecyclePort>,
    pub shutdown: tokio_util::sync::CancellationToken,
    pub tasks: tokio_util::task::TaskTracker,
    pub app_logs: chimera_logging::LogsClient,
    pub service_logs: Arc<dyn logs::ServiceLogsPort>,
    pub frontend_log: Arc<dyn frontend_events::FrontendLogSink>,
    pub streams: crate::clash::ws::StreamsClient,
    pub streams_shutdown: tokio_util::sync::CancellationToken,
    pub proxies: crate::proxies::ProxiesClient,
    #[cfg(not(any(test, feature = "test-support")))]
    pub profiles: profiles::ProfilesClient,
    #[cfg(any(test, feature = "test-support"))]
    pub typed_profiles: Option<profiles::ProfilesClient>,
    pub system_dns: Arc<dyn SystemDnsCache>,
    pub clash_config: ClashConfigClient,
    pub direct_egress: Arc<dyn DirectEgressProbe>,
}

#[derive(Clone)]
pub struct ChimeraClient {
    inner: Arc<ChimeraClientInner>,
}

#[derive(Clone)]
pub struct WeakChimeraClient(std::sync::Weak<ChimeraClientInner>);

impl WeakChimeraClient {
    #[must_use]
    pub fn upgrade(&self) -> Option<ChimeraClient> {
        self.0.upgrade().map(|inner| ChimeraClient { inner })
    }
}

type ProductProgress = dyn Fn(usize) -> Option<chimera_updater::UpdaterSummary> + Send + Sync;
struct ChimeraClientInner {
    #[cfg(any(test, feature = "test-support"))]
    ports: Option<Arc<SessionPortResolver>>,
    #[cfg(not(any(test, feature = "test-support")))]
    ports: Arc<SessionPortResolver>,
    network_automation: std::sync::OnceLock<network_automation::NetworkAutomationClient>,
    product_progress: std::sync::OnceLock<Arc<ProductProgress>>,
    variant_write: tokio::sync::Mutex<()>,
    updater: Option<chimera_updater::UpdaterClient>,
    sync: crate::sync::client::SyncClient,
    sync_status: Arc<sync::SyncStatusHub>,
    paths: chimera_paths::PathResolver,
    activity: activity::ActivityLogClient,
    remote_access: std::sync::OnceLock<remote_access::RemoteAccessClient>,
    remote_auth: std::sync::OnceLock<remote_access::RemoteAccessAuthClient>,
    local_networks:
        std::sync::OnceLock<Arc<dyn chimera_contracts::local_networks::LocalNetworkSource>>,
    configuration_mutations: Option<Arc<dyn configuration_mutations::ConfigurationMutations>>,
    window: Option<Arc<dyn hotkey::ports::WindowControl>>,
    effects: Option<effects::actor::EffectsClient>,
    core: Arc<dyn CoreLifecyclePort>,
    #[cfg(not(any(test, feature = "test-support")))]
    core_api: CoreClientV2,
    #[cfg(any(test, feature = "test-support"))]
    core_api: FixtureCoreApi,
    #[cfg(any(test, feature = "test-support"))]
    runtime_host: Option<Arc<crate::actor_v2::local_runtime::LocalRuntimeHost>>,
    #[cfg(not(any(test, feature = "test-support")))]
    runtime_host: Arc<crate::actor_v2::local_runtime::LocalRuntimeHost>,
    reconciler: reconciler::RuntimeReconcilerClient,
    script_storage: Option<Arc<crate::script_storage::ScriptStorage>>,
    runtime_build: Option<Arc<runtime_build::RuntimeBuildService>>,
    profile_fs: Arc<dyn crate::state::profiles::ports::ProfileFsPort>,
    profile_paths: chimera_profile_io::fs_service::ProfileFileService,
    ui_sink: Arc<dyn event_sink::UiEventSink>,
    application: ApplicationClient,
    session_state: SessionStateClient,
    app_updater: Option<AppUpdateClient>,
    changelog_http: Option<Arc<dyn ChangelogHttp>>,
    network_diagnostics: Arc<dyn NetworkDiagnostics>,
    core_versions: Arc<dyn chimera_contracts::core_version::CoreVersionReader>,
    rule_provider_files: Arc<dyn chimera_contracts::rule_providers::RuleProviderFilePort>,
    rule_provider_cache: Arc<rule_provider_content::RuleProviderContentCache>,
    icons: crate::service::icon::IconService,
    bundle_metadata: Option<BundleMetadata>,

    shutdown: tokio_util::sync::CancellationToken,
    tasks: tokio_util::task::TaskTracker,
    app_logs: chimera_logging::LogsClient,
    service_logs: Arc<dyn logs::ServiceLogsPort>,
    frontend_log: Arc<dyn frontend_events::FrontendLogSink>,
    core_logs: crate::logs::query::CoreLogReader,
    streams: crate::clash::ws::StreamsClient,
    streams_shutdown: tokio_util::sync::CancellationToken,
    proxies: crate::proxies::ProxiesClient,
    #[cfg(not(any(test, feature = "test-support")))]
    profiles: profiles::ProfilesClient,
    #[cfg(any(test, feature = "test-support"))]
    typed_profiles: Option<profiles::ProfilesClient>,
    system_dns: Arc<dyn SystemDnsCache>,
    traffic: Option<TrafficClient>,
    local_source: Arc<traffic::LocalSourceCache>,
    node_probe: Option<node_probe::NodeProbeClient>,
    geo_index: Option<GeoIndexClient>,
    clash_config: ClashConfigClient,
    direct_egress: Arc<dyn DirectEgressProbe>,
}

impl Drop for ChimeraClientInner {
    fn drop(&mut self) {
        self.streams_shutdown.cancel();
    }
}

struct CoreInstaller {
    updates: AppUpdateClient,
    versions: Arc<dyn chimera_contracts::core_version::CoreVersionReader>,
    runtime: Arc<reconciler::facade::Handle>,
    installer: Arc<dyn chimera_contracts::core_install::managed::BinaryInstaller>,
}
#[async_trait::async_trait]
impl chimera_updater::CoreUpdateInstaller for CoreInstaller {
    async fn install(&self, artifact: chimera_updater::PreparedCoreBinary) -> anyhow::Result<()> {
        let result = self
            .runtime
            .call_as(
                chimera_core_manager::OperationId::generate(),
                reconciler::Command::ReplaceCoreBinary(core_lifecycle::ports::PreparedCoreBinary {
                    target: artifact.target,
                    source: artifact.source.clone(),
                    destination: Default::default(),
                    staging: artifact.staging.clone(),
                    progress: artifact.progress.clone(),
                    managed: Some(Box::new(core_lifecycle::ports::ManagedInstall {
                        candidate: artifact,
                        installer: self.installer.clone(),
                        versions: self.versions.clone(),
                    })),
                }),
            )
            .await
            .map(|output| match output {
                reconciler::Output::Unit => (),
                _ => unreachable!(),
            });
        self.updates.recheck_core();
        result
    }
}

impl ChimeraClient {
    pub async fn try_new<N, F, Fut, T>(args: ClientSetupArgs<N, F>) -> Result<(Self, T)>
    where
        N: effects::ports::CommitNotifications,
        F: FnOnce(
            ApplicationClient,
            ClashConfigClient,
            profiles::ProfilesClient,
            Arc<dyn effects::ports::CommitNotifications>,
        ) -> Fut,
        Fut: std::future::Future<
                Output = Result<(
                    Arc<reconciler::facade::Handle>,
                    Arc<dyn crate::state::mutation::ports::RuntimeGate>,
                    T,
                )>,
            >,
    {
        let ClientSetupArgs {
            activity,
            runtime_paths,
            logging,
            script_storage,
            paths,
            bundle_metadata,
            app_update_backend,
            app_update_events,
            runtime_build,
            host_adapters,
            self_proxy_port,
            bridges,
            core_v2,
            service_v2,
            core,
            system_dns,
            traffic_store,
            jobs,
            shutdown,
            tasks,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            effects,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            window,
            ui_sink,
            configuration_mutations,
            notifications,
            spawn_reconciler,
            sync_adapters,
            direct_egress,
            geo_index,
            node_entry_resolver,
        } = args;
        #[cfg(not(any(test, feature = "test-support")))]
        let runtime_host = core
            .runtime_host()
            .ok_or_else(|| anyhow::anyhow!("Core runtime owner is required for desktop startup"))?;
        let mutations = MutationCoordinators::pending();
        runtime_paths
            .cleanup_stale_candidates(std::time::Duration::from_secs(24 * 60 * 60))
            .await
            .context("clean up stale runtime candidates")?;
        let typed = composition::new_typed_config_clients(
            &paths,
            &bridges,
            bundle_metadata.release_channel,
            &mutations,
            shutdown.clone(),
        )
        .await?;
        let file_ports = (host_adapters.profile_files)(self_proxy_port.clone());
        let content_lock = crate::state::mutation::ProfileContentLock::default();
        let typed_profiles = profiles::ProfilesClient::new_with_jobs_and_policy(
            Arc::new(mutations.profiles.clone()),
            content_lock,
            paths.profiles_path(),
            jobs.clone(),
            file_ports.fs.clone(),
            file_ports.fetcher,
            file_ports.materialization,
            host_adapters.allow_external_profiles,
            Some(Arc::new(activity.reporter(activity::Producer::Profiles))),
            shutdown.child_token(),
            &tasks,
        )
        .await?;
        let observers = composition::spawn_runtime_observers(
            activity.reporter(activity::Producer::Effects),
            logging,
            &typed.application.load().state,
            &typed.clash_config.load().state,
            core_v2.clone(),
            shutdown.clone(),
            &tasks,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            effects,
        )
        .await?;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let notifications = (observers.effects.clone(), notifications);
        let sync_dirty = crate::sync::SyncDirty::default();
        let commit_notifications = Arc::new(crate::sync::DirtyCommitNotifications::new(
            Arc::new(notifications),
            sync_dirty.clone(),
        ));
        // The host installs the candidate checker before returning the gate.
        let (reconciler, gate, host) = spawn_reconciler(
            typed.application.clone(),
            typed.clash_config.clone(),
            typed_profiles.clone(),
            commit_notifications.clone(),
        )
        .await?;
        let outcomes: Arc<dyn crate::state::mutation::ports::OutcomeRecord> =
            Arc::new(mutations.application.1.clone());
        mutations.application.connect_with_outcomes(
            commit_notifications.clone(),
            gate.clone(),
            outcomes.clone(),
        );
        mutations.clash.connect_with_outcomes(
            commit_notifications.clone(),
            gate.clone(),
            outcomes.clone(),
        );
        mutations
            .profiles
            .connect_with_outcomes(commit_notifications, gate, outcomes);
        let handoff = reconciler.handoff();
        let owners = composition::spawn_application_observers(
            Arc::new(reconciler::CoreUpgradeGate {
                handoff,
                application: typed.application.clone(),
                core: core.clone(),
                reader: host_adapters.core_versions.clone(),
            }),
            Arc::new(typed.session_state.clone()),
            activity.reporter(activity::Producer::AppUpdate),
            core_v2.clone(),
            &typed.application.load().state,
            bundle_metadata.clone(),
            app_update_backend,
            app_update_events,
            shutdown.clone(),
            &tasks,
        )
        .await?;
        let mut application_settings = typed.application.subscribe_settings_changes();
        let mode = activity.reporter(activity::Producer::Mode);
        mode.service_mode(application_settings.borrow().enable_service_mode);
        let preference = activity.clone();
        preference.notifications(application_settings.borrow().enable_activity_notifications);
        let settings_updater = owners.app_updater.clone();
        let settings_shutdown = shutdown.child_token();
        let installed_channel = bundle_metadata.release_channel;
        tasks.spawn(async move {
            loop {
                tokio::select! {
                    () = settings_shutdown.cancelled() => break,
                    changed = application_settings.changed() => {
                        if changed.is_err() {
                            break;
                        }
                        let config = application_settings.borrow_and_update().clone();
                        mode.service_mode(config.enable_service_mode);
                        preference.notifications(config.enable_activity_notifications);
                        settings_updater.configure(app_update::AppUpdateSettings {
                            channel: config.release_channel.unwrap_or(installed_channel),
                            sources: config.update_sources,
                            auto_check: config.enable_auto_check_update,
                            auto_download: config.enable_auto_download_update,
                        });
                    }
                }
            }
        });
        let geo_index = GeoIndexClient::spawn(
            crate::geo::GeoIndexArgs {
                source: geo_index,
                mode_source: Arc::new(CoreModeSource::new(core_v2.clone())),
            },
            shutdown.child_token(),
            &tasks,
        )
        .await
        .context("start geography index")?;
        let node_probe = node_probe::NodeProbeClient::spawn(
            core_v2.clone(),
            node_entry_resolver,
            geo_index.subscribe(),
            shutdown.child_token(),
            &tasks,
        )
        .await
        .context("start node probe")?;
        let local_source = Arc::new(traffic::LocalSourceCache::new(
            typed.application.clone(),
            typed.clash_config.clone(),
        ));
        let traffic = match traffic_store {
            Some(store) => {
                let args = TrafficArgs {
                    store,
                    profiles: Arc::new(SelectedProfile::new(typed_profiles.snapshot_handle())),
                    retention: Arc::new(SettingsRetention::new(typed.application.clone())),
                    clock: Arc::new(SystemClock),
                    frames: observers.streams.subscribe_connection_frames(),
                    geo: geo_index.subscribe(),
                    geo_mode_source: Some(Arc::new(CoreModeSource::new(core_v2.clone()))),
                    geo_mode_refresh: Some(geo_index.clone()),
                    local_source: local_source.clone(),
                };
                match crate::traffic::spawn(args, shutdown.child_token(), &tasks).await {
                    Ok(client) => Some(client),
                    Err(error) => {
                        tracing::warn!("traffic recording is disabled: {error:#}");
                        None
                    }
                }
            }
            None => None,
        };
        let sync_status = Arc::new(sync::SyncStatusHub::observed(
            activity.reporter(activity::Producer::Sync),
        ));
        let sync = crate::client::sync::SyncSetup {
            paths: &paths,
            jobs,
            dirty: sync_dirty,
            application: typed.application.clone(),
            clash: typed.clash_config.clone(),
            profiles: typed_profiles.clone(),
            adapters: Some(sync_adapters),
            hub: sync_status.clone(),
            shutdown: shutdown.child_token(),
        }
        .spawn(&tasks)
        .await?;
        let updater = chimera_updater::UpdaterClient::spawn(
            Some(Arc::new(
                activity.reporter(activity::Producer::CoreDownload),
            )),
            Arc::new(chimera_updater::HttpUpdaterBackend::new(
                paths.clone(),
                self_proxy_port.clone(),
                bundle_metadata,
            )),
            Arc::new(CoreInstaller {
                updates: owners.app_updater.clone(),
                runtime: reconciler.clone(),
                installer: host_adapters.managed_installer,
                versions: host_adapters.core_versions.clone(),
            }),
            shutdown.child_token(),
            &tasks,
        )
        .await?;
        let client = Self::with_owners(
            ClientParts {
                updater: Some(updater),
                geo_index: Some(geo_index),
                node_probe: Some(node_probe),
                paths: paths.clone(),
                activity,
                configuration_mutations: Some(configuration_mutations),
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                window: Some(window),
                #[cfg(any(target_os = "android", target_os = "ios"))]
                window: None,
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                effects: Some(observers.effects),
                #[cfg(any(target_os = "android", target_os = "ios"))]
                effects: None,
                #[cfg(any(test, feature = "test-support"))]
                reconciler: Some(reconciler),
                #[cfg(not(any(test, feature = "test-support")))]
                reconciler,
                #[cfg(not(any(test, feature = "test-support")))]
                runtime_host,
                script_storage,
                runtime_build: Some(runtime_build),
                profile_fs: file_ports.fs,
                profile_paths: chimera_profile_io::fs_service::ProfileFileService::new(
                    paths.clone(),
                ),
                ui_sink,
                application: typed.application,
                session_state: typed.session_state,
                clash_config: typed.clash_config,
                app_updater: Some(owners.app_updater),
                changelog_http: Some((host_adapters.changelog_http)(self_proxy_port)),
                network_diagnostics: host_adapters.network_diagnostics,
                core_versions: host_adapters.core_versions,
                rule_provider_files: host_adapters.rule_provider_files,
                icons: crate::service::icon::IconService::new(
                    paths.clone(),
                    host_adapters.icon_fetcher,
                ),
                bundle_metadata: Some(bundle_metadata),
                #[cfg(any(test, feature = "test-support"))]
                core_api: Some(core_v2.clone()),
                #[cfg(not(any(test, feature = "test-support")))]
                core_api: core_v2.clone(),
                service: service_v2,
                core,
                shutdown: shutdown.clone(),
                tasks: tasks.clone(),
                app_logs: observers.app_logs,
                service_logs: observers.service_logs,
                frontend_log: observers.frontend_log,
                streams: observers.streams,
                streams_shutdown: observers.streams_shutdown,
                proxies: owners.proxies,
                #[cfg(not(any(test, feature = "test-support")))]
                profiles: typed_profiles,
                #[cfg(any(test, feature = "test-support"))]
                typed_profiles: Some(typed_profiles),
                system_dns,
                direct_egress,
            },
            local_source,
            traffic,
            sync,
            sync_status,
        );
        if let Some(environment) = host_adapters.network_environment {
            let automation = Self::spawn_network_automation(
                client.activity_log().reporter(activity::Producer::Network),
                environment,
                client.application(),
                client.downgrade(),
                &shutdown,
                &tasks,
            )
            .await?;
            anyhow::ensure!(
                client.inner.network_automation.set(automation).is_ok(),
                "network automation already started"
            );
        }
        Ok((client, host))
    }
    async fn spawn_network_automation(
        activity: activity::ActivityReporter,
        environment: Arc<dyn chimera_contracts::network_environment::NetworkEnvironmentPort>,
        application: &ApplicationClient,
        client: WeakChimeraClient,
        shutdown: &tokio_util::sync::CancellationToken,
        tasks: &tokio_util::task::TaskTracker,
    ) -> std::result::Result<network_automation::NetworkAutomationClient, network_automation::Error>
    {
        let mut settings = application.subscribe_settings_changes();
        // The borrow guard is not `Send`, so it must not live across the spawn's await.
        let policy = settings.borrow_and_update().network_automation.clone();
        let automation = network_automation::NetworkAutomationClient::spawn(
            network_automation::NetworkAutomationArgs {
                activity: Some(activity),
                environment,
                switches: Arc::new(network_automation::ConfigCaptureSwitches { client }),
                policy,
                schedule_polls: true,
                shutdown: shutdown.child_token(),
            },
            tasks,
        )
        .await?;

        let (policies, token) = (automation.clone(), shutdown.child_token());
        tasks.spawn(async move {
            loop {
                tokio::select! {
                    () = token.cancelled() => break,
                    changed = settings.changed() => {
                        if changed.is_err() {
                            break;
                        }
                        let policy = settings.borrow_and_update().network_automation.clone();
                        policies.set_policy(policy);
                    }
                }
            }
        });

        Ok(automation)
    }
}

impl ChimeraClient {
    /// The agent skills `core`'s release archive ships, which the core updater keeps
    /// in the core's data directory for agents to link.
    pub async fn core_agent_skills(
        &self,
        core: chimera_config::application::ClashCore,
    ) -> Vec<agent_skills::CoreAgentSkill> {
        agent_skills::core_agent_skills(&self.inner.paths, core).await
    }

    /// Safe agent skill availability summary without exposing host directories.
    pub async fn core_agent_skills_summary(
        &self,
        core: chimera_config::application::ClashCore,
    ) -> Vec<agent_skills::CoreAgentSkillSummary> {
        self.core_agent_skills(core)
            .await
            .iter()
            .map(agent_skills::CoreAgentSkillSummary::from)
            .collect()
    }

    fn rule_provider_files(
        &self,
    ) -> &Arc<dyn chimera_contracts::rule_providers::RuleProviderFilePort> {
        &self.inner.rule_provider_files
    }

    fn rule_provider_cache(&self) -> &Arc<rule_provider_content::RuleProviderContentCache> {
        &self.inner.rule_provider_cache
    }

    fn activity_log(&self) -> &activity::ActivityLogClient {
        &self.inner.activity
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn with_parts(parts: ClientParts) -> Self {
        let local_source = Arc::new(traffic::LocalSourceCache::new(
            parts.application.clone(),
            parts.clash_config.clone(),
        ));
        Self::with_owners(
            parts,
            local_source,
            None,
            crate::sync::client::SyncClient::unsupported(),
            Default::default(),
        )
    }
    fn with_owners(
        parts: ClientParts,
        local_source: Arc<traffic::LocalSourceCache>,
        traffic: Option<TrafficClient>,
        sync: crate::sync::client::SyncClient,
        sync_status: Arc<sync::SyncStatusHub>,
    ) -> Self {
        #[cfg(any(test, feature = "test-support"))]
        let runtime_host = parts.core.runtime_host();
        #[cfg(not(any(test, feature = "test-support")))]
        let runtime_host = parts.runtime_host;
        #[cfg(any(test, feature = "test-support"))]
        let session = runtime_host
            .as_ref()
            .map(|host| host.preparation_session())
            .or_else(|| parts.core.runtime_preparation_session());
        Self {
            inner: Arc::new(ChimeraClientInner {
                network_automation: Default::default(),
                sync,
                sync_status,
                paths: parts.paths,
                remote_access: std::sync::OnceLock::new(),
                remote_auth: std::sync::OnceLock::new(),
                local_networks: std::sync::OnceLock::new(),
                configuration_mutations: parts.configuration_mutations,
                window: parts.window,
                effects: parts.effects,
                #[cfg(any(test, feature = "test-support"))]
                ports: session.map(|session| session.ports),
                #[cfg(not(any(test, feature = "test-support")))]
                ports: runtime_host.preparation_session().ports,
                reconciler: reconciler::RuntimeReconcilerClient::new(
                    #[cfg(not(any(test, feature = "test-support")))]
                    parts.core_api.observer(),
                    #[cfg(not(any(test, feature = "test-support")))]
                    runtime_host.preparation_session().snapshot_store(),
                    #[cfg(any(test, feature = "test-support"))]
                    parts.core_api.as_ref().map(CoreClientV2::observer),
                    parts.service,
                    parts.reconciler,
                ),
                #[cfg(not(any(test, feature = "test-support")))]
                core_api: parts.core_api,
                #[cfg(any(test, feature = "test-support"))]
                core_api: FixtureCoreApi {
                    router: parts.core_api,
                    port: parts.core.clone(),
                },
                runtime_host,
                core: parts.core,
                script_storage: parts.script_storage,
                runtime_build: parts.runtime_build,
                profile_fs: parts.profile_fs,
                profile_paths: parts.profile_paths,
                ui_sink: parts.ui_sink,
                application: parts.application,
                session_state: parts.session_state,
                app_updater: parts.app_updater,
                changelog_http: parts.changelog_http,
                network_diagnostics: parts.network_diagnostics,
                core_versions: parts.core_versions,
                rule_provider_files: parts.rule_provider_files,
                rule_provider_cache: Arc::new(
                    rule_provider_content::RuleProviderContentCache::default(),
                ),
                icons: parts.icons,
                bundle_metadata: parts.bundle_metadata,

                activity: parts.activity,
                updater: parts.updater,
                product_progress: Default::default(),
                variant_write: Default::default(),
                shutdown: parts.shutdown,
                tasks: parts.tasks,
                app_logs: parts.app_logs,
                service_logs: parts.service_logs,
                frontend_log: parts.frontend_log,
                core_logs: crate::logs::query::CoreLogReader::new(parts.streams.core_logs()),
                streams: parts.streams,
                streams_shutdown: parts.streams_shutdown,
                proxies: parts.proxies,
                #[cfg(not(any(test, feature = "test-support")))]
                profiles: parts.profiles,
                #[cfg(any(test, feature = "test-support"))]
                typed_profiles: parts.typed_profiles,
                system_dns: parts.system_dns,
                clash_config: parts.clash_config,
                direct_egress: parts.direct_egress,

                local_source,
                traffic,
                node_probe: parts.node_probe,
                geo_index: parts.geo_index,
            }),
        }
    }

    fn configuration_mutations(
        &self,
    ) -> Result<&dyn configuration_mutations::ConfigurationMutations> {
        anyhow::ensure!(!self.shutdown().is_cancelled(), "client is shutting down");
        self.inner
            .configuration_mutations
            .as_deref()
            .context("configuration mutations are unavailable on this host")
    }

    fn window_control(&self) -> Option<&dyn hotkey::ports::WindowControl> {
        self.inner.window.as_deref()
    }

    /// Real actor handle supplied by the composition root. Only isolated
    /// read-only facade fixtures may omit it.
    pub fn runtime_reconciler(&self) -> &reconciler::RuntimeReconcilerClient {
        &self.inner.reconciler
    }

    pub fn reconciler(&self) -> Option<&Arc<reconciler::facade::Handle>> {
        #[cfg(any(test, feature = "test-support"))]
        return self.inner.reconciler.lifecycle();
        #[cfg(not(any(test, feature = "test-support")))]
        Some(self.inner.reconciler.lifecycle())
    }

    /// Saves geometry for a window kind and waits for the commit.
    pub async fn save_window_geometry(
        &self,
        label: &str,
        geometry: chimera_config::state::window::WindowState,
    ) -> Result<()> {
        self.inner
            .session_state
            .save_window(label, geometry)
            .await?;
        Ok(())
    }

    /// Returns the last saved geometry for a window kind.
    pub fn detached_sections(
        &self,
    ) -> std::collections::BTreeSet<chimera_config::application::NavigationSection> {
        self.inner.session_state.detached_sections()
    }

    /// Queues a record of whether a page is in a window of its own; nothing
    /// waits for it.
    pub fn queue_section_detached(
        &self,
        section: chimera_config::application::NavigationSection,
        detached: bool,
    ) -> Result<()> {
        self.inner
            .session_state
            .queue_section_detached(section, detached)?;
        Ok(())
    }
    pub fn window_geometry(
        &self,
        label: &str,
    ) -> Option<chimera_config::state::window::WindowState> {
        self.inner.session_state.window_geometry(label)
    }

    /// Queues a geometry save for a window kind.
    pub fn queue_window_geometry_save(
        &self,
        label: &str,
        geometry: chimera_config::state::window::WindowState,
    ) -> Result<()> {
        self.inner
            .session_state
            .queue_window_save(label, geometry)?;
        Ok(())
    }

    pub async fn get_core_version(
        &self,
        core: chimera_config::application::ClashCore,
    ) -> std::result::Result<String, RuntimeError> {
        snafu::ResultExt::context(
            self.inner.core_versions.read(core).await,
            chimera_runtime_values::runtime_error::ReadCoreVersionSnafu,
        )
    }

    pub async fn reconcile_core(&self) -> Result<()> {
        self.inner.reconciler.reconcile_core().await
    }
    pub async fn start_core(&self) -> Result<()> {
        self.reconcile_core().await
    }
    /// Explicitly stops the proxy core and persists the stopped intent in `application.yaml`.
    pub async fn stop_core(&self) -> Result<()> {
        self.inner.reconciler.stop_core().await
    }
    pub async fn shutdown_core(&self) -> Result<()> {
        self.inner.reconciler.shutdown().await
    }
    /// Notify the existing presentation owner after a tray icon write.
    pub fn request_tray_refresh(&self) -> Result<()> {
        anyhow::ensure!(!self.shutdown().is_cancelled(), "client is shutting down");
        self.inner
            .effects
            .as_ref()
            .context("effects owner is not connected")?
            .request_tray_refresh()
            .map_err(Into::into)
    }

    /// Notify the presentation owner after a widget icon write.
    pub fn request_widget_logo_refresh(&self) -> Result<()> {
        anyhow::ensure!(!self.shutdown().is_cancelled(), "client is shutting down");
        self.inner
            .effects
            .as_ref()
            .context("effects owner is not connected")?
            .request_widget_logo_refresh()
            .map_err(Into::into)
    }

    pub async fn retry_configuration_runtime(&self) -> Result<()> {
        anyhow::ensure!(!self.shutdown().is_cancelled(), "client is shutting down");
        self.inner.reconciler.retry_runtime().await
    }
    fn updater(&self) -> Result<&chimera_updater::UpdaterClient> {
        self.inner
            .updater
            .as_ref()
            .context("core updater unavailable")
    }
    pub async fn download_core_update(
        &self,
        core: chimera_config::application::ClashCore,
    ) -> Result<usize> {
        anyhow::ensure!(
            core.has_compatibility_policy(),
            "slot requires the product release channel"
        );
        self.updater()?
            .update(
                core,
                chimera_updater::CoreSelection {
                    installed: self
                        .inner
                        .core_versions
                        .resolve(core)
                        .await
                        .ok()
                        .map(|program| program.identity),
                    tags: self
                        .inner
                        .application
                        .snapshot()
                        .state
                        .core_variants
                        .get(&core)
                        .cloned(),
                    target: self.app_updater()?.target_policy().await?,
                },
            )
            .await
    }
    pub fn install_product_progress(&self, source: Arc<ProductProgress>) -> Result<()> {
        self.inner
            .product_progress
            .set(source)
            .map_err(|_| anyhow::anyhow!("duplicate product updater"))
    }
    pub async fn inspect_updater(&self, id: usize) -> Result<chimera_updater::UpdaterSummary> {
        if id >= 1usize << 31 {
            return self
                .inner
                .product_progress
                .get()
                .and_then(|source| source(id))
                .context("product update unavailable");
        }
        self.updater()?.inspect(id).await
    }
    pub async fn refresh_core_catalog(&self) -> Result<()> {
        self.updater()?.refresh().await
    }
    pub async fn replace_core_binary(
        &self,
        artifact: core_lifecycle::ports::PreparedCoreBinary,
    ) -> Result<()> {
        self.inner.reconciler.replace_binary(artifact).await
    }

    #[cfg(feature = "test-support")]
    pub fn test_set_reconciler(&mut self, reconciler: Arc<reconciler::facade::Handle>) {
        Arc::get_mut(&mut self.inner)
            .expect("one shared fixture owner")
            .reconciler
            .replace_lifecycle(reconciler);
    }

    pub fn downgrade(&self) -> WeakChimeraClient {
        WeakChimeraClient(Arc::downgrade(&self.inner))
    }
    pub(crate) fn clash_config_owner(&self) -> &ClashConfigClient {
        &self.inner.clash_config
    }
    pub fn application(&self) -> &ApplicationClient {
        &self.inner.application
    }
    pub fn session_state(&self) -> &SessionStateClient {
        &self.inner.session_state
    }
    pub fn runtime_transform_diagnostics(
        &self,
    ) -> anyhow::Result<Option<core_lifecycle::ports::RuntimeTransformDiagnostics>> {
        #[cfg(any(test, feature = "test-support"))]
        let Some(store) = self.inner.reconciler.snapshot_store() else {
            return self.core().runtime_transform_diagnostics();
        };
        #[cfg(not(any(test, feature = "test-support")))]
        let store = self.inner.reconciler.snapshot_store();
        Ok(store.runtime_transform_diagnostics())
    }

    pub(in crate::client) async fn active_runtime_receipt(
        &self,
    ) -> anyhow::Result<Option<Arc<crate::client::runtime::RuntimeApplyReceipt>>> {
        #[cfg(any(test, feature = "test-support"))]
        {
            if let (Some(runtime), Some(router)) = (&self.inner.runtime_host, self.core_api()) {
                return runtime.active_runtime_receipt(router).await;
            }

            return self.core().active_runtime_receipt().await;
        }
        #[cfg(not(any(test, feature = "test-support")))]
        self.inner
            .runtime_host
            .active_runtime_receipt(&self.inner.core_api)
            .await
    }
    pub(in crate::client) async fn observe_runtime_baseline(
        &self,
    ) -> anyhow::Result<crate::client::reconciler::workflow_mutation::KnownRuntimeState> {
        #[cfg(any(test, feature = "test-support"))]
        {
            if let (Some(runtime), Some(router)) = (&self.inner.runtime_host, self.core_api()) {
                return runtime.observe_runtime_baseline(router).await;
            }

            return self.core().observe_runtime_baseline().await;
        }
        #[cfg(not(any(test, feature = "test-support")))]
        self.inner
            .runtime_host
            .observe_runtime_baseline(&self.inner.core_api)
            .await
    }
    pub fn core_api(&self) -> Option<&CoreClientV2> {
        #[cfg(any(test, feature = "test-support"))]
        return self.inner.core_api.router.as_ref();
        #[cfg(not(any(test, feature = "test-support")))]
        Some(&self.inner.core_api)
    }
    pub fn core(&self) -> &Arc<dyn CoreLifecyclePort> {
        &self.inner.core
    }
    pub fn shutdown(&self) -> &tokio_util::sync::CancellationToken {
        &self.inner.shutdown
    }
    pub fn tasks(&self) -> &tokio_util::task::TaskTracker {
        &self.inner.tasks
    }
    pub fn proxies(&self) -> &crate::proxies::ProxiesClient {
        &self.inner.proxies
    }
    pub fn typed_profiles(&self) -> Option<&profiles::ProfilesClient> {
        #[cfg(not(any(test, feature = "test-support")))]
        return Some(&self.inner.profiles);
        #[cfg(any(test, feature = "test-support"))]
        self.inner.typed_profiles.as_ref()
    }
    #[cfg(feature = "test-support")]
    pub async fn test_shutdown_app_logs(&self) -> chimera_logging::LogResult<()> {
        self.inner.app_logs.shutdown().await
    }

    #[cfg(feature = "test-support")]
    pub fn test_set_core_api(&mut self, value: Option<CoreClientV2>) {
        let inner = Arc::get_mut(&mut self.inner).expect("one shared fixture owner");
        inner
            .reconciler
            .replace_core(value.as_ref().map(CoreClientV2::observer));
        inner.core_api.router = value;
    }
    #[cfg(feature = "test-support")]
    pub fn test_set_service_actor(&mut self, value: ServiceClient) {
        Arc::get_mut(&mut self.inner)
            .expect("one shared fixture owner")
            .reconciler
            .replace_service(value);
    }
    #[cfg(feature = "test-support")]
    #[cfg(feature = "test-support")]
    pub fn test_set_typed_profiles(&mut self, value: profiles::ProfilesClient) {
        Arc::get_mut(&mut self.inner)
            .expect("one shared fixture owner")
            .typed_profiles = Some(value);
    }

    #[cfg(feature = "test-support")]
    pub fn test_set_application(&mut self, value: ApplicationClient) {
        let inner = Arc::get_mut(&mut self.inner).expect("one shared fixture owner");
        inner.local_source = Arc::new(traffic::LocalSourceCache::new(
            value.clone(),
            inner.clash_config.clone(),
        ));
        inner.application = value;
    }

    pub async fn url_delay_test(&self, url: &str, expected_status: u16) -> Option<u64> {
        self.inner
            .network_diagnostics
            .url_delay_test(url, expected_status, self.clash_info().port)
            .await
    }

    pub async fn get_ipsb_asn(&self) -> anyhow::Result<serde_json::Value> {
        self.inner
            .network_diagnostics
            .get_ipsb_asn(self.clash_info().port)
            .await
    }

    pub async fn get_cached_icon(&self, url: &str) -> anyhow::Result<(String, bytes::Bytes)> {
        self.inner
            .icons
            .get_cached_icon(url, self.clash_info().port)
            .await
    }

    /// Snapshot of the existing configuration owners for local RPC recovery.
    pub fn configuration_status_snapshot(&self) -> Result<configuration::ConfigurationStatus> {
        let evictions = self.candidate_evictions();
        #[cfg(any(test, feature = "test-support"))]
        let status = self.inner.reconciler.reconciler_status()?;
        #[cfg(not(any(test, feature = "test-support")))]
        let status = self.inner.reconciler.reconciler_status();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let effects = self
            .inner
            .effects
            .as_ref()
            .context("effects owner is not connected")?
            .snapshot();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let effects = self
            .inner
            .effects
            .as_ref()
            .map(|effects| effects.snapshot())
            .unwrap_or_default();
        let profiles = self.profiles_client()?;
        let versions = configuration::SourceVersions {
            application: *self.application().load().version,
            clash: *self.inner.clash_config.load().version,
            session: self.session_state().snapshot().version,
            profiles: profiles.snapshot().revision(),
        };
        let mut snapshot = configuration_status::configuration_status(
            &status,
            &effects,
            profiles.sources(),
            versions,
        );
        self.filter_configuration_candidates(&mut snapshot, evictions);
        Ok(snapshot)
    }
    pub fn candidate_evictions(&self) -> u64 {
        self.inner
            .runtime_build
            .as_ref()
            .map_or(0, |build| build.candidates.evictions())
    }
    pub fn subscribe_refused_changes(
        &self,
    ) -> tokio::sync::watch::Receiver<refused_changes::RefusedChangesSnapshot> {
        self.application().mutations.1.subscribe()
    }
    pub fn subscribe_candidate_evictions(&self) -> Option<tokio::sync::watch::Receiver<u64>> {
        self.inner
            .runtime_build
            .as_ref()
            .map(|build| build.candidates.subscribe_evictions())
    }
    pub fn filter_configuration_candidates(
        &self,
        snapshot: &mut configuration::ConfigurationStatus,
        evictions: u64,
    ) {
        let refused = self.application().mutations.1.snapshot();
        snapshot.refused_changes = refused.entries().cloned().collect();
        snapshot.event_seq = snapshot.event_seq.saturating_add(refused.seq);
        if let Some(build) = &self.inner.runtime_build {
            configuration_status::filter_candidates(snapshot, &build.candidates);
        }
        snapshot.event_seq = snapshot.event_seq.saturating_add(evictions);
    }

    /// Install the authentication owner assembled from real host infrastructure.
    pub fn install_remote_auth(&self, owner: remote_access::RemoteAccessAuthClient) -> Result<()> {
        self.inner
            .remote_auth
            .set(owner)
            .map_err(|_| anyhow!("remote authentication owner already installed"))
    }

    /// Only the trusted host adapters use this client; no credential operation is exposed here over RPC.
    pub fn remote_auth(
        &self,
    ) -> Result<&remote_access::RemoteAccessAuthClient, remote_access::RemoteAuthError> {
        self.inner
            .remote_auth
            .get()
            .ok_or(remote_access::RemoteAuthError::OwnerStopped)
    }

    /// Install the sole remote-access writer after the composition root creates its listeners.
    pub fn install_remote_access(&self, owner: remote_access::RemoteAccessClient) -> Result<()> {
        self.inner
            .remote_access
            .set(owner)
            .map_err(|_| anyhow!("remote access owner already installed"))
    }

    pub fn install_local_networks(
        &self,
        source: Arc<dyn chimera_contracts::local_networks::LocalNetworkSource>,
    ) -> Result<()> {
        self.inner
            .local_networks
            .set(source)
            .map_err(|_| anyhow!("local network source already installed"))
    }

    pub async fn local_networks(&self) -> Result<Vec<chimera_config::application::LocalNetwork>> {
        let source = self
            .inner
            .local_networks
            .get()
            .ok_or_else(|| anyhow!("local network source unavailable"))?
            .clone();
        Ok(chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || source.networks()).await,
        ))
    }

    pub async fn http_server_status(
        &self,
    ) -> Result<http_server::HttpServerStatus, http_server::HttpServerControlError> {
        self.inner
            .remote_access
            .get()
            .ok_or(http_server::HttpServerControlError::ReadStatusUnsupported)?
            .status()
            .await
    }

    pub async fn http_launch_url(&self) -> anyhow::Result<Option<String>> {
        let Some(origin) = self.http_server_status().await?.url else {
            return Ok(None);
        };
        let issued = self.remote_auth()?.issue_launch_code().await?;
        Ok(Some(format!(
            "{}/?code={}",
            origin.trim_end_matches('/'),
            issued.code.expose_secret()
        )))
    }

    pub async fn remote_access_certificates(
        &self,
    ) -> anyhow::Result<Option<chimera_contracts::auth::RemoteAccessCertificates>> {
        use chimera_contracts::auth::{RemoteAccessCertificates, TlsCertificateDetails};
        let ders = self.remote_auth()?.tls_certificates().await?;
        let Some(authority) = ders.authority else {
            return Ok(None);
        };
        Ok(Some(RemoteAccessCertificates {
            authority: TlsCertificateDetails::parse(&authority)?,
            leaf: ders
                .leaf
                .as_deref()
                .map(TlsCertificateDetails::parse)
                .transpose()?,
        }))
    }

    pub async fn reset_remote_access_tls(
        &self,
    ) -> anyhow::Result<chimera_contracts::runtime::MutationOutcome<()>> {
        let owner = self
            .inner
            .remote_access
            .get()
            .ok_or(remote_access::SetRemoteAccessError::OwnerStopped)?;
        self.remote_auth()?.reset_tls().await?;
        Ok(owner.reconcile().await?)
    }

    pub async fn local_socket_status(
        &self,
    ) -> Result<local_socket::LocalSocketStatus, local_socket::LocalSocketControlError> {
        self.inner
            .remote_access
            .get()
            .ok_or(local_socket::LocalSocketControlError::ReadStatusUnsupported)?
            .local_socket_status()
            .await
    }

    /// Makes all configured listeners follow the committed settings, as at startup.
    pub async fn reconcile_remote_access(
        &self,
    ) -> std::result::Result<
        chimera_contracts::runtime::MutationOutcome<()>,
        remote_access::SetRemoteAccessError,
    > {
        self.inner
            .remote_access
            .get()
            .ok_or(remote_access::SetRemoteAccessError::OwnerStopped)?
            .reconcile()
            .await
    }

    pub async fn set_remote_access(
        &self,
        config: chimera_config::application::RemoteAccessConfig,
    ) -> Result<chimera_contracts::runtime::MutationOutcome<()>, remote_access::SetRemoteAccessError>
    {
        self.inner
            .remote_access
            .get()
            .ok_or(remote_access::SetRemoteAccessError::OwnerStopped)?
            .set(config)
            .await
    }

    /// Read the ref Core Actor's authoritative host and generation projection.
    /// The legacy CoreLifecyclePort remains a Chimera runtime-config adapter,
    /// not the owner of Core routing state.
    pub fn routed_core_status(&self) -> Option<CoreStatusProjection> {
        #[cfg(any(test, feature = "test-support"))]
        return self.inner.reconciler.core_status();
        #[cfg(not(any(test, feature = "test-support")))]
        Some(self.inner.reconciler.core_status())
    }

    pub fn subscribe_core_events(
        &self,
    ) -> Option<tokio::sync::broadcast::Receiver<CoreStatusProjection>> {
        #[cfg(any(test, feature = "test-support"))]
        return self.inner.reconciler.core_events();
        #[cfg(not(any(test, feature = "test-support")))]
        Some(self.inner.reconciler.core_events())
    }

    pub fn service_status(&self) -> ServiceHostStatus {
        self.inner.reconciler.service_status()
    }
    pub fn subscribe_service_events(&self) -> tokio::sync::watch::Receiver<ServiceHostStatus> {
        self.inner.reconciler.service_events()
    }
    pub async fn install_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler.install_service().await
    }
    pub async fn start_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler.start_service().await
    }
    pub async fn stop_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler.stop_service().await
    }
    pub async fn restart_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler.restart_service().await
    }
    pub async fn update_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler.update_service().await
    }
    pub async fn uninstall_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler.uninstall_service().await
    }
    pub fn spawn_tracked(
        &self,
        task: impl std::future::Future<Output = ()> + Send + 'static,
    ) -> bool {
        crate::client::app_lifecycle::spawn_tracked(&self.inner.shutdown, &self.inner.tasks, task)
    }

    pub fn streams(&self) -> &crate::clash::ws::StreamsClient {
        &self.inner.streams
    }

    pub fn profiles_client(&self) -> anyhow::Result<&profiles::ProfilesClient> {
        self.typed_profiles()
            .ok_or_else(|| anyhow!("typed ProfilesClient is not configured"))
    }

    pub async fn get_profiles(&self) -> anyhow::Result<Arc<Profiles>> {
        #[cfg(not(any(test, feature = "test-support")))]
        return Ok(self.inner.profiles.snapshot());
        #[cfg(any(test, feature = "test-support"))]
        Ok(self.profiles_client()?.snapshot())
    }

    /// How the proxy groups of the running profile are arranged, if the user
    /// arranged them.
    pub fn current_proxy_group_layout(&self) -> Option<ProxyGroupLayout> {
        let profiles = self.typed_profiles()?.snapshot();
        profiles
            .current
            .as_ref()
            .and_then(|current| profiles.proxy_group_layouts.get(current))
            .cloned()
    }

    /// The secret-free profile listing for read-only consumers. The full
    /// source document remains available through `get_profiles` for editors.
    pub fn get_profiles_listing(&self) -> anyhow::Result<chimera_config::profile::ProfilesListing> {
        Ok((&*self.profiles_client()?.snapshot()).into())
    }

    pub async fn get_transparent_proxy_status(
        &self,
    ) -> anyhow::Result<chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus>
    {
        Ok(self.inner.core_api.transparent_proxy_status().await?)
    }

    pub async fn get_app_config(&self) -> Result<ChimeraAppConfig> {
        Ok(self.inner.application.snapshot().state)
    }

    /// The committed application settings without PAC and latency URLs that may carry a
    /// credential.
    pub async fn get_app_settings(&self) -> Result<ApplicationSettings> {
        Ok((&self.inner.application.snapshot().state).into())
    }

    /// The committed application config, for boundary code that runs
    /// synchronously (window creation, window event handlers) and cannot await.
    pub fn app_config_snapshot(&self) -> ChimeraAppConfig {
        self.inner.application.snapshot().state
    }

    /// Which runtime keys the committed core selection actually supports.
    /// The same matrix is used by the config builder and the settings UI.
    pub fn config_features(&self) -> ConfigFeatures {
        self.inner
            .application
            .snapshot()
            .state
            .core
            .config_features()
    }

    fn app_updater(&self) -> anyhow::Result<&crate::client::app_update::AppUpdateClient> {
        self.inner
            .app_updater
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("application updater is unavailable"))
    }

    pub async fn get_app_update_state(&self) -> Result<AppUpdateSnapshot> {
        Ok(self.app_updater()?.state().await?)
    }

    pub async fn check_app_update(&self) -> Result<AppUpdateSnapshot> {
        Ok(self.app_updater()?.check().await?)
    }

    pub async fn download_app_update(&self) -> Result<AppUpdateSnapshot> {
        Ok(self.app_updater()?.download().await?)
    }

    pub async fn cancel_app_update_download(&self) -> Result<AppUpdateSnapshot> {
        Ok(self.app_updater()?.cancel_download().await?)
    }

    pub async fn install_app_update(&self) -> Result<AppUpdateSnapshot> {
        Ok(self.app_updater()?.install().await?)
    }

    pub async fn discard_app_update_package(&self) -> Result<AppUpdateSnapshot> {
        Ok(self.app_updater()?.discard().await?)
    }

    /// Release notes of the versions in `(from, to]`, newest first; `from == to`
    /// gives that version's own notes.
    pub async fn get_app_update_changelog(
        &self,
        from: &str,
        to: &str,
    ) -> Result<app_update::changelog::AppUpdateChangelog> {
        let sources = self
            .inner
            .application
            .snapshot()
            .state
            .update_sources
            .clone();
        Ok(app_update::changelog::resolve_changelog(
            self.inner
                .changelog_http
                .as_ref()
                .ok_or_else(|| anyhow!("application update changelog is unavailable"))?
                .as_ref(),
            &sources,
            from,
            to,
        )
        .await?)
    }

    pub fn installed_release_channel(&self) -> Option<chimera_config::application::ReleaseChannel> {
        self.inner
            .bundle_metadata
            .map(|metadata| metadata.release_channel)
    }

    pub fn release_channel(&self) -> Result<ReleaseChannel> {
        let metadata = self
            .inner
            .bundle_metadata
            .ok_or_else(|| anyhow!("application bundle metadata is unavailable"))?;
        Ok(metadata
            .release_channel
            .resolve(self.inner.application.snapshot().state.release_channel))
    }

    /// Dedicated host setting. General and system patches both reject this field.
    pub async fn set_activity_notifications(
        &self,
        enabled: bool,
    ) -> Result<chimera_runtime_values::runtime::MutationOutcome<()>> {
        let outcome = self
            .patch_app_config(chimera_config::application::ChimeraAppConfigPatch {
                enable_activity_notifications: Some(enabled),
                ..Default::default()
            })
            .await?;
        self.inner.activity.notifications(
            self.inner
                .application
                .snapshot()
                .state
                .enable_activity_notifications,
        );
        Ok(outcome)
    }

    pub async fn get_clash_config(&self) -> Result<ClashConfig> {
        Ok(self.inner.clash_config.snapshot().state)
    }

    /// The committed Clash settings without the controller secret and the web UI templates.
    pub async fn get_clash_settings(&self) -> Result<ClashSettings> {
        Ok((&self.inner.clash_config.snapshot().state).into())
    }

    pub fn session_ports(&self) -> Option<chimera_config::runtime::executor::ResolvedPortBindings> {
        #[cfg(any(test, feature = "test-support"))]
        return self.inner.ports.as_ref()?.confirmed();
        #[cfg(not(any(test, feature = "test-support")))]
        self.inner.ports.confirmed()
    }

    pub fn clash_info(&self) -> ClashInfo {
        #[cfg(any(test, feature = "test-support"))]
        if self.inner.ports.is_none() {
            return self.core().effective_clash_info();
        }
        ClashInfo::derive(
            self.session_ports().as_ref(),
            &self.inner.clash_config.snapshot().state,
        )
    }

    /// A fresh ref CoreActor projection for diagnostics that must not trust
    /// the legacy Facade's controller cache. The caller is responsible for
    /// checking host/generation before and after using a leased API client.
    pub async fn refreshed_routed_core_status(
        &self,
    ) -> Result<crate::actor_v2::router::CoreStatusProjection> {
        Ok(self.inner.core_api.refresh_status().await?)
    }

    pub async fn flush_system_dns_cache(&self) -> anyhow::Result<()> {
        let system_dns = self.inner.system_dns.clone();
        tokio::task::spawn_blocking(move || system_dns.flush())
            .await
            .context("system DNS cache flush task failed")??;
        Ok(())
    }
    pub fn desktop_effects(&self) -> Result<&effects::actor::EffectsClient> {
        self.inner
            .effects
            .as_ref()
            .context("effects owner is not connected")
    }
    pub async fn test_stun_server(&self, host: &str, port: u16) -> StunServerTest {
        self.inner.direct_egress.test_stun_server(host, port).await
    }

    pub async fn probe_direct_egress(&self) -> anyhow::Result<DirectEgress> {
        let geo = self.inner.geo_index.clone();
        Ok(crate::client::direct_egress::probe(
            &self.inner.local_source,
            self.inner.direct_egress.as_ref(),
            geo.as_ref(),
        )
        .await)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::core_lifecycle::status::{CoreStatusSnapshot, RunType};
    use chimera_config::application::ClashCore;
    use chimera_contracts::{
        net::{MockDirectEgressProbe, MockIconFetcher, MockNetworkDiagnostics},
        system_dns::MockSystemDnsCache,
    };
    use tokio_util::{sync::CancellationToken, task::TaskTracker};

    // The facade must not use the legacy lifecycle for status while the actual
    // ref CoreActor is present. No production owner is substituted.
    struct Port;
    #[async_trait::async_trait]
    impl CoreLifecyclePort for Port {
        fn effective_clash_info(&self) -> ClashInfo {
            ClashInfo {
                port: 17321,
                ..Default::default()
            }
        }
        async fn reconcile(&self, _: ClashConfig, _: ClashCore, _: RunType) -> Result<()> {
            panic!("read-only facade test must not reconcile")
        }
        async fn stop(&self) -> Result<()> {
            panic!("unexpected legacy stop")
        }
        async fn change_core(&self, _: ClashCore) -> Result<()> {
            panic!("unexpected legacy mutation")
        }
        async fn status(&self) -> Result<CoreStatusSnapshot> {
            panic!("legacy status must not be used")
        }
        fn recovery_notify(&self) -> Option<Arc<tokio::sync::Notify>> {
            None
        }
        async fn on_profile_change(&self, _: bool) {
            panic!("unexpected legacy mutation")
        }
    }

    mod recording_hotkeys {
        use super::*;
        use crate::client::configuration_mutations::ConfigurationMutations;
        use chimera_config::{
            application::ChimeraAppConfigPatch,
            clash::config::{ClashConfigPatch, overrides::ClashGuardOverridesPatch},
        };
        use chimera_contracts::runtime::{
            Degradation, DegradationPhase, DegradationReason, MutationOutcome,
        };

        #[derive(Default)]
        pub(super) struct RecordingMutations {
            pub(super) app: parking_lot::Mutex<Vec<ChimeraAppConfigPatch>>,
            pub(super) clash: parking_lot::Mutex<Vec<ClashConfigPatch>>,
            pub(super) overrides: parking_lot::Mutex<Vec<ClashGuardOverridesPatch>>,
        }
        #[async_trait::async_trait]
        impl ConfigurationMutations for RecordingMutations {
            async fn patch_application(
                &self,
                patch: ChimeraAppConfigPatch,
            ) -> Result<MutationOutcome<()>> {
                self.app.lock().push(patch);
                // A source commit with a deferred side effect must not cause a retry.
                Ok(MutationOutcome::from_parts(
                    (),
                    vec![Degradation {
                        phase: DegradationPhase::SystemEffect,
                        reason: DegradationReason::LegacyConfigurationFailure {
                            legacy_code: "test_degraded".into(),
                        },
                        message: "recorded degradation".into(),
                        retryable: true,
                    }],
                ))
            }
            async fn patch_clash(&self, patch: ClashConfigPatch) -> Result<MutationOutcome<()>> {
                self.clash.lock().push(patch);
                Ok(MutationOutcome::from_parts((), vec![]))
            }
            async fn patch_overrides(
                &self,
                patch: ClashGuardOverridesPatch,
            ) -> Result<MutationOutcome<()>> {
                self.overrides.lock().push(patch);
                Ok(MutationOutcome::from_parts((), vec![]))
            }
        }
    }

    async fn assert_hotkey_dispatch_uses_composed_ports(
        client: &ChimeraClient,
        mutations: &recording_hotkeys::RecordingMutations,
    ) {
        use crate::client::hotkey::ports::HotkeyAction;
        use chimera_config::clash::config::overrides::Mode;
        client
            .dispatch_hotkey_action(HotkeyAction::OpenOrCloseDashboard)
            .await
            .unwrap();

        let system_proxy = client.get_app_config().await.unwrap().enable_system_proxy;
        let tun = client.get_clash_config().await.unwrap().enable_tun_mode;
        for action in [
            HotkeyAction::ToggleSystemProxy,
            HotkeyAction::EnableSystemProxy,
            HotkeyAction::DisableSystemProxy,
            HotkeyAction::ToggleTunMode,
            HotkeyAction::EnableTunMode,
            HotkeyAction::DisableTunMode,
            HotkeyAction::ClashModeGlobal,
            HotkeyAction::ClashModeDirect,
            HotkeyAction::ClashModeScript,
        ] {
            client.dispatch_hotkey_action(action).await.unwrap();
        }
        assert!(
            client
                .dispatch_hotkey_action(HotkeyAction::ClashModeRule)
                .await
                .is_err()
        );
        assert_eq!(
            mutations
                .app
                .lock()
                .iter()
                .map(|patch| patch.enable_system_proxy)
                .collect::<Vec<_>>(),
            [Some(!system_proxy), Some(true), Some(false)]
        );
        assert_eq!(
            mutations
                .clash
                .lock()
                .iter()
                .map(|patch| patch.enable_tun_mode)
                .collect::<Vec<_>>(),
            [Some(!tun), Some(true), Some(false)]
        );
        assert_eq!(
            mutations
                .overrides
                .lock()
                .iter()
                .map(|patch| patch.mode)
                .collect::<Vec<_>>(),
            [Some(Mode::Global), Some(Mode::Direct), Some(Mode::Script)]
        );
        #[cfg(not(target_os = "linux"))]
        {
            assert!(
                client
                    .dispatch_hotkey_action(HotkeyAction::EnableTransparentProxy)
                    .await
                    .is_err()
            );
            assert_eq!(mutations.clash.lock().len(), 3);
        }
    }

    #[tokio::test]
    async fn shared_facade_owns_real_handles_and_weak_reference_does_not_extend_lifetime() {
        let temp = tempfile::tempdir().unwrap();
        let root = camino::Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).unwrap();
        let paths =
            chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"));
        let shutdown = CancellationToken::new();
        let streams_shutdown = shutdown.child_token();
        let tasks = TaskTracker::new();
        let core = CoreClientV2::spawn(crate::actor_v2::test_support::endpoint(
            "http://127.0.0.1:1/".into(),
        ))
        .await
        .unwrap();
        let logging = crate::client::logs::test_setup(
            paths.app_logs_dir().into_std_path_buf(),
            Box::new(crate::logs::UnavailableCoreLogStore("test".into())),
        );
        let app_logs = chimera_logging::LogsClient::start(logging.files, logging.clock)
            .await
            .unwrap();
        let logs = crate::logs::CoreLogsClient::spawn(
            logging.core,
            Default::default(),
            streams_shutdown.clone(),
            &tasks,
        )
        .await
        .unwrap();
        let streams = crate::clash::ws::StreamsClient::spawn(
            core.clone(),
            logs,
            chimera_config::clash::config::overrides::LogLevel::Info,
            streams_shutdown.clone(),
            &tasks,
        )
        .await
        .unwrap();
        let proxies = crate::proxies::ProxiesClient::spawn(core.clone(), shutdown.clone(), &tasks)
            .await
            .unwrap();
        let mut network = MockNetworkDiagnostics::new();
        network
            .expect_url_delay_test()
            .with(
                mockall::predicate::eq("https://example.test/"),
                mockall::predicate::eq(204),
                mockall::predicate::eq(17321),
            )
            .once()
            .returning(|_, _, _| Some(13));
        let mut dns = MockSystemDnsCache::new();
        dns.expect_flush().once().returning(|| Ok(()));
        struct TestEvents;
        impl crate::client::event_sink::UiEventSink for TestEvents {
            fn state_changed(&self, _: crate::client::event_sink::StateChanged) {}
        }
        let mutations = Arc::new(recording_hotkeys::RecordingMutations::default());
        let mut window = crate::client::hotkey::ports::MockWindowControl::new();
        window.expect_toggle_dashboard().once().returning(|| Ok(()));
        use chimera_contracts::core_version::CoreVersionError;
        let mut reader = chimera_contracts::core_version::MockCoreVersionReader::new();
        reader
            .expect_read()
            .withf(|core| *core == chimera_config::application::ClashCore::ChimeraClient)
            .times(1)
            .returning(|_| Ok("0.22.0".to_owned()));
        reader
            .expect_read()
            .withf(|core| *core == chimera_config::application::ClashCore::ClashRs)
            .times(1)
            .returning(|core| Err(CoreVersionError::CoreVersionNotReported { core }));
        let mut process = chimera_contracts::service::MockServiceProcessControl::new();
        process
            .expect_probe()
            .times(1)
            .returning(|| Err(chimera_contracts::service::ServiceCommandError::SessionEnding));
        let service = ServiceClient::spawn(
            Arc::new(process),
            Arc::new(crate::actor_v2::test_support::IdleServiceAdapter),
            0,
        )
        .await
        .unwrap();
        service.drain_on_shutdown(&tasks, shutdown.child_token());
        let client = ChimeraClient::with_parts(ClientParts {
            updater: None,
            geo_index: None,
            node_probe: None,
            paths: paths.clone(),
            activity: crate::client::activity::ActivityLogClient::spawn_local(&shutdown, &tasks)
                .await
                .unwrap(),
            configuration_mutations: Some(mutations.clone()),
            window: Some(Arc::new(window)),
            effects: None,
            reconciler: None,
            ui_sink: Arc::new(TestEvents),
            script_storage: None,
            runtime_build: None,
            profile_fs: Arc::new(crate::state::profiles::ports::MockProfileFsPort::new()),
            profile_paths: chimera_profile_io::fs_service::ProfileFileService::new(paths.clone()),
            application: ApplicationClient::legacy().unwrap(),
            session_state: SessionStateClient::legacy().unwrap(),
            clash_config: ClashConfigClient::legacy().unwrap(),
            app_updater: None,
            changelog_http: None,
            network_diagnostics: Arc::new(network),
            core_versions: Arc::new(reader),
            rule_provider_files: Arc::new(
                chimera_profile_io::rule_provider_fs::FsRuleProviderFileReader::new(paths.clone()),
            ),
            icons: crate::service::icon::IconService::new(paths, Arc::new(MockIconFetcher::new())),
            bundle_metadata: None,
            core_api: Some(core.clone()),
            service,
            core: Arc::new(Port),
            shutdown: shutdown.clone(),
            tasks: tasks.clone(),
            app_logs,
            service_logs: logging.service,
            frontend_log: logging.frontend,
            streams,
            streams_shutdown: streams_shutdown.clone(),
            proxies,
            typed_profiles: None,
            system_dns: Arc::new(dns),
            direct_egress: Arc::new(MockDirectEgressProbe::new()),
        });
        assert_eq!(
            client
                .get_core_version(chimera_config::application::ClashCore::ChimeraClient)
                .await
                .unwrap(),
            "0.22.0"
        );
        assert!(matches!(
            client
                .get_core_version(chimera_config::application::ClashCore::ClashRs)
                .await,
            Err(RuntimeError::ReadCoreVersion {
                source: CoreVersionError::CoreVersionNotReported { .. }
            })
        ));
        assert_eq!(
            client.url_delay_test("https://example.test/", 204).await,
            Some(13)
        );
        client.flush_system_dns_cache().await.unwrap();
        assert_eq!(
            client.probe_direct_egress().await.unwrap(),
            DirectEgress::Disabled
        );
        assert_eq!(
            client.routed_core_status().unwrap().host,
            core.status().host
        );
        assert!(client.traffic_summary().await.is_err());
        assert_hotkey_dispatch_uses_composed_ports(&client, &mutations).await;
        assert_eq!(
            serde_json::to_value(client.get_app_settings().await.unwrap()).unwrap(),
            serde_json::to_value(ApplicationSettings::from(
                &client.get_app_config().await.unwrap()
            ))
            .unwrap()
        );
        assert_eq!(
            serde_json::to_value(client.get_clash_settings().await.unwrap()).unwrap(),
            serde_json::to_value(ClashSettings::from(
                &client.get_clash_config().await.unwrap()
            ))
            .unwrap()
        );
        assert!(client.get_app_update_state().await.is_err());
        let relocation = client.storage_relocation().await.unwrap();
        assert!(!relocation.scheduled);
        assert!(relocation.leftovers.is_empty());
        assert_eq!(
            client.service_status().phase,
            chimera_runtime_values::core_status::ServicePhase::Unknown
        );
        assert_eq!(
            client.subscribe_service_events().borrow().phase,
            client.service_status().phase
        );
        assert!(matches!(
            client
                .schedule_storage_relocation(chimera_migration::relocation::RelocationRequest {
                    config: Some(chimera_migration::relocation::Target::Folder(
                        root.join("new-config")
                    )),
                    data: None,
                })
                .await,
            Err(storage::RelocationError::ServiceUnavailable)
        ));
        assert!(!client.storage_relocation().await.unwrap().scheduled);
        let locations = client.storage_locations();
        assert_eq!(locations.data, root.join("data"));
        assert_eq!(locations.backups, root.join("data/backups"));
        assert!(client.list_config_backups().await.unwrap().is_empty());
        std::fs::create_dir_all(&locations.data).unwrap();
        let executable = if cfg!(windows) {
            "chimera-client.exe"
        } else {
            "chimera-client"
        };
        std::fs::write(locations.data.join(executable), [0; 4096]).unwrap();
        let (progress, receiver) = watch::channel(Default::default());
        let usage = client.measure_storage_usage(progress).await.unwrap();
        assert!(usage.done);
        assert_eq!(*receiver.borrow(), usage);
        assert!(usage.categories.iter().any(|entry| {
            entry.category == chimera_paths::usage::UsageCategory::Binary && entry.bytes == 4096
        }));
        let weak = client.downgrade();
        let clone = weak.upgrade().unwrap();
        drop(client);
        assert!(!streams_shutdown.is_cancelled());
        assert!(weak.upgrade().is_some());
        drop(clone);
        assert!(weak.upgrade().is_none());
        assert!(streams_shutdown.is_cancelled());
        shutdown.cancel();
        tasks.close();
        tokio::time::timeout(std::time::Duration::from_secs(5), tasks.wait())
            .await
            .unwrap();
        core.finish_shutdown().await;
    }
}

pub mod node_probe;

#[cfg(any(test, feature = "test-support"))]
struct FixtureCoreApi {
    router: Option<CoreClientV2>,
    port: Arc<dyn CoreLifecyclePort>,
}
#[cfg(any(test, feature = "test-support"))]
impl FixtureCoreApi {
    async fn transparent_proxy_status(
        &self,
    ) -> anyhow::Result<chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus>
    {
        if let Some(core) = &self.router {
            return Ok(core.transparent_proxy_status().await?);
        }
        self.port.transparent_proxy_status().await
    }
    async fn api_client_if_running(
        &self,
    ) -> anyhow::Result<Option<crate::actor_v2::api::ApiClient>> {
        if let Some(core) = &self.router {
            return Ok(core.api_client_if_running().await?);
        }
        Ok(Some(self.api_client().await?))
    }
    async fn refresh_status(&self) -> anyhow::Result<crate::actor_v2::CoreStatusProjection> {
        let core = self
            .router
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("the ref Core Actor is unavailable"))?;
        Ok(core.refresh_status().await?)
    }

    async fn api_client(
        &self,
    ) -> Result<crate::actor_v2::api::ApiClient, crate::actor_v2::api::ApiError> {
        if let Some(core) = &self.router {
            return core.api_client().await;
        }
        self.port
            .clash_api_client()
            .await
            .map_err(|_| crate::actor_v2::api::ApiError::Unavailable("core API unavailable".into()))
    }
}
