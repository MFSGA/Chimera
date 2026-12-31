//! Exercise the desktop wiring through the production Core runtime wrapper.
//! No host networking, running Core process or platform registrations.
use super::{
    ports::{LocaleSink, TrayError, TrayRefresher, WidgetController, WidgetError},
    presentation::PresentationEffectExecutor,
};
use crate::{
    adapters::hotkey::PlatformAcceleratorValidator,
    desktop::hotkey::{
        HotkeyArgs, HotkeyClient,
        ports::{HotkeyActionSink, ShortcutError, ShortcutRegistrar},
    },
};
use chimera_config::{
    application::{
        ChimeraAppConfig, I18nLanguage, LoggingLevel, NetworkStatisticWidgetConfig,
        NetworkStatisticWidgetLogoSource, StatisticWidgetVariant,
    },
    clash::config::{ClashConfig, overrides::LogLevel},
    runtime::executor::ResolvedPortBindings,
};
use chimera_contracts::system_proxy::{
    MockAutoLaunchPort, MockOsProxyPort, MockPacPort, OsProxyConfig,
};
use chimera_core::{
    actor_v2::CoreClient,
    clash::ws::StreamsClient,
    client::{
        effects::{
            executor::{ApplicationEffectExecutor, CoreRuntimeEffects},
            plan::{
                ApplicationEffect, ApplicationEffectInputs, ApplicationEffectPlan, EffectKind,
                TransparentProxyDesired, TrayRefresh, TrayView, WidgetLogoState,
            },
            ports::{ApplicationEffectsPort, LogRotation, LoggerError, LoggerRefresher},
            status::{EffectHealth, EffectRevision, EffectStatus},
        },
        system_proxy::{SystemProxyArgs, SystemProxyClient},
    },
    logs::{CoreLogsClient, RedbCoreLogStore},
};
use chimera_runtime_values::hotkey::{HotkeyAction, HotkeyParseError};
use std::sync::{Arc, Mutex};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

#[derive(Default)]
struct RecordingAdapters {
    effects: Mutex<Vec<EffectKind>>,
    tray_refreshes: Mutex<Vec<(TrayRefresh, TrayView)>>,
    widget_unavailable: bool,
}

impl LocaleSink for RecordingAdapters {
    fn set_locale(&self, _: I18nLanguage) {
        self.effects.lock().unwrap().push(EffectKind::Locale);
    }
}

impl LoggerRefresher for RecordingAdapters {
    fn refresh(&self, _: Option<LoggingLevel>, _: Option<LogRotation>) -> Result<(), LoggerError> {
        self.effects.lock().unwrap().push(EffectKind::Logger);
        Ok(())
    }
}

#[async_trait::async_trait]
impl WidgetController for RecordingAdapters {
    async fn apply(&self, config: NetworkStatisticWidgetConfig) -> Result<(), WidgetError> {
        self.effects.lock().unwrap().push(EffectKind::Widget);
        if self.widget_unavailable && matches!(config, NetworkStatisticWidgetConfig::Enabled(_)) {
            return Err(WidgetError::Unavailable);
        }
        Ok(())
    }

    async fn show_logo(
        &self,
        _: NetworkStatisticWidgetLogoSource,
        _: WidgetLogoState,
    ) -> Result<(), WidgetError> {
        self.effects.lock().unwrap().push(EffectKind::WidgetLogo);
        Ok(())
    }
}

impl RecordingAdapters {
    fn refresh_tray(&self, refresh: TrayRefresh, view: TrayView) {
        self.effects.lock().unwrap().push(EffectKind::Tray);
        self.tray_refreshes.lock().unwrap().push((refresh, view));
    }
}

#[async_trait::async_trait]
impl TrayRefresher for RecordingAdapters {
    async fn refresh_full(&self, view: TrayView) -> Result<(), TrayError> {
        self.refresh_tray(TrayRefresh::Full, view);
        Ok(())
    }

    async fn refresh_part(&self, view: TrayView) -> Result<(), TrayError> {
        self.refresh_tray(TrayRefresh::Part, view);
        Ok(())
    }
}

async fn new_executor(
    adapters: Arc<RecordingAdapters>,
    shutdown: &CancellationToken,
    tasks: &TaskTracker,
) -> ApplicationEffectExecutor {
    let mut os = MockOsProxyPort::new();
    os.expect_get().returning(|| {
        Ok(OsProxyConfig {
            enable: false,
            host: "127.0.0.1".to_owned(),
            port: 7890,
            bypass: "localhost".to_owned(),
        })
    });
    os.expect_set().returning(|_| Ok(()));
    os.expect_default_bypass().return_const("localhost");

    let mut auto_launch = MockAutoLaunchPort::new();
    auto_launch.expect_is_enabled().returning(|| Ok(false));
    auto_launch.expect_set_enabled().returning(|_| Ok(()));

    let mut pac = MockPacPort::new();
    pac.expect_is_supported().returning(|| true);
    pac.expect_apply().returning(|_, _| Ok(()));
    pac.expect_disable().returning(|| Ok(()));

    let system_proxy = SystemProxyClient::spawn(
        SystemProxyArgs {
            os: Arc::new(os),
            auto_launch: Arc::new(auto_launch),
            pac: Arc::new(pac),
            schedule_guard_ticks: false,
            activity: None,
            shutdown: shutdown.child_token(),
        },
        tasks,
    )
    .await
    .unwrap();
    let hotkeys = HotkeyClient::spawn(
        HotkeyArgs {
            registrar: Arc::new(NoopRegistrar),
            sink: Arc::new(NoopSink),
            shutdown: shutdown.child_token(),
        },
        tasks,
    )
    .await
    .unwrap();

    let presentation = Arc::new(PresentationEffectExecutor::new(
        hotkeys,
        Arc::new(PlatformAcceleratorValidator),
        adapters.clone(),
        adapters.clone(),
        adapters.clone(),
    ));
    ApplicationEffectExecutor::new(Some(system_proxy), adapters, Some(presentation))
}

async fn apply_plan(
    adapters: Arc<RecordingAdapters>,
    revision: EffectRevision,
    plan: ApplicationEffectPlan,
) -> Vec<EffectStatus> {
    let shutdown = CancellationToken::new();
    let tasks = TaskTracker::new();
    let executor = new_executor(adapters, &shutdown, &tasks).await;
    let commands = Arc::new(Mutex::new(Vec::new()));
    let endpoint = Arc::new(crate::setup::tests::Endpoint(commands.clone()));
    let core = CoreClient::spawn(endpoint).await.unwrap();
    let directory = tempfile::tempdir().unwrap();
    let logs = CoreLogsClient::spawn(
        Box::new(RedbCoreLogStore::open(directory.path().into()).unwrap()),
        Default::default(),
        shutdown.child_token(),
        &tasks,
    )
    .await
    .unwrap();
    let streams = StreamsClient::spawn(
        core.clone(),
        logs,
        LogLevel::Debug,
        shutdown.child_token(),
        &tasks,
    )
    .await
    .unwrap();
    let runtime = CoreRuntimeEffects::new(Arc::new(executor), streams, core.clone());
    let statuses = runtime.apply(revision, plan).await;

    assert!(
        commands.lock().unwrap().is_empty(),
        "the effect cannot issue a lifecycle operation"
    );
    let released = runtime.shutdown().await;
    assert_eq!(released.len(), 1);
    assert_eq!(released[0].kind, EffectKind::Hotkeys);
    assert_eq!(released[0].health, EffectHealth::Healthy);
    shutdown.cancel();
    tasks.close();
    tasks.wait().await;
    core.finish_shutdown().await;
    assert_eq!(*commands.lock().unwrap(), ["core stop"]);
    statuses
}

struct NoopRegistrar;

#[async_trait::async_trait]
impl ShortcutRegistrar for NoopRegistrar {
    fn validate(&self, _accelerator: &str) -> Result<(), HotkeyParseError> {
        Ok(())
    }

    async fn register(
        &self,
        _accelerator: &str,
        _action: HotkeyAction,
        _sink: Arc<dyn HotkeyActionSink>,
    ) -> Result<(), ShortcutError> {
        Ok(())
    }

    async fn unregister(&self, _accelerator: &str) -> Result<(), ShortcutError> {
        Ok(())
    }

    async fn unregister_all(&self) -> Result<(), ShortcutError> {
        Ok(())
    }
}

struct NoopSink;
impl HotkeyActionSink for NoopSink {
    fn dispatch(&self, _action: HotkeyAction) {}
}

#[tokio::test]
async fn production_transparent_effect_uses_ref_host_fence_not_legacy_port() {
    use chimera_config::clash::config::{TransparentProxyConfig, TransparentProxyMode};
    let config = TransparentProxyConfig {
        mode: TransparentProxyMode::Redir,
        ..Default::default()
    };
    let statuses = apply_plan(
        Arc::new(RecordingAdapters::default()),
        EffectRevision::new(12),
        ApplicationEffectPlan::from_effects(vec![ApplicationEffect::TransparentProxy(
            TransparentProxyDesired {
                config,
                port: Some(7890),
            },
        )]),
    )
    .await;
    assert_eq!(statuses.len(), 1);
    assert!(matches!(
        statuses[0].health,
        EffectHealth::Degraded {
            code: "transparent_proxy_failed",
            retryable: false,
            ..
        }
    ));
}

#[tokio::test]
async fn full_plan_dispatches_each_effect_in_reference_order() {
    let adapters = Arc::new(RecordingAdapters::default());
    let mut app = ChimeraAppConfig::default();
    app.app_log_level = LoggingLevel::Debug;
    let inputs = ApplicationEffectInputs::project(&app, &ClashConfig::default(), None);
    let plan = ApplicationEffectPlan::full(&inputs);

    let statuses = apply_plan(adapters.clone(), EffectRevision::new(7), plan.clone()).await;

    assert_eq!(statuses.len(), plan.effects().len());
    assert!(statuses.iter().all(|status| {
        status.desired_revision == EffectRevision::new(7) && status.health == EffectHealth::Healthy
    }));
    assert_eq!(
        adapters.effects.lock().unwrap().as_slice(),
        [
            EffectKind::Locale,
            EffectKind::Logger,
            EffectKind::Widget,
            EffectKind::WidgetLogo,
            EffectKind::Tray,
        ]
    );
    assert_eq!(
        adapters.tray_refreshes.lock().unwrap().as_slice(),
        [(TrayRefresh::Full, inputs.tray_view())]
    );
    assert_eq!(
        statuses
            .iter()
            .map(|status| status.kind)
            .collect::<Vec<_>>(),
        [
            EffectKind::Locale,
            EffectKind::Logger,
            EffectKind::CoreLogLevel,
            EffectKind::CoreLogStorage,
            EffectKind::TransparentProxy,
            EffectKind::AutoLaunch,
            EffectKind::SystemProxy,
            EffectKind::ProxyGuard,
            EffectKind::Hotkeys,
            EffectKind::Widget,
            EffectKind::WidgetLogo,
            EffectKind::Tray,
        ]
    );
    assert!(
        statuses
            .iter()
            .zip(plan.effects())
            .all(|(status, effect)| status.kind == effect.kind())
    );
}

#[tokio::test]
async fn missing_proxy_port_is_reported_as_retryable_without_calling_adapter() {
    let adapters = Arc::new(RecordingAdapters::default());
    let mut app = ChimeraAppConfig::default();
    app.enable_system_proxy = true;
    let inputs = ApplicationEffectInputs::project(&app, &ClashConfig::default(), None);
    let proxy = ApplicationEffectPlan::full(&inputs)
        .effects()
        .iter()
        .find(|effect| effect.kind() == EffectKind::SystemProxy)
        .cloned()
        .unwrap();

    let statuses = apply_plan(
        adapters.clone(),
        EffectRevision::new(8),
        ApplicationEffectPlan::from_effects(vec![proxy]),
    )
    .await;

    assert!(matches!(
        statuses[0].health,
        EffectHealth::Degraded {
            code: "system_proxy_port_unresolved",
            retryable: true,
            ..
        }
    ));
    assert!(adapters.effects.lock().unwrap().is_empty());
}

#[tokio::test]
async fn enabled_widget_without_runtime_is_reported_retryable() {
    let adapters = Arc::new(RecordingAdapters {
        widget_unavailable: true,
        ..Default::default()
    });
    let mut app = ChimeraAppConfig::default();
    app.network_statistic_widget =
        NetworkStatisticWidgetConfig::Enabled(StatisticWidgetVariant::Small);
    let inputs = ApplicationEffectInputs::project(&app, &ClashConfig::default(), None);
    let widget = ApplicationEffectPlan::full(&inputs)
        .effects()
        .iter()
        .find(|effect| effect.kind() == EffectKind::Widget)
        .cloned()
        .unwrap();

    let statuses = apply_plan(
        adapters.clone(),
        EffectRevision::new(9),
        ApplicationEffectPlan::from_effects(vec![widget]),
    )
    .await;

    assert!(matches!(
        statuses[0].health,
        EffectHealth::Degraded {
            code: "widget_unavailable",
            retryable: true,
            ..
        }
    ));
}

#[tokio::test]
async fn pac_does_not_block_disabling_the_plain_system_proxy() {
    let adapters = Arc::new(RecordingAdapters::default());
    let mut app = ChimeraAppConfig::default();
    app.pac_url = Some("http://pac.test/proxy.pac".parse().unwrap());
    let ports = ResolvedPortBindings {
        mixed_port: 7890,
        port: None,
        socks_port: None,
        redir_port: None,
        tproxy_port: None,
        external_controller: None,
    };
    let inputs = ApplicationEffectInputs::project(&app, &ClashConfig::default(), Some(ports));
    let proxy = ApplicationEffectPlan::full(&inputs)
        .effects()
        .iter()
        .find(|effect| effect.kind() == EffectKind::SystemProxy)
        .cloned()
        .unwrap();

    let statuses = apply_plan(
        adapters.clone(),
        EffectRevision::new(10),
        ApplicationEffectPlan::from_effects(vec![proxy]),
    )
    .await;

    assert_eq!(statuses[0].health, EffectHealth::Healthy);
    assert!(adapters.effects.lock().unwrap().is_empty());
}
