use super::endpoint::{
    ApiChanges, ControlEndpoint, CoreStatusSnapshot, CoreSubmission, ExecutionHost,
};
#[cfg(test)]
use axum::Router;
use chimera_core_manager::{CoreError, CoreErrorKind, OperationId};
use chimera_ipc::api::{
    core::v2::{CoreApiConnection, OperationInfo, OperationOutputInfo, OperationPhase},
    status::{CoreControllerInfo, CoreStateDetail},
};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;
pub struct Endpoint {
    pub(super) host: ExecutionHost,
    pub binding: watch::Sender<Option<CoreApiConnection>>,
}

#[async_trait::async_trait]
impl ControlEndpoint for Endpoint {
    fn host(&self) -> ExecutionHost {
        self.host
    }

    async fn api_connection(&self) -> Result<Option<CoreApiConnection>, CoreError> {
        Ok(self.binding.borrow().clone())
    }

    async fn api_changes(&self) -> Result<Option<ApiChanges>, CoreError> {
        Ok(Some(Box::pin(futures_util::stream::unfold(
            self.binding.subscribe(),
            |mut rx| async move {
                rx.changed().await.ok()?;
                Some((Ok(()), rx))
            },
        ))))
    }

    async fn status(&self) -> Result<CoreStatusSnapshot, CoreError> {
        Ok(CoreStatusSnapshot {
            instance_id: None,
            controller: None,
            state: Some(if self.binding.borrow().is_some() {
                CoreStateDetail::Running { epoch: 1, pid: 7 }
            } else {
                CoreStateDetail::Stopped { reason: None }
            }),
            state_changed_at: 0,
            revision: None,
            source_hash: None,
            healthy: Some(true),
            applied_kind: None,
        })
    }

    async fn submit(&self, submission: CoreSubmission) -> Result<OperationInfo, CoreError> {
        if !matches!(
            submission.envelope.command,
            chimera_core_manager::CoreCommand::Stop
        ) {
            return Err(CoreError::new(
                CoreErrorKind::Internal,
                "test accepts only stop",
                false,
            ));
        }
        self.binding.send_replace(None);
        Ok(OperationInfo {
            id: submission.envelope.operation_id.to_string(),
            phase: OperationPhase::Succeeded,
            output: Some(OperationOutputInfo::Stopped),
            error: None,
        })
    }

    async fn wait_operation(&self, _: OperationId, _: Duration) -> Option<OperationInfo> {
        None
    }
}

pub fn endpoint(url: String) -> Arc<Endpoint> {
    let (binding, _) = watch::channel(Some(CoreApiConnection {
        instance_id: "first-process".into(),
        controller: CoreControllerInfo::Http(url),
        secret: None,
    }));
    Arc::new(Endpoint {
        binding,
        host: ExecutionHost::Local,
    })
}

#[cfg(test)]
pub async fn server(router: Router) -> (String, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    (url, task)
}

use super::{
    CoreClient as CoreClientV2,
    endpoint::{CheckSubmission, CheckSupport},
    service_actor::ServiceClient,
};
struct IdleEndpoint;

#[async_trait::async_trait]
impl crate::actor_v2::endpoint::ControlEndpoint for IdleEndpoint {
    fn host(&self) -> ExecutionHost {
        ExecutionHost::Local
    }

    async fn check_config(&self, _submission: CheckSubmission) -> CheckSupport {
        CheckSupport::Ran(Ok(()))
    }

    async fn submit(
        &self,
        submission: crate::actor_v2::endpoint::CoreSubmission,
    ) -> std::result::Result<
        chimera_ipc::api::core::v2::OperationInfo,
        chimera_core_manager::CoreError,
    > {
        Ok(successful_reconcile(submission.envelope.operation_id))
    }

    async fn wait_operation(
        &self,
        id: chimera_core_manager::OperationId,
        _timeout: std::time::Duration,
    ) -> Option<chimera_ipc::api::core::v2::OperationInfo> {
        Some(successful_reconcile(id))
    }

    async fn status(
        &self,
    ) -> std::result::Result<
        crate::actor_v2::endpoint::CoreStatusSnapshot,
        chimera_core_manager::CoreError,
    > {
        Ok(crate::actor_v2::endpoint::CoreStatusSnapshot {
            instance_id: None,
            controller: None,
            state: Some(chimera_ipc::api::status::CoreStateDetail::Stopped { reason: None }),
            state_changed_at: 0,
            revision: None,
            source_hash: None,
            healthy: Some(true),
            applied_kind: None,
        })
    }
}
pub fn successful_reconcile(
    id: chimera_core_manager::OperationId,
) -> chimera_ipc::api::core::v2::OperationInfo {
    chimera_ipc::api::core::v2::OperationInfo {
        id: id.to_string(),
        phase: chimera_ipc::api::core::v2::OperationPhase::Succeeded,
        output: Some(chimera_ipc::api::core::v2::OperationOutputInfo::Reconciled(
            chimera_ipc::api::core::v2::ReconcileOutcomeInfo {
                outcome: chimera_ipc::api::core::v2::ReconcileOutcomeKind::Started,
                revision: chimera_ipc::api::status::ConfigRevisionInfo {
                    epoch: 1,
                    generation: 1,
                    source_hash: "source".into(),
                    effective_hash: "effective".into(),
                },
                warning: None,
                failed_apply: None,
            },
        )),
        error: None,
    }
}

pub struct IdleServiceAdapter;

#[async_trait::async_trait]
impl chimera_contracts::service::ServiceProcessControl for IdleServiceAdapter {
    async fn probe(
        &self,
    ) -> std::result::Result<String, chimera_contracts::service::ServiceCommandError> {
        Ok(serde_json::to_string(&chimera_ipc::types::StatusInfo {
            name: std::borrow::Cow::Borrowed("test-service"),
            version: std::borrow::Cow::Borrowed("test"),
            status: chimera_ipc::types::ServiceStatus::NotInstalled,
            server: None,
        })
        .expect("test service status serializes"))
    }

    async fn install(
        &self,
    ) -> std::result::Result<(), chimera_contracts::service::ServiceCommandError> {
        Ok(())
    }

    async fn uninstall(
        &self,
    ) -> std::result::Result<(), chimera_contracts::service::ServiceCommandError> {
        Ok(())
    }

    async fn start_daemon(
        &self,
    ) -> std::result::Result<(), chimera_contracts::service::ServiceCommandError> {
        Ok(())
    }

    async fn stop_daemon(
        &self,
    ) -> std::result::Result<(), chimera_contracts::service::ServiceCommandError> {
        Ok(())
    }

    async fn update(
        &self,
    ) -> std::result::Result<(), chimera_contracts::service::ServiceCommandError> {
        Ok(())
    }
    async fn restart_daemon(&self) -> Result<(), chimera_contracts::service::ServiceCommandError> {
        Ok(())
    }
}

impl crate::actor_v2::service_actor::ServiceEndpointFactory for IdleServiceAdapter {
    fn endpoint(&self) -> crate::actor_v2::endpoint::EndpointHandle {
        Arc::new(IdleEndpoint)
    }
}

pub async fn test_v2_clients() -> (CoreClientV2, ServiceClient) {
    test_v2_clients_with_endpoint(test_idle_endpoint()).await
}

/// A core that answers nothing, for tests whose subject is the facade
/// rather than the running core.
pub fn test_idle_endpoint() -> crate::actor_v2::endpoint::EndpointHandle {
    Arc::new(IdleEndpoint)
}

pub async fn test_v2_clients_with_endpoint(
    endpoint: crate::actor_v2::endpoint::EndpointHandle,
) -> (CoreClientV2, ServiceClient) {
    let core = CoreClientV2::spawn(endpoint).await.unwrap();
    let service = {
        let process_control = Arc::new(IdleServiceAdapter);
        ServiceClient::spawn(process_control.clone(), process_control, 0)
    }
    .await
    .unwrap();
    (core, service)
}
