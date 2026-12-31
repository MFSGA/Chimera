//! Exercises partial composition through the production setup failure boundary.
use std::{
    cell::RefCell,
    sync::{Arc, Mutex},
};

use crate::startup_failure::StartupStage;
use chimera_core_manager::{
    ControlOptions, CoreControl, CoreError, CoreManager, ExecutorExit, ManagerOptions, OperationId,
};
use chimera_ipc::{
    api::core::v2::{OperationInfo, OperationOutputInfo, OperationPhase},
    types::{ServiceStatus, StatusInfo},
};
use std::sync::atomic::{AtomicBool, Ordering};

use super::{StartupFailureHost, StartupOwners};
use crate::startup_failure::{FailureKind, StartupFailure};
use chimera_contracts::service::{ServiceCommandError, ServiceProcessControl};
use chimera_core::actor_v2::endpoint::ExecutionHost;
use chimera_core::actor_v2::endpoint::{
    ControlEndpoint, CoreStatusSnapshot, CoreSubmission, EndpointHandle,
};

pub(crate) struct Endpoint(pub(crate) Arc<Mutex<Vec<&'static str>>>);

#[async_trait::async_trait]
impl ControlEndpoint for Endpoint {
    fn host(&self) -> ExecutionHost {
        ExecutionHost::Local
    }
    async fn submit(&self, submission: CoreSubmission) -> Result<OperationInfo, CoreError> {
        // A panic in an actor task can close its mailbox and still let the
        // test pass. Record each command and assert it on the test thread.
        self.0
            .lock()
            .unwrap()
            .push(match submission.envelope.command {
                chimera_core_manager::CoreCommand::Stop => "core stop",
                _ => "unexpected core command",
            });
        Ok(OperationInfo {
            id: submission.envelope.operation_id.to_string(),
            phase: OperationPhase::Succeeded,
            output: Some(OperationOutputInfo::Stopped),
            error: None,
        })
    }
    async fn wait_operation(
        &self,
        id: OperationId,
        _: std::time::Duration,
    ) -> Option<OperationInfo> {
        Some(OperationInfo {
            id: id.to_string(),
            phase: OperationPhase::Succeeded,
            output: Some(OperationOutputInfo::Stopped),
            error: None,
        })
    }
    async fn status(&self) -> Result<CoreStatusSnapshot, CoreError> {
        Ok(CoreStatusSnapshot {
            instance_id: None,
            controller: None,
            state: Some(chimera_ipc::api::status::CoreStateDetail::Stopped { reason: None }),
            state_changed_at: 0,
            revision: None,
            source_hash: None,
            healthy: None,
            applied_kind: None,
        })
    }
}

struct Service {
    endpoint: EndpointHandle,
    cleanup: Arc<Mutex<Vec<&'static str>>>,
}

impl Drop for Service {
    fn drop(&mut self) {
        self.cleanup.lock().unwrap().push("service released");
    }
}

#[async_trait::async_trait]
impl ServiceProcessControl for Service {
    async fn probe(&self) -> Result<String, ServiceCommandError> {
        Ok(serde_json::to_string(&StatusInfo {
            name: "test".into(),
            version: "test".into(),
            status: ServiceStatus::NotInstalled,
            server: None,
        })
        .expect("test service status serializes"))
    }
    async fn install(&self) -> Result<(), ServiceCommandError> {
        unreachable!()
    }
    async fn uninstall(&self) -> Result<(), ServiceCommandError> {
        unreachable!()
    }
    async fn start_daemon(&self) -> Result<(), ServiceCommandError> {
        unreachable!()
    }
    async fn stop_daemon(&self) -> Result<(), ServiceCommandError> {
        unreachable!()
    }
    async fn restart_daemon(&self) -> Result<(), ServiceCommandError> {
        unreachable!()
    }
    async fn update(&self) -> Result<(), ServiceCommandError> {
        unreachable!()
    }
}

impl chimera_core::actor_v2::service_actor::ServiceEndpointFactory for Service {
    fn endpoint(&self) -> EndpointHandle {
        self.endpoint.clone()
    }
}

#[derive(Default)]
struct Host {
    events: RefCell<Vec<&'static str>>,
    failure: RefCell<Option<StartupFailure>>,
    owners: RefCell<Option<StartupOwners>>,
}

impl StartupFailureHost for Host {
    fn show(&self, failure: StartupFailure) {
        self.events.borrow_mut().push("dialog");
        self.failure.replace(Some(failure));
    }
    fn retain(&self, owners: StartupOwners) {
        assert!(
            !owners.shutdown.is_cancelled(),
            "setup must not drain on the main thread"
        );
        self.events.borrow_mut().push("retain");
        self.owners.replace(Some(owners));
    }
    fn exit(&self, code: i32) {
        assert_eq!(code, 1);
        assert!(
            self.owners
                .borrow()
                .as_ref()
                .is_some_and(|owners| !owners.shutdown.is_cancelled())
        );
        self.events.borrow_mut().push("exit");
    }
}

#[test]
fn jobs_failure_after_core_and_service_start_returns_ok_then_drains_owners() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _entered = runtime.enter();
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    // A real redb open failure: another handle holds the jobs database.
    let held = redb::Database::create(paths.jobs_path()).unwrap();
    let cleanup = Arc::new(Mutex::new(Vec::new()));
    let endpoint: EndpointHandle = Arc::new(Endpoint(cleanup.clone()));
    let host = Host::default();
    let mut core_watch = None;
    let (main_thread_request, request_received) = tokio::sync::oneshot::channel();
    let (main_thread_reply, reply_received) = tokio::sync::oneshot::channel();
    let result = super::run_setup(
        StartupOwners::default(),
        |owners| {
            runtime.block_on(async {
                // Models cleanup that requires the event loop to service a main-thread request.
                owners.tasks.spawn({
                    let token = owners.shutdown.clone();
                    let cleanup = cleanup.clone();
                    async move {
                        token.cancelled().await;
                        main_thread_request.send(()).unwrap();
                        reply_received.await.unwrap();
                        cleanup.lock().unwrap().push("owner acknowledged");
                    }
                });
                let service = Arc::new(Service {
                    endpoint: endpoint.clone(),
                    cleanup: cleanup.clone(),
                });
                let error = super::start_runtime_owners(
                    &chimera_core::client::activity::ActivityLogClient::spawn_local(
                        &owners.shutdown,
                        &owners.tasks,
                    )
                    .await
                    .unwrap(),
                    owners,
                    endpoint,
                    service.clone(),
                    service,
                    &paths,
                    chimera_core::client::jobs::capture(),
                )
                .await
                .err()
                .expect("a held jobs database cannot be opened");
                assert!(matches!(error, super::Error::StartJobs { .. }));
                core_watch = Some(owners.core.as_ref().unwrap().subscribe());
                Err(StartupFailure::from_setup(&error, &paths))
            })
        },
        &host,
    );
    assert!(result.is_ok());
    assert_eq!(*host.events.borrow(), ["dialog", "retain", "exit"]);
    assert_eq!(
        host.failure.borrow().as_ref().unwrap().kind,
        FailureKind::Busy
    );
    let failure = host.failure.take().unwrap();
    assert_eq!(failure.stage, StartupStage::Jobs);
    assert_eq!(failure.path, Some(paths.jobs_path().into_std_path_buf()));
    assert!(failure.detail.contains("failed to start jobs"));
    assert!(!paths.app_data_dir().join("jobs.redb").exists());
    let owners = host.owners.take().unwrap();
    runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            let drain = crate::utils::exit::drain_shutdown_owners(None, Some(owners.clone()));
            assert!(
                owners.shutdown.is_cancelled(),
                "the exit boundary selects partial startup owners"
            );
            let drain = tokio::spawn(drain);
            request_received.await.unwrap();
            assert!(!drain.is_finished());
            main_thread_reply.send(()).unwrap();
            drain.await.unwrap().unwrap();
        })
        .await
        .expect("partial startup must drain when the event loop answers");
    });
    let cleanup = cleanup.lock().unwrap();
    assert_eq!(cleanup.len(), 3);
    assert!(cleanup[..2].contains(&"owner acknowledged"));
    assert!(cleanup[..2].contains(&"service released"));
    assert_eq!(cleanup[2], "core stop");
    assert!(
        core_watch.unwrap().has_changed().is_err(),
        "core actor and pump must release their senders"
    );
    drop(held);
    let _reopened = redb::Database::open(paths.jobs_path()).unwrap();
}

#[cfg(desktop)]
#[test]
fn rpc_failure_uses_the_same_dialog_and_exit_boundary() {
    let host = Host::default();
    let result = super::run_setup(
        StartupOwners::default(),
        |_| {
            Err(StartupFailure::from_rpc(
                &super::UnifiedRpcError::RegisterState,
            ))
        },
        &host,
    );
    assert!(result.is_ok());
    assert_eq!(*host.events.borrow(), ["dialog", "retain", "exit"]);
    assert_eq!(
        host.failure.borrow().as_ref().unwrap().kind,
        FailureKind::Internal
    );
}

fn failure() -> StartupFailure {
    StartupFailure {
        stage: StartupStage::Setup,
        kind: FailureKind::Internal,
        path: None,
        detail: "injected setup failure".to_owned(),
        revision: None,
    }
}

pub(super) fn test_paths(dir: &tempfile::TempDir) -> chimera_paths::PathResolver {
    let root = camino::Utf8Path::from_path(dir.path()).unwrap();
    let paths = chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"))
        .with_overrides(chimera_paths::PathOverrides {
            runtime_dir: Some(root.join("volatile")),
            core_working_dir: Some(root.join("working")),
            jobs_path: Some(root.join("state.redb")),
            traffic_dir: Some(root.join("statistics")),
            cache_dir: Some(root.join("temporary")),
            logs_dir: Some(root.join("diagnostics")),
            ..Default::default()
        });
    paths.create_base_dirs().unwrap();
    paths
}

#[tokio::test]
async fn startup_preserves_runtime_and_storage_path_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    let root = camino::Utf8Path::from_path(dir.path()).unwrap();
    let runtime = super::RuntimePaths::from_resolver(&paths);
    let traffic = super::open_traffic_store(&paths).unwrap();
    let candidate = runtime.create_candidate(b"proxies: []\n").await.unwrap();
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let _pac = super::build_pac(&paths, |path| {
        assert_eq!(path, root.join("temporary/pac.js"));
        chimera_os::pac::HttpPacBackend::new(path)
    })
    .expect("build the real PAC client without applying any system settings");
    let observed = [
        runtime.product().as_std_path().to_owned(),
        candidate.path().parent().unwrap().to_owned(),
        paths.jobs_path().into_std_path_buf(),
        paths.cache_dir().join("pac.js").into_std_path_buf(),
    ];
    let expected = [
        root.join("volatile/clash-config.yaml").into_std_path_buf(),
        root.join("volatile/.candidates").into_std_path_buf(),
        root.join("state.redb").into_std_path_buf(),
        root.join("temporary/pac.js").into_std_path_buf(),
    ];
    assert_eq!(observed, expected);
    assert!(root.join("statistics").is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(paths.traffic_dir())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }
    assert!(!paths.app_config_dir().join("runtime").exists());
    assert!(!paths.app_data_dir().join("traffic").exists());
    candidate.cleanup().await.unwrap();
    drop(traffic);
}

#[test]
fn traffic_directory_blocker_keeps_its_bytes_and_only_disables_recording() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    std::fs::write(paths.traffic_dir(), b"existing file").unwrap();
    assert!(super::open_traffic_store(&paths).is_none());
    assert_eq!(
        std::fs::read(paths.traffic_dir()).unwrap(),
        b"existing file"
    );
    assert!(!paths.app_data_dir().join("traffic").exists());
}

#[cfg(unix)]
#[test]
fn traffic_directory_link_cannot_change_another_directory_or_its_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = tempfile::tempdir().unwrap();
    let root = camino::Utf8Path::from_path(dir.path()).unwrap();
    let resolved =
        chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"));
    resolved.create_base_dirs().unwrap();
    let other = root.join("other");
    std::fs::create_dir(&other).unwrap();
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o750)).unwrap();
    symlink(&other, resolved.traffic_dir()).unwrap();
    let store = super::open_traffic_store(&resolved);
    assert_eq!(
        std::fs::metadata(&other).unwrap().permissions().mode() & 0o777,
        0o750
    );
    assert!(store.is_none());
    assert!(resolved.traffic_dir().is_symlink());
    assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0);
}

#[test]
fn occupied_application_storage_reports_the_exact_file_and_preserves_it() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    let file = paths.storage_path();
    let held = redb::Database::create(&file).unwrap();
    let source = chimera_core::storage::Storage::try_new(file.as_std_path())
        .err()
        .expect("database is held");
    let failure = StartupFailure::from_setup(&super::Error::OpenStorage { source }, &paths);
    let report = crate::startup_failure::Report::for_setup(failure, &paths, None);
    assert_eq!(report.failure.stage, StartupStage::Storage);
    assert_eq!(report.failure.kind, FailureKind::Busy);
    assert_eq!(report.failure.path, Some(file.clone().into_std_path_buf()));
    assert_eq!(report.logs_dir, paths.app_logs_dir().into_std_path_buf());
    assert!(report.backups_dir.is_none());
    assert!(
        !std::fs::read_dir(paths.app_data_dir())
            .unwrap()
            .any(|entry| entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".corrupt-"))
    );
    drop(held);
    let _reopened = chimera_core::storage::Storage::try_new(file.as_std_path()).unwrap();
}

#[test]
fn occupied_script_storage_reports_the_exact_file_and_preserves_it() {
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    let file = paths.script_storage_path();
    let held = redb::Database::create(&file).unwrap();
    let source = chimera_core::script_storage::ScriptStorage::try_new(file.as_std_path())
        .err()
        .expect("database is held");
    let failure = StartupFailure::from_setup(&super::Error::OpenScriptStorage { source }, &paths);
    let report = crate::startup_failure::Report::for_setup(failure, &paths, None);
    assert_eq!(report.failure.stage, StartupStage::Storage);
    assert_eq!(report.failure.kind, FailureKind::Busy);
    assert_eq!(report.failure.path, Some(file.clone().into_std_path_buf()));
    assert_eq!(report.logs_dir, paths.app_logs_dir().into_std_path_buf());
    assert!(report.backups_dir.is_none());
    assert!(
        !std::fs::read_dir(paths.app_data_dir())
            .unwrap()
            .any(|entry| entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".corrupt-"))
    );
    drop(held);
    let _reopened =
        chimera_core::script_storage::ScriptStorage::try_new(file.as_std_path()).unwrap();
}

#[test]
fn setup_errors_preserve_the_typed_install_runtime_and_permission_sources() {
    use chimera_core::actor_v2::local_host::Error as HostError;
    let dir = tempfile::tempdir().unwrap();
    let paths = test_paths(&dir);
    let install = dir.path().join("bad-install-path");
    let error = super::Error::LocateInstallDirectory {
        source: chimera_paths::InstallDirError::NotUtf8 {
            path: install.clone(),
        },
    };
    let failure = StartupFailure::from_setup(&error, &paths);
    assert_eq!(failure.kind, FailureKind::Directories);
    assert_eq!(failure.path, Some(install));

    let lock = paths.runtime_dir().join("control/owner.lock");
    let error = super::Error::BuildCoreHost {
        source: HostError::BuildManager {
            source: chimera_core_manager::Error::RuntimeDirectoryOwned(lock.clone()),
        },
    };
    let failure = StartupFailure::from_setup(&error, &paths);
    assert_eq!(failure.kind, FailureKind::Busy);
    assert_eq!(failure.path, Some(lock.into_std_path_buf()));

    let error = super::Error::BuildCoreHost {
        source: HostError::BuildManager {
            source: chimera_core_manager::Error::Io(std::io::ErrorKind::PermissionDenied.into()),
        },
    };
    let failure = StartupFailure::from_setup(&error, &paths);
    assert_eq!(failure.kind, FailureKind::Permission);
    assert_eq!(
        failure.path,
        Some(paths.runtime_dir().join("control").into_std_path_buf())
    );
    use snafu::ResultExt as _;
    let error = Err::<(), _>(anyhow::Error::from(std::io::Error::from(
        std::io::ErrorKind::PermissionDenied,
    )))
    .context(super::BuildClientSnafu)
    .unwrap_err();
    let failure = StartupFailure::from_setup(&error, &paths);
    assert_eq!(failure.stage, StartupStage::TypedClient);
    assert_eq!(failure.kind, FailureKind::Permission);
}

#[test]
fn setup_failure_retains_partial_owners_for_the_exit_boundary() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _entered = runtime.enter();
    let host = Host::default();
    let task_finished = Arc::new(AtomicBool::new(false));
    let task_finished_in_owner = task_finished.clone();

    // Initial: the failing setup retains an active owner for the event loop.
    // Operation: exit boundary requests shutdown after the dialog and retain.
    // Expected: the tracked task drains; eager cancellation in setup would
    // cause the ownership assertion in Host::exit to fail.
    let result = super::run_setup(
        StartupOwners::default(),
        |owners| {
            let shutdown = owners.shutdown.clone();
            owners.tasks.spawn(async move {
                shutdown.cancelled().await;
                task_finished_in_owner.store(true, Ordering::SeqCst);
            });
            Err(failure())
        },
        &host,
    );

    assert!(result.is_ok());
    assert_eq!(*host.events.borrow(), ["dialog", "retain", "exit"]);
    assert_eq!(
        host.failure.borrow().as_ref().unwrap().stage,
        StartupStage::Setup
    );

    let owners = host.owners.borrow_mut().take().unwrap();
    assert!(!owners.shutdown.is_cancelled());
    owners.request_shutdown();
    runtime.block_on(owners.wait_shutdown());
    assert!(task_finished.load(Ordering::SeqCst));
}

#[test]
fn successful_setup_does_not_show_failure_or_request_exit() {
    let host = Host::default();
    let result = super::run_setup(StartupOwners::default(), |_| Ok(()), &host);

    assert!(result.is_ok());
    assert!(host.events.borrow().is_empty());
    assert!(host.failure.borrow().is_none());
    assert!(host.owners.borrow().is_none());
}

#[test]
fn partial_core_owner_shuts_down_after_tracked_tasks_drain() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _entered = runtime.enter();
    let directory = tempfile::tempdir().unwrap();
    let runtime_dir = camino::Utf8PathBuf::from_path_buf(directory.path().join("runtime"))
        .expect("test runtime path should be UTF-8");
    let manager = runtime
        .block_on(
            CoreManager::builder(ManagerOptions {
                runtime_dir: Some(runtime_dir.clone()),
                log_sink_enabled: false,
                ..ManagerOptions::default()
            })
            .build(),
        )
        .unwrap();
    let control = CoreControl::spawn(
        manager,
        ControlOptions::new(runtime_dir.join("staging"), runtime_dir.join("working")),
    );
    // Initial: the control executor is alive but idle. Operation: request the
    // partial owner shutdown and drain it. Expected: the independent executor
    // completion signal reports a clean exit; skipping core shutdown leaves it
    // pending and fails the test.
    let owners = StartupOwners {
        core_executor: Some(control.clone()),
        ..StartupOwners::default()
    };

    owners.request_shutdown();
    runtime.block_on(owners.wait_shutdown());

    assert_eq!(
        runtime.block_on(control.until_closed()),
        ExecutorExit::Clean
    );
}

#[test]
fn startup_migrates_a_fresh_install_before_creating_stamped_profile_defaults() {
    use crate::utils::path::PathResolver;
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("config");
    let data = temp.path().join("data");
    let resolved = chimera_paths::PathResolver::with_base_dirs(
        config.try_into().unwrap(),
        data.try_into().unwrap(),
    );
    resolved.create_base_dirs().unwrap();
    let paths = PathResolver::from(&resolved);
    let capture = parking_lot::Mutex::new(None);
    assert!(!paths.chimera_config_path().exists());
    assert!(!paths.profiles_path().exists());

    let runner = super::migrate_before_legacy_defaults(&paths, &capture).unwrap();
    assert!(
        runner.is_none(),
        "no fake pre-step snapshot for a fresh install"
    );
    assert!(capture.lock().is_none());
    assert!(
        paths.chimera_config_path().is_file(),
        "legacy compatibility default is created afterward"
    );
    assert!(paths.clash_guard_overrides_path().is_file());
    let profiles = chimera_migration::document::read_document(&paths.profiles_path(), "profiles")
        .unwrap()
        .expect("post-migration profiles default exists");
    assert_eq!(profiles.schema_revision, Some(4));
    let parsed: chimera_config::profile::Profiles =
        serde_yaml_ng::from_value(serde_yaml_ng::Value::Mapping(profiles.payload)).unwrap();
    assert!(parsed.items.is_empty());
    let first = std::fs::read(paths.profiles_path()).unwrap();
    let first_app = std::fs::read(paths.application_config_path()).unwrap();

    // A later startup must accept the stamped default and leave content unchanged.
    let restarted = super::migrate_before_legacy_defaults(&paths, &capture).unwrap();
    assert!(restarted.is_none());
    assert_eq!(std::fs::read(paths.profiles_path()).unwrap(), first);
    assert_eq!(
        std::fs::read(paths.application_config_path()).unwrap(),
        first_app
    );
}

#[test]
fn migration_failure_does_not_generate_missing_legacy_defaults_or_touch_typed_input() {
    use crate::{startup_failure::StartupStage, utils::path::PathResolver};
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("config");
    let data = temp.path().join("data");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    let paths = PathResolver::with_base_dirs(config, data);
    let original = b"language: en\n";
    std::fs::write(paths.application_config_path(), original).unwrap();
    let capture = parking_lot::Mutex::new(None);
    let error = super::migrate_before_legacy_defaults(&paths, &capture)
        .expect_err("partial typed files must fail migration before defaults are emitted");
    assert!(
        format!("{error:#}").contains("partial typed config"),
        "{error:#}"
    );
    let report = capture
        .lock()
        .clone()
        .expect("migration preparation failure is reported");
    assert_eq!(report.failure.stage, StartupStage::MigrationPrepare);
    assert!(report.backups_dir.is_none());
    assert_eq!(
        std::fs::read(paths.application_config_path()).unwrap(),
        original
    );
    for absent in [
        paths.chimera_config_path(),
        paths.profiles_path(),
        paths.clash_guard_overrides_path(),
    ] {
        assert!(
            !absent.exists(),
            "startup did not generate default {} before migration",
            absent.display()
        );
    }
}

#[test]
fn migration_run_failure_retains_verified_backup_and_never_initializes_defaults() {
    use crate::{startup_failure::StartupStage, utils::path::PathResolver};
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("config");
    let data = temp.path().join("data");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    let paths = PathResolver::with_base_dirs(config, data);
    let invalid = b"enable_system_proxy: [invalid yaml";
    std::fs::write(paths.chimera_config_path(), invalid).unwrap();
    let capture = parking_lot::Mutex::new(None);

    let error = super::migrate_before_legacy_defaults(&paths, &capture)
        .expect_err("invalid legacy YAML must stop client startup");
    assert!(format!("{error:#}").contains("failed to read legacy config"));
    let report = capture
        .lock()
        .clone()
        .expect("migration error report must be captured");
    assert_eq!(report.failure.stage, StartupStage::MigrationRun);
    assert_eq!(report.backups_dir, Some(paths.backups_dir()));
    assert_eq!(std::fs::read(paths.chimera_config_path()).unwrap(), invalid);
    assert!(!paths.clash_guard_overrides_path().exists());
    assert!(!paths.profiles_path().exists());
    assert!(!paths.application_config_path().exists());
    assert!(!paths.session_state_path().exists());
    assert!(!paths.clash_config_path().exists());
    let snapshots = std::fs::read_dir(paths.backups_dir())
        .unwrap()
        .collect::<std::io::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(snapshots.len(), 1);
    let snapshot = snapshots[0].path();
    assert_eq!(
        std::fs::read(snapshot.join("config/chimera-config.yaml")).unwrap(),
        invalid
    );
    assert!(!snapshot.join("config/clash-guard-overrides.yaml").exists());
    assert!(!snapshot.join("config/profiles.yaml").exists());
}
