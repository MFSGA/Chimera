//! The upstream listener contract and serial owner, using only local adapters for now.
use super::*;
use crate::client::local_socket::LocalSocketFault;
use chimera_config::application::LocalSocketAccessConfig;
use chimera_contracts::runtime::{DegradationReason, RuntimeCommitStatus};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct FakeLocalSocket {
    configured: Mutex<Vec<LocalSocketAccessConfig>>,
    fault: Mutex<Option<LocalSocketFault>>,
    fail: Mutex<bool>,
    shutdowns: Mutex<u32>,
    enabled: Mutex<bool>,
}

impl FakeLocalSocket {
    fn configurations(&self) -> Vec<LocalSocketAccessConfig> {
        self.configured.lock().clone()
    }
}

#[async_trait::async_trait]
impl LocalSocketControl for FakeLocalSocket {
    async fn status(&self) -> anyhow::Result<LocalSocketStatus> {
        let enabled = *self.enabled.lock();
        let fault = *self.fault.lock();
        Ok(LocalSocketStatus {
            enabled: enabled && fault.is_none(),
            endpoint: (enabled && fault.is_none()).then(|| "/tmp/test-rpc.sock".into()),
            fault,
        })
    }

    async fn configure(
        &self,
        config: &LocalSocketAccessConfig,
    ) -> anyhow::Result<LocalSocketStatus> {
        self.configured.lock().push(config.clone());
        anyhow::ensure!(!*self.fail.lock(), "local socket failure");
        *self.enabled.lock() = config.enabled;
        if !config.enabled {
            return Ok(LocalSocketStatus::default());
        }
        if let Some(fault) = *self.fault.lock() {
            return Ok(LocalSocketStatus {
                enabled: false,
                endpoint: None,
                fault: Some(fault),
            });
        }
        Ok(LocalSocketStatus {
            enabled: true,
            endpoint: Some("/tmp/test-rpc.sock".into()),
            fault: None,
        })
    }

    async fn shutdown(&self) -> anyhow::Result<()> {
        *self.shutdowns.lock() += 1;
        *self.enabled.lock() = false;
        Ok(())
    }
}

async fn fixture() -> (
    RemoteAccessClient,
    ApplicationClient,
    Arc<FakeLocalSocket>,
    CancellationToken,
    TaskTracker,
) {
    let application = ApplicationClient::legacy().unwrap();
    let listener = Arc::new(FakeLocalSocket::default());
    let shutdown = CancellationToken::new();
    let tasks = TaskTracker::new();
    let client = RemoteAccessClient::spawn(
        RemoteAccessArgs {
            application: application.clone(),
            http: None,
            local_socket: Some(listener.clone()),
            shutdown: shutdown.clone(),
        },
        &tasks,
    )
    .await
    .unwrap();
    (client, application, listener, shutdown, tasks)
}

fn enabled() -> RemoteAccessConfig {
    RemoteAccessConfig {
        local_socket: LocalSocketAccessConfig { enabled: true },
        ..Default::default()
    }
}

async fn finish(shutdown: CancellationToken, tasks: TaskTracker) {
    shutdown.cancel();
    tasks.close();
    tokio::time::timeout(std::time::Duration::from_secs(5), tasks.wait())
        .await
        .unwrap();
}

#[tokio::test]
async fn local_socket_commit_precedes_listener_and_reports_unchanged_runtime() {
    let (owner, app, socket, shutdown, tasks) = fixture().await;
    let result = owner.set(enabled()).await.unwrap();
    let MutationOutcome::Committed { commits, .. } = result else {
        panic!("expected commit")
    };
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0].source_version, *app.snapshot().version);
    assert_eq!(commits[0].runtime, RuntimeCommitStatus::Unchanged);
    assert_eq!(owner.config(), enabled());
    assert_eq!(
        socket.configurations(),
        vec![LocalSocketAccessConfig { enabled: true }]
    );
    assert!(owner.local_socket_status().await.unwrap().enabled);
    finish(shutdown, tasks).await;
    assert_eq!(*socket.shutdowns.lock(), 1);
}

#[tokio::test]
async fn bind_failure_reports_degradation_without_rolling_back_committed_settings() {
    let (owner, app, socket, shutdown, tasks) = fixture().await;
    *socket.fault.lock() = Some(LocalSocketFault::BindFailed);
    let result = owner.set(enabled()).await.unwrap();
    assert!(
        matches!(result.degradations(), [d] if matches!(d.reason, DegradationReason::LocalSocketUnavailable))
    );
    assert!(app.snapshot().state.remote_access.local_socket.enabled);
    assert!(!owner.local_socket_status().await.unwrap().enabled);
    finish(shutdown, tasks).await;
}

#[tokio::test]
async fn http_without_an_adapter_never_commits_or_enables_local_socket() {
    let (owner, app, socket, shutdown, tasks) = fixture().await;
    let before = app.snapshot();
    let mut requested = enabled();
    requested.http.enabled = true;
    let error = owner.set(requested).await.unwrap_err();
    assert!(matches!(
        error,
        SetRemoteAccessError::Server {
            source: HttpServerControlError::ChangeUnsupported
        }
    ));
    assert_eq!(app.snapshot().version, before.version);
    assert_eq!(owner.config(), RemoteAccessConfig::default());
    assert!(socket.configurations().is_empty());
    finish(shutdown, tasks).await;
}

#[tokio::test]
async fn repeated_same_setting_retries_listener_without_http_owner() {
    let (owner, _, socket, shutdown, tasks) = fixture().await;
    *socket.fail.lock() = true;
    assert!(
        !owner
            .set(enabled())
            .await
            .unwrap()
            .degradations()
            .is_empty()
    );
    *socket.fail.lock() = false;
    assert!(
        owner
            .set(enabled())
            .await
            .unwrap()
            .degradations()
            .is_empty()
    );
    assert!(owner.local_socket_status().await.unwrap().enabled);
    assert_eq!(socket.configurations().len(), 2);
    finish(shutdown, tasks).await;
    assert!(matches!(
        owner.set(RemoteAccessConfig::default()).await,
        Err(SetRemoteAccessError::OwnerStopped)
    ));
}
