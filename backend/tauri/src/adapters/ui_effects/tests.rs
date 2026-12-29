//! Concrete adapter checks over injected capabilities.
use super::{adapters::TauriWidgetController, ports::MockWidgetRuntime};
use crate::desktop::effects::{
    ports::{WidgetController, WidgetError},
    test_support::spawn_refused,
};
use chimera_config::application::{LoggingLevel, NetworkStatisticWidgetConfig};
use chimera_core::client::effects::ports::{LogRotation, LoggerRefresher, MockLoggerRefresher};
use chimera_paths::PathResolver;
use chimera_widget_protocol::StatisticWidgetVariant;
use std::sync::Arc;

fn widget_controller() -> TauriWidgetController {
    TauriWidgetController::new(PathResolver::with_base_dirs(
        "/nonexistent/config".into(),
        "/nonexistent/data".into(),
    ))
}

fn controller_with(runtime: MockWidgetRuntime) -> TauriWidgetController {
    let controller = widget_controller();
    controller
        .install(Arc::new(runtime))
        .expect("the runtime installs once");
    controller
}

#[test]
fn logger_effect_forwards_level_and_rotation() {
    let rotation = LogRotation {
        max_files: 21,
        max_file_size: 5,
    };
    let mut logger = MockLoggerRefresher::new();
    logger
        .expect_refresh()
        .withf(move |level, forwarded| {
            *level == Some(LoggingLevel::Error) && *forwarded == Some(rotation)
        })
        .times(1)
        .returning(|_, _| Ok(()));

    let logger: Arc<dyn LoggerRefresher> = Arc::new(logger);
    logger
        .refresh(Some(LoggingLevel::Error), Some(rotation))
        .expect("the logger accepts the reload signal");
}

#[tokio::test]
async fn widget_logo_hands_the_resolved_icon_to_the_runtime() {
    let dir = tempfile::tempdir().unwrap();
    let paths = PathResolver::with_base_dirs(
        dir.path().join("config").try_into().unwrap(),
        dir.path().join("data").try_into().unwrap(),
    );
    std::fs::create_dir_all(paths.app_config_dir().join("icons")).unwrap();
    let mascot = include_bytes!("../../../icons/128x128.png").to_vec();
    std::fs::write(
        crate::core::widget_logo::widget_icon_path(
            &paths,
            chimera_rpc_protocol::values::TrayIcon::Tun,
        ),
        &mascot,
    )
    .unwrap();
    let controller = TauriWidgetController::new(paths);
    let mut runtime = MockWidgetRuntime::new();
    let expected = chimera_widget_protocol::Logo::Image(mascot);
    runtime
        .expect_set_logo()
        .withf(move |logo| *logo == expected)
        .times(1)
        .returning(|_| Box::pin(async {}));
    controller.install(Arc::new(runtime)).unwrap();

    controller
        .show_logo(
            chimera_config::application::NetworkStatisticWidgetLogoSource::Widget,
            chimera_core::client::effects::plan::WidgetLogoState::Tun,
        )
        .await
        .expect("an installed runtime takes the logo");
}

#[tokio::test]
async fn widget_before_install_is_unavailable() {
    assert!(matches!(
        widget_controller()
            .apply(NetworkStatisticWidgetConfig::Disabled)
            .await,
        Err(WidgetError::Unavailable)
    ));
}

#[tokio::test]
async fn widget_logo_before_the_runtime_is_installed_is_unavailable() {
    let error = widget_controller()
        .show_logo(
            chimera_config::application::NetworkStatisticWidgetLogoSource::Tray,
            chimera_core::client::effects::plan::WidgetLogoState::Normal,
        )
        .await
        .unwrap_err();
    assert!(matches!(error, WidgetError::Unavailable));
}

#[tokio::test]
async fn widget_same_variant_is_a_noop() {
    let mut runtime = MockWidgetRuntime::new();
    runtime
        .expect_start()
        .times(1)
        .returning(|_| Box::pin(async { Ok(()) }));
    runtime
        .expect_is_running()
        .returning(|| Box::pin(async { true }));
    runtime.expect_stop().never();
    let controller = controller_with(runtime);

    let desired = NetworkStatisticWidgetConfig::Enabled(StatisticWidgetVariant::Small);
    controller.apply(desired).await.expect("first apply starts");
    controller
        .apply(desired)
        .await
        .expect("a repeated apply is accepted");
}

#[tokio::test]
async fn widget_variant_change_restarts_the_widget() {
    let mut runtime = MockWidgetRuntime::new();
    runtime
        .expect_start()
        .times(2)
        .returning(|_| Box::pin(async { Ok(()) }));
    runtime
        .expect_is_running()
        .returning(|| Box::pin(async { true }));
    let controller = controller_with(runtime);

    controller
        .apply(NetworkStatisticWidgetConfig::Enabled(
            StatisticWidgetVariant::Small,
        ))
        .await
        .expect("first apply starts");
    controller
        .apply(NetworkStatisticWidgetConfig::Enabled(
            StatisticWidgetVariant::Large,
        ))
        .await
        .expect("a different variant restarts");
}

#[tokio::test]
async fn disabled_config_stops_a_running_widget() {
    let mut runtime = MockWidgetRuntime::new();
    runtime
        .expect_stop()
        .times(1)
        .returning(|_| Box::pin(async { Ok(()) }));
    runtime.expect_start().never();
    let controller = controller_with(runtime);

    controller
        .apply(NetworkStatisticWidgetConfig::Disabled)
        .await
        .expect("disabling stops the widget");
}

/// Whether the widget runs is not asked: one that is owned without running
/// has to be stopped too, and a stop with nothing owned is a no-op.
#[tokio::test]
async fn disabled_config_stops_without_asking_whether_the_widget_runs() {
    let mut runtime = MockWidgetRuntime::new();
    runtime.expect_is_running().never();
    runtime
        .expect_stop()
        .times(1)
        .returning(|_| Box::pin(async { Ok(()) }));
    runtime.expect_start().never();
    let controller = controller_with(runtime);

    controller
        .apply(NetworkStatisticWidgetConfig::Disabled)
        .await
        .expect("there is nothing to stop");
}

#[tokio::test]
async fn widget_before_install_degrades() {
    let controller = widget_controller();

    let error = controller
        .apply(NetworkStatisticWidgetConfig::Enabled(
            StatisticWidgetVariant::Small,
        ))
        .await
        .expect_err("no runtime is installed yet");

    assert!(
        matches!(error, WidgetError::Unavailable),
        "an uninstalled controller is unavailable, not a widget failure: {error:?}"
    );
}

#[tokio::test]
async fn widget_start_failure_surfaces_as_a_widget_failure() {
    let mut runtime = MockWidgetRuntime::new();
    runtime
        .expect_is_running()
        .returning(|| Box::pin(async { false }));
    runtime.expect_start().times(1).returning(|_| {
        Box::pin(async { Err(spawn_refused("the widget process refused to start")) })
    });
    let controller = controller_with(runtime);

    let error = controller
        .apply(NetworkStatisticWidgetConfig::Enabled(
            StatisticWidgetVariant::Small,
        ))
        .await
        .expect_err("a failing spawn is a failure");

    assert!(
        matches!(error, WidgetError::SpawnWidget { .. }),
        "{error:?}"
    );
}
