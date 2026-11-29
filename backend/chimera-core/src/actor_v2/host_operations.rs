//! Host protocol operations over the selected endpoint. Terminal results
//! are checked before reporting success; uncertain outcomes remain isolated.
use super::endpoint::{ControlEndpoint, CoreStatusSnapshot as HostStatusSnapshot};
use crate::client::{
    clash_info::ClashInfo,
    core_lifecycle::status::{CoreStatusSnapshot, RunType},
};
use anyhow::Context;
use chimera_core_manager::{
    CoreCommand, CoreCommandEnvelope, CoreErrorKind, CoreOwner, OperationId,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub fn service_clash_info(
    mut info: ClashInfo,
    connection: chimera_ipc::api::core::v2::CoreApiConnection,
) -> anyhow::Result<ClashInfo> {
    use chimera_ipc::api::status::CoreControllerInfo;

    let CoreControllerInfo::Http(address) = connection.controller else {
        anyhow::bail!("the service core API uses a non-HTTP controller transport");
    };
    let url = url::Url::parse(&address).context("invalid service core API URL")?;
    if url.scheme() != "http" {
        anyhow::bail!("the service core API uses an unsupported URL scheme");
    }
    let host = match url.host().context("service core API URL has no host")? {
        url::Host::Ipv6(address) => format!("[{address}]"),
        host => host.to_string(),
    };
    let port = url
        .port_or_known_default()
        .context("service core API URL has no usable port")?;
    info.server = format!("{host}:{port}");
    info.secret = connection.secret;
    Ok(info)
}

pub fn project_service_status(status: HostStatusSnapshot, run_type: RunType) -> CoreStatusSnapshot {
    use chimera_ipc::api::status::{CoreState, CoreStateDetail};

    let state = match status.state {
        Some(CoreStateDetail::Running { .. }) => CoreState::Running,
        Some(CoreStateDetail::Stopped { reason }) => CoreState::Stopped(reason),
        Some(
            CoreStateDetail::Starting { .. }
            | CoreStateDetail::Restarting { .. }
            | CoreStateDetail::Switching { .. }
            | CoreStateDetail::Stopping { .. },
        )
        | None => CoreState::Stopped(None),
    };
    CoreStatusSnapshot {
        instance_id: status.instance_id,
        state,
        state_changed_at: status.state_changed_at,
        run_type,
    }
}

async fn service_core_operation(
    endpoint: impl ControlEndpoint,
    command: CoreCommand,
    outcome_uncertain: Arc<AtomicBool>,
    operation: &'static str,
) -> anyhow::Result<chimera_ipc::api::core::v2::OperationOutputInfo> {
    use chimera_ipc::api::core::v2::OperationPhase;

    let operation_id = OperationId::generate();
    let submission = crate::actor_v2::endpoint::CoreSubmission {
        expected_owner: None,
        envelope: CoreCommandEnvelope {
            operation_id,
            command,
        },
        core_type: None,
    };
    let mut result = match endpoint.submit(submission).await {
        Ok(result) => result,
        Err(error) => {
            mark_service_operation_uncertain(error.kind, &outcome_uncertain);
            return Err(anyhow::Error::new(error)
                .context(format!("service core {operation} admission failed")));
        }
    };

    if matches!(
        result.phase,
        OperationPhase::Queued | OperationPhase::Running
    ) {
        result = match endpoint
            .wait_operation(operation_id, Duration::from_secs(60))
            .await
        {
            Some(result) => result,
            None => {
                outcome_uncertain.store(true, Ordering::Release);
                anyhow::bail!("service core {operation} outcome could not be observed");
            }
        };
    }
    if result.id != operation_id.to_string() {
        outcome_uncertain.store(true, Ordering::Release);
        anyhow::bail!("service returned a different core {operation} operation id");
    }

    match (result.phase, result.output) {
        (OperationPhase::Succeeded, Some(output)) => Ok(output),
        (OperationPhase::Failed, _) => Err(anyhow::Error::new(service_operation_error(
            operation_id,
            result.error,
            &outcome_uncertain,
            operation,
        ))),
        (OperationPhase::Queued | OperationPhase::Running, _) => {
            outcome_uncertain.store(true, Ordering::Release);
            anyhow::bail!("service core {operation} is still running; its outcome is uncertain");
        }
        (OperationPhase::Succeeded, _) => {
            outcome_uncertain.store(true, Ordering::Release);
            anyhow::bail!("service core {operation} completed without a result");
        }
    }
}

pub async fn stop_service_core(
    endpoint: impl ControlEndpoint,
    outcome_uncertain: Arc<AtomicBool>,
    expected_owner: Option<CoreOwner>,
) -> anyhow::Result<()> {
    match service_core_operation(
        endpoint,
        expected_owner.map_or(CoreCommand::Stop, CoreCommand::StopIfOwner),
        outcome_uncertain.clone(),
        "stop",
    )
    .await?
    {
        chimera_ipc::api::core::v2::OperationOutputInfo::Stopped => Ok(()),
        _ => {
            outcome_uncertain.store(true, Ordering::Release);
            anyhow::bail!("service core stop completed with an unexpected result")
        }
    }
}

pub async fn recover_service_core(
    endpoint: impl ControlEndpoint,
    outcome_uncertain: Arc<AtomicBool>,
) -> anyhow::Result<()> {
    match service_core_operation(
        endpoint,
        CoreCommand::Recover,
        outcome_uncertain.clone(),
        "quarantine recovery",
    )
    .await?
    {
        chimera_ipc::api::core::v2::OperationOutputInfo::Recovered => Ok(()),
        _ => {
            outcome_uncertain.store(true, Ordering::Release);
            anyhow::bail!("service core quarantine recovery completed with an unexpected result")
        }
    }
}

fn mark_service_operation_uncertain(kind: Option<CoreErrorKind>, outcome_uncertain: &AtomicBool) {
    if kind.is_none()
        || matches!(
            kind,
            Some(
                CoreErrorKind::StopUnconfirmed
                    | CoreErrorKind::Quarantined
                    | CoreErrorKind::Internal
            )
        )
    {
        outcome_uncertain.store(true, Ordering::Release);
    }
}

fn service_operation_error(
    operation_id: OperationId,
    failure: Option<chimera_ipc::api::core::v2::OperationErrorInfo>,
    outcome_uncertain: &AtomicBool,
    operation: &'static str,
) -> chimera_core_manager::CoreError {
    let Some(failure) = failure else {
        mark_service_operation_uncertain(None, outcome_uncertain);
        return chimera_core_manager::CoreError {
            kind: None,
            message: format!("service core {operation} failed without failure detail"),
            retryable: false,
            operation_id: Some(operation_id),
        };
    };
    let kind = failure.kind.as_deref().and_then(CoreErrorKind::from_wire);
    mark_service_operation_uncertain(kind, outcome_uncertain);
    chimera_core_manager::CoreError {
        kind,
        message: format!("service core {operation} failed: {}", failure.message),
        retryable: failure.retryable,
        operation_id: Some(operation_id),
    }
}

/// Common transition boundary for all prepared apply, restore and startup
/// host handoffs. The router remains the authority for retiring the old host.
pub async fn select_routed_host(
    runtime: &super::local_runtime::LocalRuntimeHost,
    router: &super::router::CoreClient,
    target: Arc<dyn ControlEndpoint>,
    source_released: bool,
) -> anyhow::Result<()> {
    let host = target.host();
    runtime.begin_execution_transition(host);
    router.change_host_from(target, source_released).await?;
    runtime.select_execution_host(host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_core_manager::CoreError;
    struct FailedServiceStopEndpoint {
        kind: Option<&'static str>,
        retryable: bool,
    }

    struct SuccessfulServiceRecoveryEndpoint;

    #[async_trait::async_trait]
    impl ControlEndpoint for SuccessfulServiceRecoveryEndpoint {
        fn host(&self) -> crate::actor_v2::endpoint::ExecutionHost {
            crate::actor_v2::endpoint::ExecutionHost::Service
        }

        async fn submit(
            &self,
            submission: crate::actor_v2::endpoint::CoreSubmission,
        ) -> Result<chimera_ipc::api::core::v2::OperationInfo, CoreError> {
            assert!(matches!(&submission.envelope.command, CoreCommand::Recover));
            Ok(chimera_ipc::api::core::v2::OperationInfo {
                id: submission.envelope.operation_id.to_string(),
                phase: chimera_ipc::api::core::v2::OperationPhase::Succeeded,
                output: Some(chimera_ipc::api::core::v2::OperationOutputInfo::Recovered),
                error: None,
            })
        }

        async fn wait_operation(
            &self,
            _id: OperationId,
            _timeout: Duration,
        ) -> Option<chimera_ipc::api::core::v2::OperationInfo> {
            None
        }

        async fn status(&self) -> Result<HostStatusSnapshot, CoreError> {
            Err(CoreError::new(
                CoreErrorKind::BackendUnavailable,
                "status is not used by this operation fixture",
                true,
            ))
        }
    }

    #[async_trait::async_trait]
    impl ControlEndpoint for FailedServiceStopEndpoint {
        fn host(&self) -> crate::actor_v2::endpoint::ExecutionHost {
            crate::actor_v2::endpoint::ExecutionHost::Service
        }

        async fn submit(
            &self,
            submission: crate::actor_v2::endpoint::CoreSubmission,
        ) -> Result<chimera_ipc::api::core::v2::OperationInfo, CoreError> {
            Ok(chimera_ipc::api::core::v2::OperationInfo {
                id: submission.envelope.operation_id.to_string(),
                phase: chimera_ipc::api::core::v2::OperationPhase::Failed,
                output: None,
                error: Some(chimera_ipc::api::core::v2::OperationErrorInfo {
                    kind: self.kind.map(std::borrow::Cow::Borrowed),
                    message: "injected Service stop failure".into(),
                    retryable: self.retryable,
                }),
            })
        }

        async fn wait_operation(
            &self,
            _id: OperationId,
            _timeout: Duration,
        ) -> Option<chimera_ipc::api::core::v2::OperationInfo> {
            None
        }

        async fn status(&self) -> Result<HostStatusSnapshot, CoreError> {
            Err(CoreError::new(
                CoreErrorKind::BackendUnavailable,
                "status is not used by this operation fixture",
                true,
            ))
        }
    }

    #[tokio::test]
    async fn service_stop_unconfirmed_operation_latches_uncertain_and_keeps_error_kind() {
        for kind in ["stop_unconfirmed", "quarantined"] {
            let outcome_uncertain = Arc::new(AtomicBool::new(false));
            let error = stop_service_core(
                FailedServiceStopEndpoint {
                    kind: Some(kind),
                    retryable: false,
                },
                outcome_uncertain.clone(),
                None,
            )
            .await
            .expect_err("an unconfirmed Service stop must remain an error");

            let core_error = error
                .downcast_ref::<CoreError>()
                .expect("the wire classification must remain typed");
            assert_eq!(core_error.kind, CoreErrorKind::from_wire(kind));
            assert!(!core_error.retryable);
            assert!(outcome_uncertain.load(Ordering::Acquire));
        }
    }

    #[tokio::test]
    async fn service_quarantine_recovery_requires_a_recovered_terminal_output() {
        let outcome_uncertain = Arc::new(AtomicBool::new(false));
        recover_service_core(SuccessfulServiceRecoveryEndpoint, outcome_uncertain.clone())
            .await
            .unwrap();

        assert!(!outcome_uncertain.load(Ordering::Acquire));
    }

    #[tokio::test]
    async fn retryable_service_stop_errors_keep_their_retry_classification() {
        for kind in ["queue_full", "backend_unavailable"] {
            let outcome_uncertain = Arc::new(AtomicBool::new(false));
            let error = stop_service_core(
                FailedServiceStopEndpoint {
                    kind: Some(kind),
                    retryable: true,
                },
                outcome_uncertain.clone(),
                None,
            )
            .await
            .expect_err("the failed Service operation must be returned");

            let core_error = error
                .downcast_ref::<CoreError>()
                .expect("the wire classification must remain typed");
            assert_eq!(
                core_error.kind,
                CoreErrorKind::from_wire(kind),
                "kind: {kind}"
            );
            assert!(core_error.retryable, "kind: {kind}");
            assert!(!outcome_uncertain.load(Ordering::Acquire), "kind: {kind}");
        }
    }
}
