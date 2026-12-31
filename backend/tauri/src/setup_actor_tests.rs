//! Ref-style partial startup: exercise actual actor/mailbox owners without
//! starting the desktop's existing LegacyCoreBridge in parallel.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use super::tests::Endpoint;
use chimera_contracts::service::{ServiceCommandError, ServiceProcessControl};
use chimera_core::actor_v2::{
    endpoint::{EndpointHandle, ExecutionHost},
    service_endpoint_factory::IpcServiceEndpointFactory,
};
use chimera_ipc::types::{ServiceStatus, StatusInfo};

#[derive(Default)]
struct OfflineService {
    probes: AtomicUsize,
}

#[derive(Default)]
struct PersistentlyStoppedService {
    starts: AtomicUsize,
    unreadable: std::sync::atomic::AtomicBool,
}

#[async_trait::async_trait]
impl ServiceProcessControl for PersistentlyStoppedService {
    async fn probe(&self) -> Result<String, ServiceCommandError> {
        if self.unreadable.load(Ordering::SeqCst) {
            return Ok("unparseable daemon status".into());
        }
        Ok(serde_json::to_string(&StatusInfo {
            name: "chimera-service".into(),
            version: chimera_core::service::compat::REQUIRED_SERVICE_MIN.into(),
            status: ServiceStatus::Stopped,
            server: None,
        })
        .unwrap())
    }

    async fn install(&self) -> Result<(), ServiceCommandError> {
        panic!("endpoint-down recovery must not install a daemon")
    }
    async fn update(&self) -> Result<(), ServiceCommandError> {
        panic!("endpoint-down recovery must not update a daemon")
    }
    async fn uninstall(&self) -> Result<(), ServiceCommandError> {
        panic!("endpoint-down recovery must not uninstall a daemon")
    }
    async fn start_daemon(&self) -> Result<(), ServiceCommandError> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        // Simulate a successful helper that could not bring the daemon up.
        // Recovery must still honor the Actor's bounded retry budget.
        Ok(())
    }
    async fn stop_daemon(&self) -> Result<(), ServiceCommandError> {
        panic!("endpoint-down recovery must not stop a daemon")
    }
    async fn restart_daemon(&self) -> Result<(), ServiceCommandError> {
        panic!("endpoint-down recovery must not issue a restart command")
    }
}

#[async_trait::async_trait]
impl ServiceProcessControl for OfflineService {
    async fn probe(&self) -> Result<String, ServiceCommandError> {
        self.probes.fetch_add(1, Ordering::SeqCst);
        Ok(serde_json::to_string(&StatusInfo {
            name: "chimera-service".into(),
            version: chimera_core::service::compat::REQUIRED_SERVICE_MIN.into(),
            status: ServiceStatus::NotInstalled,
            server: None,
        })
        .unwrap())
    }

    async fn install(&self) -> Result<(), ServiceCommandError> {
        panic!("actor startup must not install an absent daemon")
    }

    async fn update(&self) -> Result<(), ServiceCommandError> {
        panic!("actor startup must not update an absent daemon")
    }

    async fn uninstall(&self) -> Result<(), ServiceCommandError> {
        panic!("actor startup must not uninstall an absent daemon")
    }

    async fn start_daemon(&self) -> Result<(), ServiceCommandError> {
        panic!("actor startup must not start an absent daemon")
    }

    async fn stop_daemon(&self) -> Result<(), ServiceCommandError> {
        panic!("actor startup must not stop an absent daemon")
    }

    async fn restart_daemon(&self) -> Result<(), ServiceCommandError> {
        panic!("actor startup must not restart an absent daemon")
    }
}

#[tokio::test]
async fn composed_client_shutdown_cancels_setup_owned_siblings() {
    let owners = super::StartupOwners::default();
    let daemon = Arc::new(OfflineService::default());
    let service = chimera_core::actor_v2::service_actor::ServiceClient::spawn(
        daemon,
        Arc::new(IpcServiceEndpointFactory::new(|| -> EndpointHandle {
            panic!("an offline daemon must never create a Core endpoint")
        })),
        3,
    )
    .await
    .expect("spawn production ServiceActor");
    service.drain_on_shutdown(&owners.tasks, owners.shutdown.child_token());

    let sibling = owners.shutdown.child_token();
    let (done_tx, done_rx) = tokio::sync::oneshot::channel();
    owners.tasks.spawn(async move {
        sibling.cancelled().await;
        let _ = done_tx.send(());
    });

    // Exercise the actual setup -> ClientSetupArgs token handoff. The
    // composed client cancels this token and closes this same tracker.
    let client_shutdown = owners.client_shutdown_token();
    client_shutdown.cancel();
    owners.tasks.close();
    let root_cancelled = owners.shutdown.is_cancelled();
    // Ensure the deliberately broken case cannot leak actors from the test.
    if !root_cancelled {
        owners.request_shutdown();
    }
    tokio::time::timeout(Duration::from_secs(5), owners.tasks.wait())
        .await
        .expect("setup-owned tasks must drain on client exit");
    done_rx.await.expect("setup sibling observed cancellation");
    assert!(
        root_cancelled,
        "the composed client must cancel the root, not a child"
    );
    assert!(
        service.probe().await.is_err(),
        "ServiceActor must be closed"
    );
}

#[test]
fn synchronous_tauri_setup_registers_service_drain_on_the_runtime() {
    // E2E regression: the real Tauri setup callback runs on the main thread.
    // Calling ServiceClient::drain_on_shutdown here without entering Tokio
    // previously panicked and exited the desktop app with code 101.
    assert!(
        tokio::runtime::Handle::try_current().is_err(),
        "this test must start outside a Tokio reactor"
    );

    let offline = Arc::new(OfflineService::default());
    let factory = Arc::new(IpcServiceEndpointFactory::new(|| -> EndpointHandle {
        panic!("an uninstalled daemon must not create a Core endpoint")
    }));
    let dir = tempfile::tempdir().unwrap();
    let paths = super::tests::test_paths(&dir);
    let commands = Arc::new(Mutex::new(Vec::new()));
    let mut owners = super::StartupOwners::default();
    let (_, service, jobs) = tauri::async_runtime::block_on(super::start_runtime_owners(
        &tauri::async_runtime::block_on(
            chimera_core::client::activity::ActivityLogClient::spawn_local(
                &owners.shutdown,
                &owners.tasks,
            ),
        )
        .unwrap(),
        &mut owners,
        Arc::new(Endpoint(commands.clone())),
        offline,
        factory,
        &paths,
        chimera_core::client::jobs::capture(),
    ))
    .expect("all three startup owners run on Tauri's runtime");
    tauri::async_runtime::block_on(async {
        jobs.inspect().await.unwrap();
        assert!(commands.lock().unwrap().is_empty());
        owners.request_shutdown();
        tokio::time::timeout(Duration::from_secs(5), owners.wait_shutdown())
            .await
            .expect("registered ServiceActor shutdown watcher must drain");
        assert_eq!(*commands.lock().unwrap(), ["core stop"]);
        assert!(jobs.inspect().await.is_err(), "Jobs must be closed");
        assert!(
            service.probe().await.is_err(),
            "ServiceActor must be closed"
        );
    });
}

#[tokio::test]
async fn lifecycle_service_probe_and_settlement_use_ref_actor_not_facade() {
    use crate::client::core_lifecycle::{LegacyServiceBridge, ports::ServiceLifecyclePort};

    let daemon = Arc::new(OfflineService::default());
    let service = chimera_core::actor_v2::service_actor::ServiceClient::spawn(
        daemon.clone(),
        Arc::new(IpcServiceEndpointFactory::new(|| -> EndpointHandle {
            panic!("an offline daemon must never create a Core endpoint")
        })),
        3,
    )
    .await
    .expect("spawn production ServiceActor");
    // A test-only Facade has no production OS process executor or Service
    // ownership. Any successful probe here must have come from ServiceActor.
    let adapter = LegacyServiceBridge::with_actor(
        Arc::new(crate::core::actor_v2::facade::CoreFacade::new_local()),
        service.clone(),
    );

    let mut status_updates = ServiceLifecyclePort::actor_status_updates(&adapter)
        .expect("production Service bridge must subscribe to ref ServiceActor");
    let observed = ServiceLifecyclePort::probe(&adapter)
        .await
        .expect("ServiceActor probe must remain authoritative");
    assert_eq!(observed.name, "chimera-service");
    assert_eq!(
        observed.version,
        chimera_core::service::compat::REQUIRED_SERVICE_MIN
    );
    assert_eq!(observed.status, ServiceStatus::NotInstalled);
    assert!(daemon.probes.load(Ordering::SeqCst) > 0);
    let actor_status = ServiceLifecyclePort::actor_status(&adapter)
        .expect("production bridge must read ref ServiceActor generation");
    assert_eq!(
        actor_status.phase,
        chimera_core::actor_v2::service_policy::ServicePhase::NotInstalled
    );
    assert_eq!(
        actor_status.ready_generation,
        service.status().ready_generation
    );
    // A direct ref Actor probe must reach the same receiver used by the
    // production startup-recovery observer. Do not create a second watch.
    tokio::time::timeout(Duration::from_secs(5), status_updates.changed())
        .await
        .expect("the ref ServiceActor watch must notify subscribers")
        .expect("the ServiceActor status channel must remain open");
    assert_eq!(
        status_updates.borrow_and_update().ready_generation,
        actor_status.ready_generation
    );
    assert!(
        ServiceLifecyclePort::command_settled(&adapter).await,
        "the ref Actor should confirm no outstanding OS command"
    );

    let tasks = tokio_util::task::TaskTracker::new();
    let shutdown = tokio_util::sync::CancellationToken::new();
    service.drain_on_shutdown(&tasks, shutdown.clone());
    shutdown.cancel();
    tasks.close();
    tokio::time::timeout(Duration::from_secs(5), tasks.wait())
        .await
        .expect("ServiceActor must drain on shutdown");
    assert!(
        ServiceLifecyclePort::probe(&adapter).await.is_err(),
        "a drained actor must not fall back to Facade probe"
    );
    assert!(
        !ServiceLifecyclePort::command_settled(&adapter).await,
        "an unreachable actor cannot prove the last OS helper settled"
    );
}

#[tokio::test]
async fn service_endpoint_recovery_uses_ref_actor_restart_budget_not_facade_counter() {
    use crate::client::core_lifecycle::{LegacyServiceBridge, ports::ServiceLifecyclePort};
    use chimera_core::actor_v2::service_router::ServicePhase as RefServicePhase;

    let daemon = Arc::new(PersistentlyStoppedService::default());
    let service = chimera_core::actor_v2::service_actor::ServiceClient::spawn(
        daemon.clone(),
        Arc::new(IpcServiceEndpointFactory::new(|| -> EndpointHandle {
            panic!("a persistently stopped daemon cannot supply a Core endpoint")
        })),
        3,
    )
    .await
    .expect("spawn ref ServiceActor");
    let facade = Arc::new(crate::core::actor_v2::facade::CoreFacade::new_local());
    let adapter = LegacyServiceBridge::with_actor(facade.clone(), service.clone());

    assert_eq!(service.status().phase, RefServicePhase::DaemonStopped);
    // An unreadable probe is Unknown: it cannot authorize a restart.
    daemon.unreadable.store(true, Ordering::SeqCst);
    {
        let mut lease = ServiceLifecyclePort::begin_transition(&adapter)
            .await
            .expect("acquire exclusive host lease");
        lease.report_endpoint_down().await.unwrap();
    }
    assert_eq!(daemon.starts.load(Ordering::SeqCst), 0);
    assert_eq!(ServiceLifecyclePort::restart_policy(&adapter).attempts, 0);
    daemon.unreadable.store(false, Ordering::SeqCst);

    for expected in 1..=3 {
        let mut lease = ServiceLifecyclePort::begin_transition(&adapter)
            .await
            .expect("acquire exclusive host lease");
        lease.report_endpoint_down().await.unwrap();
        drop(lease);
        assert_eq!(daemon.starts.load(Ordering::SeqCst), expected);
        let policy = ServiceLifecyclePort::restart_policy(&adapter);
        assert_eq!(policy.attempts as usize, expected);
        assert!(!policy.exhausted);
        assert_eq!(
            facade.service_restart_policy().attempts,
            0,
            "production endpoint recovery must never increment Facade's duplicate counter"
        );
    }

    {
        let mut lease = ServiceLifecyclePort::begin_transition(&adapter)
            .await
            .expect("acquire exclusive host lease");
        lease.report_endpoint_down().await.unwrap();
    }
    assert_eq!(daemon.starts.load(Ordering::SeqCst), 3);
    assert!(ServiceLifecyclePort::restart_policy(&adapter).exhausted);
    assert_eq!(service.status().phase, RefServicePhase::Exhausted);

    // An explicit user start is an Actor command, not an implicit retry.
    // It re-arms the same budget that endpoint recovery exhausted.
    service
        .start_daemon()
        .await
        .expect("explicit daemon start settles");
    assert_eq!(daemon.starts.load(Ordering::SeqCst), 4);
    assert_eq!(ServiceLifecyclePort::restart_policy(&adapter).attempts, 0);
    assert!(!ServiceLifecyclePort::restart_policy(&adapter).exhausted);
    {
        let mut lease = ServiceLifecyclePort::begin_transition(&adapter)
            .await
            .expect("rearmed Service owner lease");
        lease.report_endpoint_down().await.unwrap();
    }
    assert_eq!(daemon.starts.load(Ordering::SeqCst), 5);
    assert_eq!(ServiceLifecyclePort::restart_policy(&adapter).attempts, 1);

    let tasks = tokio_util::task::TaskTracker::new();
    let shutdown = tokio_util::sync::CancellationToken::new();
    service.drain_on_shutdown(&tasks, shutdown.clone());
    shutdown.cancel();
    tasks.close();
    tokio::time::timeout(Duration::from_secs(5), tasks.wait())
        .await
        .expect("ref ServiceActor should drain after recovery test");
}

#[tokio::test]
async fn actor_owners_follow_ref_spawn_order_and_drain_on_failed_setup() {
    let mut owners = super::StartupOwners::default();
    let offline = Arc::new(OfflineService::default());
    let factory = Arc::new(IpcServiceEndpointFactory::new(|| -> EndpointHandle {
        panic!("a not-installed service must never supply a core endpoint")
    }));
    let dir = tempfile::tempdir().unwrap();
    let paths = super::tests::test_paths(&dir);
    let commands = Arc::new(Mutex::new(Vec::new()));
    let (core, service, jobs) = super::start_runtime_owners(
        &chimera_core::client::activity::ActivityLogClient::spawn_local(
            &owners.shutdown,
            &owners.tasks,
        )
        .await
        .unwrap(),
        &mut owners,
        Arc::new(Endpoint(commands.clone())),
        offline.clone(),
        factory.clone(),
        &paths,
        chimera_core::client::jobs::capture(),
    )
    .await
    .expect("spawn all three runtime owners");
    jobs.inspect().await.unwrap();
    assert!(paths.jobs_path().is_file());
    assert!(!paths.app_data_dir().join("jobs.redb").exists());

    assert!(
        owners.core.is_some(),
        "partial Core ownership must be retained"
    );
    assert!(
        owners.core_executor.is_none(),
        "must not duplicate the core owner"
    );
    assert_eq!(core.status().host, ExecutionHost::Local);
    assert_eq!(service.status().status, ServiceStatus::NotInstalled);
    assert!(offline.probes.load(Ordering::SeqCst) >= 1);

    // A second startup would fork two routing authorities. Reject before
    // starting any second Service process adapter or endpoint.
    let duplicate = super::start_runtime_owners(
        &chimera_core::client::activity::ActivityLogClient::spawn_local(
            &owners.shutdown,
            &owners.tasks,
        )
        .await
        .unwrap(),
        &mut owners,
        Arc::new(Endpoint(commands.clone())),
        offline,
        factory,
        &paths,
        chimera_core::client::jobs::capture(),
    )
    .await;
    assert!(
        duplicate.is_err_and(|error| error.to_string().contains("another Core owner")),
        "duplicate actor composition must be refused"
    );

    assert!(commands.lock().unwrap().is_empty());
    owners.request_shutdown();
    tokio::time::timeout(Duration::from_secs(5), owners.wait_shutdown())
        .await
        .expect("partial owners must drain promptly");
    assert_eq!(*commands.lock().unwrap(), ["core stop"]);
    assert!(jobs.inspect().await.is_err());
    let _reopened = redb::Database::open(paths.jobs_path()).unwrap();
    assert!(
        core.connected_endpoint().await.is_err(),
        "the Core Actor must be drained"
    );
    assert!(
        service.probe().await.is_err(),
        "the Service Actor must be drained"
    );
}

#[tokio::test]
async fn routed_bootstrap_refuses_a_legacy_core_owner_without_probing_service() {
    use chimera_core_manager::{ControlOptions, CoreControl, CoreManager, ManagerOptions};

    let directory = tempfile::tempdir().unwrap();
    let runtime_dir = camino::Utf8PathBuf::from_path_buf(directory.path().join("runtime"))
        .expect("runtime dir should be UTF-8");
    let manager = CoreManager::builder(ManagerOptions {
        runtime_dir: Some(runtime_dir.clone()),
        log_sink_enabled: false,
        ..ManagerOptions::default()
    })
    .build()
    .await
    .unwrap();
    let control = CoreControl::spawn(
        manager,
        ControlOptions::new(runtime_dir.join("staging"), runtime_dir.join("working")),
    );
    let mut owners = super::StartupOwners {
        core_executor: Some(control.clone()),
        ..super::StartupOwners::default()
    };
    let offline = Arc::new(OfflineService::default());
    let commands = Arc::new(Mutex::new(Vec::new()));
    let result = super::start_runtime_owners(
        &chimera_core::client::activity::ActivityLogClient::spawn_local(
            &owners.shutdown,
            &owners.tasks,
        )
        .await
        .unwrap(),
        &mut owners,
        Arc::new(Endpoint(commands.clone())),
        offline.clone(),
        Arc::new(IpcServiceEndpointFactory::new(|| -> EndpointHandle {
            panic!("a duplicate owner must never create a Service endpoint")
        })),
        &super::tests::test_paths(&directory),
        chimera_core::client::jobs::capture(),
    )
    .await;
    assert!(
        result
            .err()
            .is_some_and(|error| error.to_string().contains("another Core owner")),
        "the old and ref Core owners must be mutually exclusive"
    );
    assert_eq!(offline.probes.load(Ordering::SeqCst), 0);
    assert!(owners.core.is_none());
    assert!(commands.lock().unwrap().is_empty());

    owners.request_shutdown();
    owners.wait_shutdown().await;
    assert_eq!(
        control.until_closed().await,
        chimera_core_manager::ExecutorExit::Clean
    );
}

#[tokio::test]
async fn partial_production_core_drains_router_then_local_executor() {
    use chimera_core_manager::{ControlOptions, CoreControl, CoreManager, ManagerOptions};

    let directory = tempfile::tempdir().unwrap();
    let runtime_dir = camino::Utf8PathBuf::from_path_buf(directory.path().join("runtime"))
        .expect("runtime directory is UTF-8");
    let manager = CoreManager::builder(ManagerOptions {
        runtime_dir: Some(runtime_dir.clone()),
        log_sink_enabled: false,
        ..ManagerOptions::default()
    })
    .build()
    .await
    .unwrap();
    let control = CoreControl::spawn(
        manager,
        ControlOptions::new(runtime_dir.join("staging"), runtime_dir.join("working")),
    );
    let router = chimera_core::actor_v2::CoreClient::spawn(Arc::new(
        chimera_core::actor_v2::endpoint::LocalEndpoint::new(control.clone()),
    ))
    .await
    .unwrap();
    let owners = super::StartupOwners {
        core: Some(router.clone()),
        core_executor: Some(control.clone()),
        ..super::StartupOwners::default()
    };

    owners.request_shutdown();
    tokio::time::timeout(Duration::from_secs(5), owners.wait_shutdown())
        .await
        .expect("both ref Core Actor and local executor must drain");

    assert!(
        router.connected_endpoint().await.is_err(),
        "the Core Actor mailbox must close after partial startup cleanup"
    );
    assert_eq!(
        control.until_closed().await,
        chimera_core_manager::ExecutorExit::Clean,
        "CoreControl executor must not leak after router termination"
    );
}
