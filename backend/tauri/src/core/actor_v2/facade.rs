//! Control helpers owned by the lower core-host boundary.
//!
//! This is the Chimera adapter for ref `core/actor_v2/facade.rs`.
//! Production runtime operations use the shared endpoint submit/wait
//! protocol. The legacy manager remains only as a compatibility path for
//! facades constructed without the production `LocalRuntimeHost`.

use chimera_core::actor_v2::endpoint::ControlEndpoint;
use chimera_core::actor_v2::host_operations::{
    project_service_status, recover_service_core, select_routed_host, service_clash_info,
    stop_service_core,
};
use chimera_core::actor_v2::local_operations::LocalOperationRegistry;
#[cfg(test)]
use chimera_core::actor_v2::local_operations::{
    MutationResult, mutation_failure_error, run_in_place_mutation,
};
use chimera_core::actor_v2::{routed_endpoint::RoutedEndpoint, router::CoreClient};
#[cfg(test)]
use chimera_core::actor_v2::{
    service_command_actor::ServiceCommandActor, service_command_port::ServiceCommandPort,
    service_process::ServiceCommand,
};

use std::{
    future::Future,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::Context;
use chimera_config::clash::config::ClashConfig;
use chimera_core_manager::{CoreOwner, OperationId};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use super::{api::ApiClient, endpoint::CoreStatusSnapshot};
use crate::{
    client::{
        application_workflow::mutation::KnownRuntimeState,
        runtime::{RuntimeApplyReceipt, RuntimeSnapshot, RuntimeTransformFailure},
    },
    config::{chimera::ClashCore, clash::ClashInfo, core::Config},
    core::{
        clash::core::{CoreManager, RunType},
        connection_interruption::ConnectionInterruptionService,
    },
    enhance::PostProcessingOutput,
    log_err,
};

fn unsupported_transparent_proxy_status()
-> chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus {
    chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus {
        supported: false,
        active: false,
        mode: None,
        revision: None,
        error: None,
    }
}

// Production retry budgets belong exclusively to the ref ServiceActor.
// Legacy Facade restart behavior is compiled only for injected test clients.
#[cfg(test)]
use chimera_core::actor_v2::service_policy::{
    ServiceRestartDecision, ServiceRestartPolicySnapshot, service_restart_decision,
};
#[cfg(test)]
use std::sync::atomic::AtomicU8;

pub(crate) struct CoreFacade {
    service_recovery: Option<Arc<tokio::sync::Mutex<chimera_core::actor_v2::facade::CoreFacade>>>,

    manager: Arc<CoreManager>,
    local_runtime: Option<Arc<super::local_runtime::LocalRuntimeHost>>,
    core_router: Option<CoreClient>,
    service_endpoint: chimera_core::actor_v2::endpoint::ServiceEndpoint,
    pub(crate) source: crate::client::core_lifecycle::ServiceSource,
    outcome_uncertain: Arc<AtomicBool>,
    local_operations: Arc<LocalOperationRegistry>,
    #[cfg(test)]
    service_restart_attempts: Arc<AtomicU8>,
    #[cfg(test)]
    service_restart_exhausted: Arc<AtomicBool>,
    #[cfg(test)]
    service_commands: Arc<dyn ServiceCommandPort>,
}

impl std::fmt::Debug for CoreFacade {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CoreFacade")
            .field("service_unsettled", &self.service_unsettled())
            .field("outcome_uncertain", &self.outcome_uncertain())
            .finish_non_exhaustive()
    }
}

pub use chimera_core::actor_v2::service_transition::ServiceTransition;
use chimera_core::actor_v2::service_transition::ServiceTransitionHooks;

fn service_transition_hooks() -> ServiceTransitionHooks {
    ServiceTransitionHooks {
        wait_until_ready: |timeout| {
            Box::pin(async move {
                crate::core::service::ipc::wait_until_ready(timeout)
                    .await
                    .map(|_| ())
            })
        },
        mark_disconnected: crate::core::service::ipc::mark_disconnected_now,
    }
}

use crate::client::core_lifecycle::ports::{
    CoreLifecyclePort, RuntimeTransformDiagnostics, RuntimeTransformFailureDiagnostics,
};

#[async_trait::async_trait]
impl CoreLifecyclePort for CoreFacade {
    fn outcome_uncertain(&self) -> bool {
        self.outcome_uncertain.load(Ordering::Acquire)
            || self.service_unsettled()
            || self
                .local_runtime
                .as_ref()
                .is_some_and(|runtime| runtime.outcome_uncertain())
    }
    /// Ref-style submit: the existing CoreFacade owns this operation; no
    /// second Core controller or new configuration generation is created.
    /// Startup S2 must have selected the owner host before admission.
    async fn reconcile_prepared(
        &self,
        prepared: crate::client::core_lifecycle::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<()> {
        self.reconcile_prepared_outcome(prepared, core_spec)
            .await
            .map(|_| ())
    }
    /// The serialized lower-host registry returns exactly one confirmed Core
    /// result. The publication verdict is data, not an operation failure:
    /// losing a post-apply filesystem write must never trigger a new submit.
    async fn reconcile_prepared_settlement(
        &self,
        prepared: crate::client::core_lifecycle::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<crate::client::core_lifecycle::ports::PreparedCoreSettlement> {
        self.reconcile_prepared_submission(prepared, core_spec)
            .await?
            .into_applied()
    }
    async fn reconcile_prepared_submission(
        &self,
        prepared: crate::client::core_lifecycle::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<crate::client::core_lifecycle::ports::RuntimeSubmission> {
        let local_runtime = self
            .local_runtime
            .as_ref()
            .cloned()
            .context("prepared runtime requires the shared CoreControl host")?;
        let router = self
            .core_router
            .as_ref()
            .context("prepared runtime requires the authoritative Core router")?;
        use crate::client::core_lifecycle::ports::RuntimeSubmission;
        let observed = match router.refresh_status().await {
            Ok(observed) => observed,
            Err(error) => return Ok(RuntimeSubmission::NotSubmitted(error)),
        };
        let selected = local_runtime.run_type();
        let endpoint = self.endpoint_for_run_type(selected)?;
        anyhow::ensure!(
            observed.host == endpoint.host()
                && matches!(
                    observed.connectivity,
                    chimera_core::actor_v2::EndpointConnectivity::Connected
                ),
            "prepared runtime host is not the proven selected Core owner"
        );
        // The lower-host operation registry owns admission, timeouts and
        // uncertain outcomes, and intentionally has a Result<()> contract.
        // Deliver the confirmed replacement kind through that same operation
        // rather than invoking Core outside the serialized registry.
        let (outcome_tx, outcome_rx) = tokio::sync::oneshot::channel();

        let runtime = local_runtime.preparation_session().snapshot_store();
        let owner = (observed.host, observed.generation);
        let Some(expected) = observed.snapshot else {
            return Ok(RuntimeSubmission::NotSubmitted(
                chimera_core_manager::CoreError::new(
                    chimera_core_manager::CoreErrorKind::BackendUnavailable,
                    "prepared runtime requires an authoritative Core status snapshot",
                    false,
                ),
            ));
        };
        self.run_local_mutation("checked runtime reconcile", async move {
            let verdict = local_runtime
                .reconcile_prepared_submission(
                    &prepared,
                    core_spec,
                    endpoint.as_ref(),
                    owner,
                    &expected,
                )
                .await?;
            let _ = outcome_tx.send(verdict);
            Ok(())
        })
        .await?;
        match outcome_rx.await {
            Ok(verdict) => {
                // The registry times only the mutation. A slow diagnostic read must
                // not mark a replacement instance uncertain on registry timeout.
                let mut verdict = verdict.observe_applied(router, owner, &runtime).await;
                if let RuntimeSubmission::Applied(settlement) = &verdict
                    && settlement.report.is_none()
                {
                    if let Some(receipt) = &settlement.confirmed
                        && runtime.invalidate_if_current(receipt)
                    {
                        self.outcome_uncertain.store(true, Ordering::Release);
                    }
                    verdict = RuntimeSubmission::Unknown(chimera_core_manager::CoreError::new(
                        chimera_core_manager::CoreErrorKind::RevisionConflict,
                        "prepared Core ownership changed before observation",
                        false,
                    ));
                }
                Ok(verdict)
            }
            Err(_) => {
                // The registry reported success but lost the only real
                // AppliedCandidate evidence. Isolate until a live receipt
                // can be recovered; never turn this into a safe retry.
                self.invalidate_local_ports();
                self.outcome_uncertain.store(true, Ordering::Release);
                anyhow::bail!("prepared Core applied, but its settlement receipt was lost")
            }
        }
    }
    async fn reconcile(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
        run_type: RunType,
    ) -> anyhow::Result<()> {
        self.reconcile_with_profile_source(clash, target_core, run_type, None, None, false)
            .await
    }
    async fn reconcile_after_service_release(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
    ) -> anyhow::Result<()> {
        self.reconcile_with_profile_source(clash, target_core, RunType::Normal, None, None, true)
            .await
    }
    /// Core-owned Profile Try using the canonical PreparedRuntime product.
    /// Unlike a committed-source Apply, this must preserve a held candidate
    /// across the source TCC decision, so Confirm/Cancel remain the only
    /// owners of its promotion or baseline restoration.
    async fn prepare_profile_runtime_prepared(
        &self,
        prepared: crate::client::core_lifecycle::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
        run_type: RunType,
        operation_id: OperationId,
    ) -> anyhow::Result<(
        crate::client::application_workflow::mutation::AppliedCandidate,
        crate::client::application_workflow::mutation::CheckRecord,
    )> {
        let local_runtime = self
            .local_runtime
            .as_ref()
            .cloned()
            .context("prepared Profile Try requires the shared Core-owned runtime session")?;
        let previous_run_type = local_runtime.run_type();
        let endpoint = self.endpoint_for_run_type(run_type)?;
        let router = self.core_router.clone();
        let service_endpoint = self.service_endpoint.clone();
        let stop_uncertain = self.outcome_uncertain.clone();
        let candidate_slot = Arc::new(tokio::sync::Mutex::new(None));
        let future_slot = candidate_slot.clone();
        self.run_local_mutation("prepared Profile TCC Try", async move {
            let expected_owner = if let Some(router) = router {
                let target: Arc<dyn ControlEndpoint> = match run_type {
                    RunType::Normal => Arc::new(local_runtime.local_endpoint()),
                    RunType::Service => Arc::new(service_endpoint.clone()),
                    RunType::Elevated => {
                        anyhow::bail!("elevated core execution is not implemented")
                    }
                };
                select_routed_host(&local_runtime, &router, target, false).await?;
                let observed = router.refresh_status().await?;
                anyhow::ensure!(
                    observed.host == endpoint.host()
                        && matches!(
                            observed.connectivity,
                            chimera_core::actor_v2::EndpointConnectivity::Connected
                        ),
                    "prepared Profile Try selected a different or disconnected Core host"
                );
                Some((observed.host, observed.generation))
            } else {
                match (previous_run_type, run_type) {
                    (RunType::Service, RunType::Normal) => {
                        stop_service_core(service_endpoint, stop_uncertain, None).await?;
                    }
                    (RunType::Normal, RunType::Service) => local_runtime.stop_core().await?,
                    _ => {}
                }
                None
            };
            let candidate = local_runtime
                .prepare_profile_runtime_prepared(
                    prepared,
                    core_spec,
                    endpoint.as_ref(),
                    operation_id,
                    expected_owner,
                )
                .await?;
            *future_slot.lock().await = Some(candidate);
            Ok(())
        })
        .await?;
        candidate_slot
            .lock()
            .await
            .take()
            .context("prepared Profile Try completed without a held candidate")
    }
    async fn confirm_profile_runtime(
        &self,
        operation_id: OperationId,
        candidate: crate::client::application_workflow::mutation::AppliedCandidate,
    ) -> anyhow::Result<()> {
        let local_runtime = self
            .local_runtime
            .as_ref()
            .context("the compatibility core manager cannot confirm a held Profile runtime")?;
        local_runtime
            .confirm_profile_runtime(&operation_id, candidate)
            .await?;
        Ok(())
    }
    async fn stop(&self) -> anyhow::Result<()> {
        if let (Some(router), Some(local_runtime)) = (
            self.core_router.clone(),
            self.local_runtime.as_ref().cloned(),
        ) {
            let uncertain = self.outcome_uncertain.clone();
            return self
                .run_local_mutation("routed core stop", async move {
                    let projection = router.refresh_status().await?;
                    if matches!(
                        projection
                            .snapshot
                            .as_ref()
                            .and_then(|snapshot| snapshot.state.as_ref()),
                        Some(chimera_ipc::api::status::CoreStateDetail::Stopped { .. })
                    ) {
                        local_runtime.invalidate_ports();
                        return Ok(());
                    }
                    let endpoint = RoutedEndpoint::new(router, projection.host);
                    stop_service_core(endpoint, uncertain, None).await?;
                    local_runtime.invalidate_ports();
                    Ok(())
                })
                .await;
        }
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            match local_runtime.run_type() {
                RunType::Normal => {
                    let local_runtime = local_runtime.clone();
                    return self
                        .run_local_mutation("local core shutdown", async move {
                            local_runtime.stop_core().await
                        })
                        .await;
                }
                RunType::Service => {
                    let endpoint = self.service_endpoint.clone();
                    let outcome_uncertain = self.outcome_uncertain.clone();
                    let result = self
                        .run_local_mutation("service core stop", async move {
                            stop_service_core(endpoint, outcome_uncertain, None).await
                        })
                        .await;
                    if result.is_ok() {
                        local_runtime.invalidate_ports();
                    }
                    return result;
                }
                RunType::Elevated => {
                    anyhow::bail!("elevated core execution is not implemented")
                }
            }
        }

        let (_, _, run_type) = self.manager.status().await;
        if run_type == RunType::Service {
            let endpoint = self.service_endpoint.clone();
            let outcome_uncertain = self.outcome_uncertain.clone();
            return self
                .run_local_mutation("service core stop", async move {
                    stop_service_core(endpoint, outcome_uncertain, None).await
                })
                .await;
        }

        let manager = self.manager.clone();
        self.run_local_mutation("core stop", async move {
            let lease = manager.begin_lifecycle().await;
            lease.stop_core().await
        })
        .await
    }
    async fn change_core(&self, clash_core: ClashCore) -> anyhow::Result<()> {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            let local_runtime = local_runtime.clone();
            let endpoint = self.endpoint_for_run_type(local_runtime.run_type())?;
            let router = self.core_router.clone();
            return self
                .run_local_mutation("local core selection", async move {
                    let expected_owner = if let Some(router) = router.as_ref() {
                        let observed = router.refresh_status().await?;
                        anyhow::ensure!(
                            observed.host == endpoint.host()
                                && matches!(
                                    observed.connectivity,
                                    chimera_core::actor_v2::EndpointConnectivity::Connected
                                ),
                            "the selected Core owner changed before core selection"
                        );
                        Some((observed.host, observed.generation))
                    } else {
                        None
                    };
                    Config::verge().draft().clash_core = Some(clash_core);
                    let clash = crate::bridge::clash::clash_config_from_legacy(
                        &Config::verge().latest(),
                        &Config::clash().latest().0,
                    )?;
                    match local_runtime
                        .reconcile(clash, clash_core, endpoint.as_ref(), expected_owner)
                        .await
                    {
                        Ok(()) => {
                            Config::verge().apply();
                            log_err!(Config::verge().latest().save_file());
                            Ok(())
                        }
                        Err(error) => {
                            Config::verge().discard();
                            Config::runtime().discard();
                            Err(error)
                        }
                    }
                })
                .await;
        }
        let manager = self.manager.clone();
        self.run_local_mutation("core selection", async move {
            let lease = manager.begin_lifecycle().await;
            lease.change_core(clash_core).await
        })
        .await
    }
    fn service_endpoint_degraded(&self) -> bool {
        self.core_router.as_ref().is_some_and(|router| {
            matches!(
                router.status().connectivity,
                chimera_core::actor_v2::router::EndpointConnectivity::Degraded {
                    desired: chimera_core::actor_v2::endpoint::ExecutionHost::Service,
                    ..
                }
            )
        })
    }
    /// Select a host after startup has completed its S2 handoff. This only
    /// changes which already-proven endpoint the shared Core lifecycle uses;
    /// the caller still owns S3 retirement/receipt verification and S4 apply.
    /// The caller has already proved via a fresh Service observation and
    /// transition lease that this instance no longer owns a Service Core.
    /// Preserve that proof for the router's degraded-source handback rather
    /// than doing a second unproven Service stop. This only selects Local;
    /// committed runtime bytes are applied by the *next* Core mutation.
    async fn select_local_after_confirmed_service_release(&self) -> anyhow::Result<()> {
        use chimera_core::actor_v2::endpoint::ExecutionHost;

        let local_runtime = self
            .local_runtime
            .as_ref()
            .cloned()
            .context("prepared fallback requires the shared CoreControl host")?;
        let router = self.core_router.clone();
        self.run_local_mutation("confirmed Service release to Local selection", async move {
            if let Some(router) = router {
                let target: Arc<dyn ControlEndpoint> = Arc::new(local_runtime.local_endpoint());
                return select_routed_host(&local_runtime, &router, target, true).await;
            } else {
                // Same compatibility behavior as reconcile_with_profile_source
                // when a released Service Core no longer owns these ports.
                local_runtime.invalidate_ports();
            }
            local_runtime.select_execution_host(ExecutionHost::Local)
        })
        .await?;
        Ok(())
    }
    async fn transparent_proxy_status(
        &self,
    ) -> anyhow::Result<chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus>
    {
        let Some(local_runtime) = self.local_runtime.as_ref() else {
            return Ok(unsupported_transparent_proxy_status());
        };
        if local_runtime.run_type() != RunType::Service {
            return Ok(unsupported_transparent_proxy_status());
        }
        self.service_endpoint
            .transparent_proxy_status()
            .await
            .map_err(|error| anyhow::anyhow!(error.message))
    }
    async fn observe_runtime_baseline(&self) -> anyhow::Result<KnownRuntimeState> {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            if let Some(router) = &self.core_router {
                let status = router.refresh_status().await?;
                anyhow::ensure!(
                    matches!(
                        status.connectivity,
                        chimera_core::actor_v2::EndpointConnectivity::Connected
                    ),
                    "core host is disconnected; Profile baseline is unconfirmed"
                );
                return match status
                    .snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.state.as_ref())
                {
                    Some(chimera_ipc::api::status::CoreStateDetail::Stopped { .. }) => {
                        Ok(KnownRuntimeState::Stopped)
                    }
                    Some(chimera_ipc::api::status::CoreStateDetail::Running { .. }) => {
                        Ok(local_runtime
                            .confirmed_runtime_receipt()
                            .filter(|receipt| receipt.confirms_projection(&status))
                            .map_or(KnownRuntimeState::NeverApplied, KnownRuntimeState::Applied))
                    }
                    _ => anyhow::bail!(
                        "core host has no stable runtime state; Profile baseline is unconfirmed"
                    ),
                };
            }
            let endpoint = self.endpoint_for_run_type(local_runtime.run_type())?;
            let status = endpoint.status().await?;
            return match status.state.as_ref() {
                Some(chimera_ipc::api::status::CoreStateDetail::Stopped { .. }) => {
                    Ok(KnownRuntimeState::Stopped)
                }
                Some(chimera_ipc::api::status::CoreStateDetail::Running { .. }) => {
                    Ok(local_runtime
                        .confirmed_runtime_receipt()
                        .filter(|receipt| receipt.confirms(endpoint.host(), &status))
                        .map_or(KnownRuntimeState::NeverApplied, KnownRuntimeState::Applied))
                }
                Some(
                    chimera_ipc::api::status::CoreStateDetail::Starting { .. }
                    | chimera_ipc::api::status::CoreStateDetail::Restarting { .. }
                    | chimera_ipc::api::status::CoreStateDetail::Switching { .. }
                    | chimera_ipc::api::status::CoreStateDetail::Stopping { .. },
                ) => anyhow::bail!("core host is transitioning; Profile baseline is unconfirmed"),
                None => anyhow::bail!("core host did not publish an authoritative runtime state"),
            };
        }

        anyhow::bail!(
            "the compatibility core manager does not expose detailed status needed to confirm a Profile baseline"
        )
    }
    async fn restore_runtime_receipt(
        &self,
        receipt: Arc<RuntimeApplyReceipt>,
    ) -> anyhow::Result<()> {
        let local_runtime =
            self.local_runtime.as_ref().cloned().context(
                "the compatibility core manager cannot restore a confirmed runtime receipt",
            )?;
        let destination = match receipt.host {
            chimera_core::actor_v2::endpoint::ExecutionHost::Local => RunType::Normal,
            chimera_core::actor_v2::endpoint::ExecutionHost::Service => RunType::Service,
        };
        let endpoint = self.endpoint_for_run_type(destination)?;
        let previous = local_runtime.run_type();
        let runtime_for_invalidation = local_runtime.clone();
        let router = self.core_router.clone();
        let service_endpoint = self.service_endpoint.clone();
        let stop_uncertain = self.outcome_uncertain.clone();
        let result = self
            .run_local_mutation("runtime receipt restore", async move {
                let (endpoint, expected_owner): (
                    Arc<dyn ControlEndpoint>,
                    Option<(chimera_core::actor_v2::endpoint::ExecutionHost, u64)>,
                ) = if let Some(router) = router {
                    let target: Arc<dyn ControlEndpoint> = match receipt.host {
                        chimera_core::actor_v2::endpoint::ExecutionHost::Local => {
                            Arc::new(local_runtime.local_endpoint())
                        }
                        chimera_core::actor_v2::endpoint::ExecutionHost::Service => {
                            Arc::new(service_endpoint)
                        }
                    };
                    select_routed_host(&local_runtime, &router, target, false).await?;
                    let observed = router.refresh_status().await?;
                    anyhow::ensure!(
                        observed.host == receipt.host
                            && matches!(
                                observed.connectivity,
                                chimera_core::actor_v2::EndpointConnectivity::Connected
                            ),
                        "runtime restore host is not connected"
                    );
                    (
                        Arc::new(RoutedEndpoint::new(router, observed.host)),
                        Some((observed.host, observed.generation)),
                    )
                } else {
                    match (previous, destination) {
                        (RunType::Service, RunType::Normal) => {
                            stop_service_core(service_endpoint, stop_uncertain, None).await?;
                        }
                        (RunType::Normal, RunType::Service) => local_runtime.stop_core().await?,
                        _ => {}
                    }
                    (endpoint, None)
                };
                local_runtime
                    .restore_runtime_receipt_with_owner(endpoint.as_ref(), receipt, expected_owner)
                    .await
            })
            .await;
        if result.is_err() {
            runtime_for_invalidation.invalidate_ports();
        }
        result
    }
    fn promoted_runtime_snapshot(&self) -> Option<Arc<RuntimeSnapshot>> {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            return local_runtime.promoted_runtime_snapshot();
        }
        self.manager.promoted_runtime_snapshot()
    }
    fn candidate_context(
        &self,
    ) -> Option<chimera_core::client::reconciler::apply::CandidateContext> {
        self.local_runtime
            .as_ref()
            .and_then(|runtime| runtime.candidate_context())
    }
    fn pending_runtime_product_target(&self) -> Option<String> {
        self.local_runtime
            .as_ref()
            .and_then(|runtime| runtime.pending_runtime_product_target())
    }
    /// Ref-style publication retry. Never replay a Core submission: validate
    /// the currently selected host's authoritative accepted receipt instead.
    async fn republish_pending_runtime_product(&self, target: &str) -> anyhow::Result<bool> {
        let Some(runtime) = self.local_runtime.as_ref() else {
            return Ok(false);
        };
        let Some(accepted) = self.active_runtime_receipt().await? else {
            return Ok(false);
        };
        if accepted.target.as_deref() != Some(target) {
            return Ok(false);
        }
        if !runtime.republish_pending_runtime_product(&accepted).await? {
            return Ok(false);
        }
        anyhow::ensure!(
            self.active_runtime_receipt()
                .await?
                .is_some_and(|current| Arc::ptr_eq(&current, &accepted)),
            "the active Core receipt changed while repairing runtime product publication"
        );
        Ok(true)
    }
    fn effective_clash_info(&self) -> ClashInfo {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            return local_runtime.effective_clash_info();
        }
        self.manager.effective_clash_info()
    }
    async fn active_clash_info(&self) -> anyhow::Result<ClashInfo> {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            match local_runtime.run_type() {
                RunType::Normal => return local_runtime.active_clash_info().await,
                RunType::Elevated => {
                    anyhow::bail!("elevated core execution is not implemented")
                }
                RunType::Service => {}
            }
            let connection = self
                .service_endpoint
                .api_connection()
                .await
                .map_err(|error| anyhow::anyhow!(error.message))?
                .context("the service core has no active API connection")?;
            return service_clash_info(local_runtime.effective_clash_info(), connection);
        }

        let (_, _, run_type) = self.manager.status().await;
        if run_type == RunType::Service {
            let connection = self
                .service_endpoint
                .api_connection()
                .await
                .map_err(|error| anyhow::anyhow!(error.message))?
                .context("the service core has no active API connection")?;
            return service_clash_info(self.manager.effective_clash_info(), connection);
        }

        self.manager.active_clash_info().await
    }
    async fn api_client_if_running(
        &self,
    ) -> Result<Option<chimera_core::actor_v2::api::ApiClient>, chimera_core::actor_v2::api::ApiError>
    {
        // The native router owns the instance-bound controller in production.
        // Retain the existing non-router fixture boundary until its migration.
        let Some(router) = &self.core_router else {
            use chimera_core::actor_v2::api::ApiError;
            if self
                .active_runtime_receipt()
                .await
                .map_err(|error| ApiError::Unavailable(error.to_string()))?
                .is_none()
            {
                return Ok(None);
            }
            return self
                .clash_api_client()
                .await
                .map(Some)
                .map_err(|error| ApiError::Unavailable(error.to_string()));
        };
        let status = router.refresh_status().await.map_err(|error| {
            chimera_core::actor_v2::api::ApiError::Unavailable(error.to_string())
        })?;
        // Only an authoritative Stopped state proves there were no source connections.
        // Unknown state must still try the binding instead of silently skipping policy.
        if matches!(
            status.snapshot.and_then(|s| s.state),
            Some(chimera_ipc::api::status::CoreStateDetail::Stopped { .. })
        ) {
            return Ok(None);
        }
        router.api_client().await.map(Some)
    }
    async fn clash_api_client(&self) -> anyhow::Result<ApiClient> {
        if self.local_runtime.is_none() {
            let info = self.active_clash_info().await?;
            return ApiClient::new_unbound(info.server, info.secret);
        }
        Ok(self
            .core_router
            .as_ref()
            .context("missing core router")?
            .api_client()
            .await?)
    }
    /// Returns only the runtime port receipt that still matches the selected
    /// host's live status. `ClashInfo::port` is the controller port and is not
    /// evidence for the mixed-proxy listener.
    async fn active_runtime_receipt(&self) -> anyhow::Result<Option<Arc<RuntimeApplyReceipt>>> {
        let Some(local_runtime) = self.local_runtime.as_ref() else {
            return Ok(None);
        };
        if let Some(router) = &self.core_router {
            // Capture the receipt before the asynchronous read; a newer
            // apply must never be rebound using an older observation.
            let expected = local_runtime.accepted_runtime_receipt();
            let status = router.refresh_status().await?;
            return Ok(expected
                .as_ref()
                .and_then(|receipt| local_runtime.reconfirm_observed_apply(receipt, &status)));
        }
        let endpoint = self.endpoint_for_run_type(local_runtime.run_type())?;
        let status = endpoint.status().await?;
        if !matches!(
            status.state.as_ref(),
            Some(chimera_ipc::api::status::CoreStateDetail::Running { .. })
        ) {
            return Ok(None);
        }
        Ok(local_runtime
            .accepted_runtime_receipt()
            .filter(|receipt| receipt.confirms(endpoint.host(), &status)))
    }
    /// On-demand effective configuration only when the same core instance and
    /// revision stay active throughout the read. This never changes core state.
    async fn active_effective_config(
        &self,
    ) -> anyhow::Result<Option<chimera_ipc::api::core::v2::CoreEffectiveConfig>> {
        let Some(local_runtime) = self.local_runtime.as_ref() else {
            return Ok(None);
        };
        let endpoint = match local_runtime.run_type() {
            RunType::Elevated => return Ok(None),
            run_type => self.endpoint_for_run_type(run_type)?,
        };
        let before = endpoint.status().await?;
        let Some(receipt) = local_runtime.accepted_runtime_receipt() else {
            return Ok(None);
        };
        if !receipt.confirms(endpoint.host(), &before) {
            return Ok(None);
        }
        let Some(effective) = endpoint.effective_config().await? else {
            return Ok(None);
        };
        let after = endpoint.status().await?;
        if before != after
            || !receipt.confirms(endpoint.host(), &after)
            || before.instance_id.as_deref() != Some(effective.instance_id.as_str())
            || effective.revision != receipt.applied_revision
        {
            return Ok(None);
        }
        Ok(Some(effective))
    }
    /// Last confirmed receipt for the currently selected host. It is useful
    /// after a clean stop when recovering a stale host proxy, but does not
    /// prove that the core is currently running.
    fn last_confirmed_runtime_receipt(&self) -> Option<Arc<RuntimeApplyReceipt>> {
        let local_runtime = self.local_runtime.as_ref()?;
        let expected_host = match local_runtime.run_type() {
            RunType::Normal => chimera_core::actor_v2::endpoint::ExecutionHost::Local,
            RunType::Service => chimera_core::actor_v2::endpoint::ExecutionHost::Service,
            RunType::Elevated => return None,
        };
        local_runtime
            .confirmed_runtime_receipt()
            .filter(|receipt| receipt.host == expected_host)
    }
    /// Shutdown boundary: stop the routed Core once, drain its mailbox and
    /// pump, then shut down the local manager executor. This is separate
    /// from the user's ordinary Stop Core command, which retains the actor.
    async fn finish_shutdown(&self) -> anyhow::Result<()> {
        let mut result = Ok(());
        if let Some(router) = &self.core_router {
            // Even when shutdown fails, the local executor must still get
            // its own close request. Preserve the first unconfirmed stop as
            // the error returned to the updater.
            match router.shutdown().await {
                Ok(report) => {
                    if let Err(error) = report.stop {
                        result = Err(anyhow::Error::new(error));
                    }
                }
                Err(error) => result = Err(anyhow::Error::new(error)),
            }
            router.finish_shutdown().await;
        }
        if let Some(local_runtime) = &self.local_runtime {
            let closed = local_runtime.shutdown().await;
            if result.is_ok() {
                result = closed;
            } else if let Err(error) = closed {
                tracing::warn!(%error, "local executor shutdown also failed");
            }
        }
        // The production facade delegates Service to the ref ServiceActor,
        // whose separate TaskTracker watcher already drains it. Only a
        // facade constructed without that router (legacy/test fallback)
        // must explicitly join its retained elevated helper here.
        #[cfg(test)]
        if self.core_router.is_none() {
            self.service_commands.drain_legacy_on_shutdown().await;
        }
        result
    }
    /// Stop a Service-owned Core while the caller holds the Service
    /// transition lease and has already proved that this instance owns it.
    async fn retire_service_core(&self, expected_owner: CoreOwner) -> anyhow::Result<()> {
        let endpoint = self.service_endpoint.clone();
        let core_router = self.core_router.clone();
        let outcome_uncertain = self.outcome_uncertain.clone();
        self.run_local_mutation("startup Service Core retirement", async move {
            if let Some(router) = core_router
                && router.status().host == chimera_core::actor_v2::endpoint::ExecutionHost::Service
            {
                // Already adopted Service: every Core stop is serialized by
                // the same actor that owns the host handoff generation.
                return stop_service_core(
                    RoutedEndpoint::new(
                        router,
                        chimera_core::actor_v2::endpoint::ExecutionHost::Service,
                    ),
                    outcome_uncertain,
                    Some(expected_owner),
                )
                .await;
            }
            // An old Service owner found while the current router still owns
            // Local is a separate, stale-installation cleanup operation.
            stop_service_core(endpoint, outcome_uncertain, Some(expected_owner)).await
        })
        .await?;
        Ok(())
    }
    /// Ref replace_binary runs a Recover command even when the status says
    /// Stopped. The selected router endpoint owns admission and the terminal
    /// ticket, so this never sends a second request to the other host.
    async fn install_endpoint(
        &self,
        service_requested: bool,
    ) -> anyhow::Result<chimera_core::actor_v2::endpoint::EndpointHandle> {
        let router = self
            .core_router
            .as_ref()
            .context("installation requires the selected Core router")?;
        if service_requested
            || router.refresh_status().await?.host
                == chimera_core::actor_v2::endpoint::ExecutionHost::Service
        {
            Ok(Arc::new(self.service_endpoint.clone()))
        } else {
            Ok(Arc::new(
                self.local_runtime
                    .as_ref()
                    .context("local runtime unavailable")?
                    .local_endpoint(),
            ))
        }
    }
    async fn recover_before_binary_install(&self) -> anyhow::Result<()> {
        let Some(router) = self.core_router.clone() else {
            #[cfg(test)]
            return Ok(());
            #[cfg(not(test))]
            anyhow::bail!("binary replacement requires the selected Core router");
        };
        let uncertain = self.outcome_uncertain.clone();
        self.run_local_mutation(
            "routed Core quarantine recovery before binary install",
            async move {
                let projection = router.refresh_status().await?;
                let host = projection.host;
                let endpoint = RoutedEndpoint::new(router.clone(), host);
                recover_service_core(endpoint, uncertain.clone()).await?;
                let after = router.refresh_status().await?;
                anyhow::ensure!(
                    after.host == host,
                    "the Core owner changed during binary replacement recovery"
                );
                anyhow::ensure!(
                    !uncertain.load(Ordering::Acquire),
                    "Core quarantine recovery remains uncertain"
                );
                Ok(())
            },
        )
        .await
    }
    async fn recover_service_quarantine(&self) -> anyhow::Result<()> {
        let endpoint = self.service_endpoint.clone();
        let outcome_uncertain = self.outcome_uncertain.clone();
        self.run_local_mutation("Service Core quarantine recovery", async move {
            recover_service_core(endpoint, outcome_uncertain).await
        })
        .await?;
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            local_runtime.invalidate_ports();
        }
        Ok(())
    }
    async fn on_profile_change(&self, break_when: bool) {
        let result = match self.clash_api_client().await {
            Ok(api) => ConnectionInterruptionService::on_profile_change(&api, break_when).await,
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            tracing::warn!(%error, "failed to interrupt connections after profile change");
        }
    }
    fn runtime_preparation_session(
        &self,
    ) -> Option<crate::client::ports::RuntimePreparationSession> {
        self.preparation_session()
    }

    async fn reconcile_transparent_proxy(
        &self,
        request: &chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyRequest,
    ) -> anyhow::Result<chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus>
    {
        self.reconcile_transparent_proxy(request.clone()).await
    }

    async fn reconcile_prepared_outcome(
        &self,
        prepared: crate::client::core_lifecycle::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<crate::client::core_lifecycle::ports::CheckedApplyOutcome> {
        let replaced = self.reconcile_prepared_outcome(prepared, core_spec).await?;
        Ok(crate::client::core_lifecycle::ports::CheckedApplyOutcome {
            replaced: Some(replaced),
        })
    }

    async fn reconcile_profiles(
        &self,
        clash: chimera_config::clash::config::ClashConfig,
        target_core: ClashCore,
        run_type: RunType,
        profiles: Arc<chimera_config::profile::Profiles>,
        app: chimera_config::application::ChimeraAppConfig,
        staged_content: std::collections::BTreeMap<String, String>,
        target: Option<String>,
    ) -> anyhow::Result<()> {
        self.reconcile_with_profiles(
            clash,
            target_core,
            run_type,
            profiles,
            app,
            staged_content,
            target,
        )
        .await
    }

    async fn reconcile_profiles_after_service_release(
        &self,
        clash: chimera_config::clash::config::ClashConfig,
        target_core: ClashCore,
        profiles: Arc<chimera_config::profile::Profiles>,
        app: chimera_config::application::ChimeraAppConfig,
        staged_content: std::collections::BTreeMap<String, String>,
        target: Option<String>,
    ) -> anyhow::Result<()> {
        self.reconcile_with_profiles_after_service_release(
            clash,
            target_core,
            profiles,
            app,
            staged_content,
            target,
        )
        .await
    }

    async fn discard_profile_runtime(&self, operation_id: chimera_core_manager::OperationId) {
        self.discard_profile_runtime(&operation_id).await;
    }

    async fn refresh_status(
        &self,
    ) -> Result<Option<chimera_core::actor_v2::CoreStatusProjection>, chimera_core_manager::CoreError>
    {
        self.refresh_runtime_status().await
    }

    async fn status(&self) -> anyhow::Result<CoreStatusSnapshot> {
        Ok(self.status().await)
    }

    fn service_endpoint_recovery_supported(&self) -> bool {
        self.service_recovery.is_some()
    }

    async fn settle_service_recovery_action(&self) -> Option<Result<(), String>> {
        let service_recovery = self.service_recovery.as_ref()?;
        Some(service_recovery.lock().await.consume_settled_action().await)
    }

    async fn recover_service_endpoint(
        &self,
        closing: &tokio_util::sync::CancellationToken,
    ) -> Option<Result<(), chimera_core_manager::CoreError>> {
        let service_recovery = self.service_recovery.as_ref()?;
        Some(
            service_recovery
                .lock()
                .await
                .recover_service_endpoint(closing)
                .await
                .map(|_| ()),
        )
    }

    async fn adopt_service_host(&self) -> anyhow::Result<()> {
        self.move_execution_host(
            chimera_core::actor_v2::endpoint::ExecutionHost::Service,
            false,
        )
        .await
    }

    async fn change_execution_host(
        &self,
        host: chimera_core::actor_v2::endpoint::ExecutionHost,
    ) -> anyhow::Result<()> {
        self.move_execution_host(host, true).await
    }

    async fn select_execution_host(
        &self,
        host: chimera_core::actor_v2::endpoint::ExecutionHost,
    ) -> anyhow::Result<()> {
        self.move_execution_host(host, false).await
    }

    fn recovery_notify(&self) -> Option<Arc<tokio::sync::Notify>> {
        Some(self.recovery_notify())
    }

    fn runtime_transform_diagnostics(&self) -> anyhow::Result<Option<RuntimeTransformDiagnostics>> {
        let core = self;
        let failure =
            core.runtime_transform_failure()
                .map(|failure| RuntimeTransformFailureDiagnostics {
                    attempt_revision: failure.attempt_revision.get(),
                    transform_uid: failure.transform_uid,
                    scope_uid: failure.scope_uid,
                    script_type: failure.script_type,
                    message: failure.message,
                });
        Ok(core
            .runtime_transform_output()
            .map(|(revision, output)| RuntimeTransformDiagnostics {
                revision,
                output,
                failure,
            }))
    }
}

impl CoreFacade {
    /// Read-only ref preparation session from the *same* LocalRuntimeHost
    /// used for the authoritative Core submission and runtime product.
    pub(crate) fn preparation_session(
        &self,
    ) -> Option<crate::client::ports::RuntimePreparationSession> {
        self.local_runtime
            .as_ref()
            .map(|host| host.preparation_session())
    }

    #[cfg(test)]
    pub(crate) fn new_local() -> Self {
        Self {
            manager: Arc::new(CoreManager::new()),
            local_runtime: None,
            core_router: None,
            service_recovery: None,
            service_endpoint: super::service_endpoint_factory::default_service_endpoint(),
            source: crate::client::core_lifecycle::ServiceSource::ManagerFixture,
            outcome_uncertain: Arc::new(AtomicBool::new(false)),
            local_operations: Arc::new(LocalOperationRegistry::new()),
            #[cfg(test)]
            service_restart_attempts: Arc::new(AtomicU8::new(0)),
            #[cfg(test)]
            service_restart_exhausted: Arc::new(AtomicBool::new(false)),
            service_commands: Arc::new(ServiceCommandActor::new(Arc::new(
                chimera_os::service::OsServiceProcessControl::new(
                    std::path::PathBuf::from("chimera-service-test-only"),
                    chimera_paths::PathResolver::with_base_dirs(
                        "/no-config".into(),
                        "/no-data".into(),
                    ),
                    Arc::new(chimera_os::elevation::RefuseElevation),
                ),
            ))),
        }
    }

    /// Build the production local facade over the shared CoreControl host.
    /// Tests that exercise the staged legacy boundary can continue to use
    /// [`Self::new_local`].
    pub(crate) fn new_local_with_control(
        control: chimera_core_manager::CoreControl,
        runtime_paths: crate::client::RuntimePaths,
        core_router: CoreClient,
        service: chimera_core::actor_v2::service_actor::ServiceClient,
        runtime_build: Arc<chimera_core::client::runtime_build::RuntimeBuildService>,
        shutdown: CancellationToken,
        tasks: &TaskTracker,
    ) -> Self {
        Self {
            manager: Arc::new(CoreManager::new()),
            local_runtime: Some(Arc::new(
                super::local_runtime::LocalRuntimeHost::new_with_shutdown(
                    control,
                    runtime_paths,
                    shutdown,
                    tasks,
                    tauri::async_runtime::handle().inner(),
                    super::local_runtime::host_inputs(runtime_build),
                ),
            )),
            service_recovery: Some(Arc::new(tokio::sync::Mutex::new(
                chimera_core::actor_v2::facade::CoreFacade::new(
                    core_router.clone(),
                    service.clone(),
                ),
            ))),
            core_router: Some(core_router),
            service_endpoint: super::service_endpoint_factory::default_service_endpoint(),
            source: crate::client::core_lifecycle::ServiceSource::Actor(service.clone()),
            outcome_uncertain: Arc::new(AtomicBool::new(false)),
            local_operations: Arc::new(LocalOperationRegistry::new()),
            #[cfg(test)]
            service_restart_attempts: Arc::new(AtomicU8::new(0)),
            #[cfg(test)]
            service_restart_exhausted: Arc::new(AtomicBool::new(false)),
            #[cfg(test)]
            service_commands: Arc::new(
                chimera_core::actor_v2::service_command_port::ServiceClientCommandPort::new(
                    service,
                ),
            ),
        }
    }

    /// Production operations go through the ref CoreClient mailbox. Tests
    /// that explicitly build the manager-only facade continue using their
    /// pre-migration endpoints. A routed operation is scoped to one host and
    /// retains its admission ticket only for its own wait.
    fn endpoint_for(
        &self,
        host: chimera_core::actor_v2::endpoint::ExecutionHost,
    ) -> Arc<dyn ControlEndpoint> {
        if let Some(router) = &self.core_router {
            return Arc::new(RoutedEndpoint::new(router.clone(), host));
        }
        match host {
            chimera_core::actor_v2::endpoint::ExecutionHost::Local => Arc::new(
                self.local_runtime
                    .as_ref()
                    .expect("local runtime exists when selecting a core endpoint")
                    .local_endpoint(),
            ),
            chimera_core::actor_v2::endpoint::ExecutionHost::Service => {
                Arc::new(self.service_endpoint.clone())
            }
        }
    }

    fn endpoint_for_run_type(&self, run_type: RunType) -> anyhow::Result<Arc<dyn ControlEndpoint>> {
        match run_type {
            RunType::Normal => {
                Ok(self.endpoint_for(chimera_core::actor_v2::endpoint::ExecutionHost::Local))
            }
            RunType::Service => {
                Ok(self.endpoint_for(chimera_core::actor_v2::endpoint::ExecutionHost::Service))
            }
            RunType::Elevated => anyhow::bail!("elevated core execution is not implemented"),
        }
    }

    fn invalidate_local_ports(&self) {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            local_runtime.invalidate_ports();
        }
    }

    async fn run_local_mutation<F>(&self, operation: &'static str, future: F) -> anyhow::Result<()>
    where
        F: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        self.local_operations
            .run(
                &self.outcome_uncertain,
                || self.outcome_uncertain(),
                || self.invalidate_local_ports(),
                operation,
                future,
            )
            .await
    }

    pub(crate) async fn reconcile_prepared_outcome(
        &self,
        prepared: crate::client::core_lifecycle::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<bool> {
        self.reconcile_prepared_settlement(prepared, core_spec)
            .await?
            .require_published()?
            .replaced
            .ok_or_else(|| anyhow::anyhow!("the Core did not provide a replacement verdict"))
    }

    pub(crate) async fn reconcile_with_profiles(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
        run_type: RunType,
        profiles: Arc<chimera_config::profile::Profiles>,
        app: chimera_config::application::ChimeraAppConfig,
        staged_content: std::collections::BTreeMap<String, String>,
        target: Option<String>,
    ) -> anyhow::Result<()> {
        self.reconcile_with_profile_source(
            clash,
            target_core,
            run_type,
            Some((profiles, app, staged_content)),
            target,
            false,
        )
        .await
    }

    pub(crate) async fn reconcile_with_profiles_after_service_release(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
        profiles: Arc<chimera_config::profile::Profiles>,
        app: chimera_config::application::ChimeraAppConfig,
        staged_content: std::collections::BTreeMap<String, String>,
        target: Option<String>,
    ) -> anyhow::Result<()> {
        self.reconcile_with_profile_source(
            clash,
            target_core,
            RunType::Normal,
            Some((profiles, app, staged_content)),
            target,
            true,
        )
        .await
    }

    pub(crate) async fn discard_profile_runtime(&self, operation_id: &OperationId) {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            local_runtime.discard_profile_runtime(operation_id).await;
        }
    }

    async fn reconcile_with_profile_source(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
        run_type: RunType,
        profile_source: Option<(
            Arc<chimera_config::profile::Profiles>,
            chimera_config::application::ChimeraAppConfig,
            std::collections::BTreeMap<String, String>,
        )>,
        target: Option<String>,
        service_owner_released: bool,
    ) -> anyhow::Result<()> {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            let local_runtime = local_runtime.clone();
            let previous_run_type = local_runtime.run_type();
            let core_router = self.core_router.clone();
            let service_endpoint = self.service_endpoint.clone();
            let stop_uncertain = self.outcome_uncertain.clone();
            let endpoint = self.endpoint_for_run_type(run_type)?;
            return self
                .run_local_mutation("core reconcile", async move {
                    let expected_owner = if let Some(router) = core_router {
                        let target: Arc<dyn ControlEndpoint> = match run_type {
                            RunType::Normal => Arc::new(local_runtime.local_endpoint()),
                            RunType::Service => Arc::new(service_endpoint.clone()),
                            RunType::Elevated => {
                                anyhow::bail!("elevated core execution is not implemented")
                            }
                        };
                        // Ordinary user changes and initial startup follow
                        // the same generation-fenced handoff. The workflow
                        // may have already proven Service released.
                        select_routed_host(&local_runtime, &router, target, service_owner_released)
                            .await?;
                        let observed = router.refresh_status().await?;
                        anyhow::ensure!(
                            observed.host == endpoint.host()
                                && matches!(
                                    observed.connectivity,
                                    chimera_core::actor_v2::EndpointConnectivity::Connected
                                ),
                            "the reconciled host is not the connected routing owner"
                        );
                        Some((observed.host, observed.generation))
                    } else {
                        match (previous_run_type, run_type) {
                            (RunType::Service, RunType::Normal) => {
                                if service_owner_released {
                                    local_runtime.invalidate_ports();
                                } else {
                                    stop_service_core(service_endpoint, stop_uncertain, None)
                                        .await?;
                                    local_runtime.invalidate_ports();
                                }
                            }
                            (RunType::Normal, RunType::Service) => {
                                local_runtime.stop_core().await?;
                            }
                            _ => {}
                        }
                        None
                    };
                    match profile_source {
                        Some((profiles, app, staged_content)) => {
                            local_runtime
                                .reconcile_with_profiles(
                                    clash,
                                    target_core,
                                    endpoint.as_ref(),
                                    profiles,
                                    app,
                                    staged_content,
                                    target,
                                    expected_owner,
                                )
                                .await
                        }
                        None => {
                            local_runtime
                                .reconcile(clash, target_core, endpoint.as_ref(), expected_owner)
                                .await
                        }
                    }
                })
                .await;
        }
        // The manager-only compatibility path predates typed Profiles and has
        // no candidate-input contract. Production uses LocalRuntimeHost, where
        // the ref-aligned Profiles snapshot reaches the shared RuntimeBuilder.
        let _ = (profile_source, target);
        let manager = self.manager.clone();
        self.run_local_mutation("core reconcile", async move {
            let lease = manager.begin_lifecycle().await;
            lease
                .rebuild_running_config_with(clash, target_core, run_type)
                .await
        })
        .await
    }

    pub(crate) async fn status(&self) -> CoreStatusSnapshot {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            match local_runtime.run_type() {
                RunType::Normal => return local_runtime.status().await,
                RunType::Elevated => {
                    return CoreStatusSnapshot {
                        instance_id: None,
                        state: chimera_ipc::api::status::CoreState::Stopped(None),
                        state_changed_at: 0,
                        run_type: RunType::Elevated,
                    };
                }
                RunType::Service => {}
            }
            return match self.service_endpoint.status().await {
                Ok(status) => project_service_status(status, RunType::Service),
                Err(error) => {
                    tracing::warn!(%error, "service core status is unavailable");
                    CoreStatusSnapshot {
                        instance_id: None,
                        // The app-facing legacy projection has no unknown
                        // state variant. Keep the service timestamp unset so
                        // consumers do not mistake this for a fresh status.
                        state: chimera_ipc::api::status::CoreState::Stopped(None),
                        state_changed_at: 0,
                        run_type: RunType::Service,
                    }
                }
            };
        }
        let (state, state_changed_at, run_type) = self.manager.status().await;
        CoreStatusSnapshot {
            instance_id: None,
            state: state.into_owned(),
            state_changed_at,
            run_type,
        }
    }

    pub(crate) async fn move_execution_host(
        &self,
        host: chimera_core::actor_v2::endpoint::ExecutionHost,
        converge: bool,
    ) -> anyhow::Result<()> {
        let Some(local_runtime) = self.local_runtime.as_ref().cloned() else {
            let (_, _, run_type) = self.manager.status().await;
            let selected = match run_type {
                RunType::Normal => chimera_core::actor_v2::endpoint::ExecutionHost::Local,
                RunType::Service => chimera_core::actor_v2::endpoint::ExecutionHost::Service,
                RunType::Elevated => {
                    anyhow::bail!("elevated core execution is not implemented")
                }
            };
            anyhow::ensure!(selected == host, "the Core manager cannot select {host:?}");
            return Ok(());
        };

        let core_router = self.core_router.clone();
        let service_endpoint = self.service_endpoint.clone();
        let shared = self.service_recovery.clone();
        self.run_local_mutation("startup execution host selection", async move {
            if let Some(shared) = shared {
                let mut core = shared.lock().await;
                core.consume_settled_action()
                    .await
                    .map_err(anyhow::Error::msg)?;
                let began = local_runtime.begin_execution_transition(host);
                let result = if host == chimera_core::actor_v2::endpoint::ExecutionHost::Service
                    && !converge
                {
                    core.adopt_service_host().await
                } else {
                    core.change_execution_host(host).await
                };
                if let Err(failure) = result {
                    if began && !failure.handoff_started {
                        local_runtime.cancel_execution_transition();
                    }
                    return Err(failure.error.into());
                }
                return local_runtime.select_execution_host(host);
            }
            if let Some(router) = core_router {
                let target: Arc<dyn ControlEndpoint> = match host {
                    chimera_core::actor_v2::endpoint::ExecutionHost::Local => {
                        Arc::new(local_runtime.local_endpoint())
                    }
                    chimera_core::actor_v2::endpoint::ExecutionHost::Service => {
                        Arc::new(service_endpoint)
                    }
                };
                // The ref router proves the old host stopped and fences its
                // generation before LocalRuntimeHost adopts the new host.
                // Never infer that a previous Service retirement succeeded;
                // let the router's stop proof handle an already-stopped host.
                return select_routed_host(&local_runtime, &router, target, false).await;
            }
            local_runtime.select_execution_host(host)
        })
        .await?;
        Ok(())
    }

    pub(crate) async fn reconcile_transparent_proxy(
        &self,
        mut request: chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyRequest,
    ) -> anyhow::Result<chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus>
    {
        use chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyMode::Disabled;

        let Some(local_runtime) = self.local_runtime.as_ref() else {
            anyhow::ensure!(
                request.mode == Disabled,
                "transparent capture requires Service mode"
            );
            return Ok(unsupported_transparent_proxy_status());
        };
        let endpoint: Arc<dyn ControlEndpoint> = match local_runtime.run_type() {
            RunType::Normal => Arc::new(local_runtime.local_endpoint()),
            RunType::Service => Arc::new(self.service_endpoint.clone()),
            RunType::Elevated => {
                anyhow::ensure!(
                    request.mode == Disabled,
                    "transparent capture requires Service mode"
                );
                return Ok(unsupported_transparent_proxy_status());
            }
        };
        if endpoint.host() != chimera_core::actor_v2::endpoint::ExecutionHost::Service {
            anyhow::ensure!(
                request.mode == Disabled,
                "transparent capture requires Service mode"
            );
            return Ok(unsupported_transparent_proxy_status());
        }
        let status = endpoint.status().await?;
        match status.revision {
            Some(revision) => request.expected_revision = revision,
            None if request.mode == Disabled => {}
            None => anyhow::bail!("core has no applied runtime revision"),
        }
        endpoint
            .reconcile_transparent_proxy(&request)
            .await
            .map_err(|error| anyhow::anyhow!(error.message))
    }

    pub(crate) fn recovery_notify(&self) -> Arc<tokio::sync::Notify> {
        if let Some(local_runtime) = self.local_runtime.as_ref()
            && local_runtime.is_local()
        {
            return local_runtime.recovery_notify();
        }
        self.manager.recovery_notify()
    }

    pub(crate) fn runtime_transform_output(&self) -> Option<(u64, PostProcessingOutput)> {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            return local_runtime.runtime_transform_output();
        }
        self.manager.runtime_transform_output()
    }

    pub(crate) fn runtime_transform_failure(&self) -> Option<RuntimeTransformFailure> {
        if let Some(local_runtime) = self.local_runtime.as_ref() {
            return local_runtime.runtime_transform_failure();
        }
        self.manager.runtime_transform_failure()
    }

    pub(crate) async fn refresh_runtime_status(
        &self,
    ) -> Result<Option<chimera_core::actor_v2::CoreStatusProjection>, chimera_core_manager::CoreError>
    {
        match &self.core_router {
            Some(router) => Ok(Some(router.refresh_status().await?)),
            None => Ok(None),
        }
    }

    #[cfg(test)]
    pub(crate) async fn probe_service(
        &self,
    ) -> anyhow::Result<chimera_ipc::types::StatusInfo<'static>> {
        self.service_commands
            .probe()
            .await
            .map_err(anyhow::Error::from)
    }

    #[cfg(test)]
    pub(crate) fn service_restart_policy(&self) -> ServiceRestartPolicySnapshot {
        ServiceRestartPolicySnapshot {
            attempts: self.service_restart_attempts.load(Ordering::Acquire),
            exhausted: self.service_restart_exhausted.load(Ordering::Acquire),
        }
    }

    fn service_unsettled(&self) -> bool {
        if let Some(core) = &self.service_recovery {
            return match core.try_lock() {
                Ok(core) => core.pending_action().is_some(),
                Err(_) => true,
            };
        }
        #[cfg(test)]
        return self.service_commands.has_unsettled_outcome();
        #[cfg(not(test))]
        true
    }

    pub(crate) async fn service_transition(
        &self,
        nonblocking: bool,
    ) -> anyhow::Result<Box<dyn crate::client::core_lifecycle::ServiceTransitionLease>> {
        let core = self
            .service_recovery
            .as_ref()
            .context("missing Service lifecycle owner")?;
        let lock = &crate::core::service::HOST_TRANSITION_LOCK;
        let guard = if nonblocking {
            lock.try_lock()
                .context("another Service host transition is in progress")?
        } else {
            let guard = lock.lock().await;
            anyhow::ensure!(
                crate::client::core_lifecycle::ServiceLifecyclePort::command_settled(self).await,
                "a previous elevated Service command is still running"
            );
            {
                let mut owner = core.lock().await;
                if owner.pending_action().is_some() {
                    owner
                        .consume_settled_action()
                        .await
                        .map_err(anyhow::Error::msg)?;
                }
            }
            guard
        };
        anyhow::ensure!(
            !self.outcome_uncertain(),
            "previous lower core-host mutation has an uncertain outcome"
        );
        Ok(Box::new(ServiceTransition::new(
            guard,
            core.clone(),
            service_transition_hooks(),
        )))
    }

    #[cfg(test)]
    async fn acquire_service_transition(
        &self,
        nonblocking: bool,
    ) -> anyhow::Result<chimera_core::actor_v2::service_transition::FixtureTransition> {
        let transition = chimera_core::actor_v2::service_transition::FixtureTransition::begin(
            &crate::core::service::HOST_TRANSITION_LOCK,
            self.service_commands.clone(),
            service_transition_hooks(),
            nonblocking,
            || self.outcome_uncertain(),
        )
        .await?;
        #[cfg(test)]
        let transition = transition.with_fixture_restart_policy(
            self.service_restart_attempts.clone(),
            self.service_restart_exhausted.clone(),
        );
        Ok(transition)
    }

    #[cfg(test)]
    pub(crate) async fn begin_service_transition(
        &self,
    ) -> anyhow::Result<chimera_core::actor_v2::service_transition::FixtureTransition> {
        self.acquire_service_transition(false).await
    }

    #[cfg(test)]
    pub(crate) async fn try_begin_service_transition(
        &self,
    ) -> anyhow::Result<chimera_core::actor_v2::service_transition::FixtureTransition> {
        self.acquire_service_transition(true).await
    }

    #[cfg(test)]
    pub(crate) async fn service_command_settled(&self) -> bool {
        self.service_commands.command_settled().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_core::actor_v2::service_process::{ServiceCommandError, ServiceProcessControl};
    use chimera_core_manager::{CoreError, CoreErrorKind};
    use std::sync::atomic::AtomicUsize;

    #[tokio::test]
    async fn local_operation_registry_preserves_core_stop_error_classification() {
        for (kind, retryable) in [
            (CoreErrorKind::NotStarted, false),
            (CoreErrorKind::QueueFull, true),
            (CoreErrorKind::BackendUnavailable, true),
        ] {
            let registry = LocalOperationRegistry::new();
            let operation = registry.submit("injected core stop", async move {
                Err(CoreError::new(kind, "injected typed stop failure", retryable).into())
            });
            let result = registry
                .wait(operation, Duration::from_secs(1))
                .await
                .expect("the local operation should reach a terminal result");
            let MutationResult::Completed(Err(failure)) = result else {
                panic!("the injected operation must fail");
            };
            let error = mutation_failure_error(failure);
            let core_error = error
                .downcast_ref::<CoreError>()
                .expect("the lower mutation registry must preserve the typed error");
            assert_eq!(core_error.kind, Some(kind));
            assert_eq!(core_error.retryable, retryable);
        }
    }

    struct HeldServiceProcess {
        started: tokio::sync::Notify,
        release: tokio::sync::Notify,
        starts: AtomicUsize,
        running_probe: bool,
    }

    #[async_trait::async_trait]
    impl ServiceProcessControl for HeldServiceProcess {
        async fn probe(&self) -> Result<String, ServiceCommandError> {
            let info = chimera_ipc::types::StatusInfo {
                name: std::borrow::Cow::Borrowed("chimera-service"),
                version: std::borrow::Cow::Borrowed(
                    chimera_core::service::compat::REQUIRED_SERVICE_MIN,
                ),
                status: if self.running_probe {
                    chimera_ipc::types::ServiceStatus::Running
                } else {
                    chimera_ipc::types::ServiceStatus::Stopped
                },
                server: None,
            };
            Ok(serde_json::to_string(&info).unwrap())
        }

        async fn install(&self) -> Result<(), ServiceCommandError> {
            Ok(())
        }

        async fn uninstall(&self) -> Result<(), ServiceCommandError> {
            Ok(())
        }

        async fn start_daemon(&self) -> Result<(), ServiceCommandError> {
            self.starts.fetch_add(1, Ordering::Release);
            self.started.notify_one();
            self.release.notified().await;
            Ok(())
        }

        async fn stop_daemon(&self) -> Result<(), ServiceCommandError> {
            Ok(())
        }

        async fn update(&self) -> Result<(), ServiceCommandError> {
            Ok(())
        }

        async fn restart_daemon(&self) -> Result<(), ServiceCommandError> {
            Ok(())
        }
    }

    /// Contract: a cancelled helper that later exits is reaped by the
    /// transition try-path itself, without an external command-settled poll.
    #[tokio::test]
    async fn facade_refuses_new_service_transition_until_cancelled_helper_settles() {
        // A caller can abandon an elevated OS command without cancelling it.
        // The facade must refuse another transition until the actor reaps it.
        let process = Arc::new(HeldServiceProcess {
            started: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
            starts: AtomicUsize::new(0),
            running_probe: false,
        });
        let mut facade = CoreFacade::new_local();
        facade.service_commands = Arc::new(ServiceCommandActor::with_timeout(
            process.clone(),
            Duration::from_secs(1),
        ));
        let facade = Arc::new(facade);

        let command = {
            let service_commands = facade.service_commands.clone();
            tokio::spawn(async move { service_commands.command(ServiceCommand::Start).await })
        };
        process.started.notified().await;
        command.abort();
        let _ = command.await;
        assert!(facade.outcome_uncertain());
        assert!(
            facade.begin_service_transition().await.is_err(),
            "the facade must not admit another elevated command while one remains running"
        );
        assert!(
            tokio::time::timeout(
                Duration::from_millis(20),
                facade.try_begin_service_transition(),
            )
            .await
            .expect("nonblocking admission must not wait for an outstanding helper")
            .is_err(),
            "the actor-owned recovery path must refuse an outstanding helper without reaping it"
        );
        assert_eq!(process.starts.load(Ordering::Acquire), 1);

        process.release.notify_one();
        let transition = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let Ok(transition) = facade.try_begin_service_transition().await {
                    break transition;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the try path did not reap the retained OS helper after it finished");
        drop(transition);
        assert!(!facade.outcome_uncertain());
        let _transition = facade.begin_service_transition().await.unwrap();
    }

    #[tokio::test]
    async fn facade_nonblocking_service_transition_refuses_a_busy_host_lease() {
        let facade = CoreFacade::new_local();
        let transition = facade.begin_service_transition().await.unwrap();

        let result = tokio::time::timeout(
            Duration::from_millis(20),
            facade.try_begin_service_transition(),
        )
        .await
        .expect("nonblocking lease admission must not wait behind an active transition");
        assert!(result.is_err());
        drop(transition);

        // HOST_TRANSITION_LOCK is process-global. Another test running on
        // the same test executor may acquire it immediately after our drop.
        // One unsuccessful try proves only contention, not that the release
        // failed. Retry with a bounded yield, preserving the nonblocking
        // contract of each individual attempt.
        let _transition = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Ok(transition) = facade.try_begin_service_transition().await {
                    break transition;
                }
                assert!(
                    !facade.outcome_uncertain(),
                    "an unrelated lease contender must not mark our facade uncertain"
                );
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("a released global Service lease should eventually be admitted");
    }

    #[tokio::test]
    async fn facade_does_not_confirm_stopped_from_a_running_os_probe() {
        // A running daemon with no reliable core detail is not proof of stop.
        let process = Arc::new(HeldServiceProcess {
            started: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
            starts: AtomicUsize::new(0),
            running_probe: true,
        });
        let mut facade = CoreFacade::new_local();
        facade.service_commands = Arc::new(ServiceCommandActor::with_timeout(
            process,
            Duration::from_secs(1),
        ));
        let mut transition = facade.begin_service_transition().await.unwrap();
        assert!(transition.confirm_stopped().await.is_err());
    }

    #[tokio::test]
    async fn local_operation_survives_waiter_cancellation_and_remains_queryable() {
        let facade = Arc::new(CoreFacade::new_local());
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let waiter = {
            let facade = facade.clone();
            let started = started.clone();
            let release = release.clone();
            tokio::spawn(async move {
                facade
                    .run_local_mutation("test mutation", async move {
                        started.notify_one();
                        release.notified().await;
                        Ok(())
                    })
                    .await
            })
        };

        started.notified().await;
        waiter.abort();
        let _ = waiter.await;
        assert!(!facade.outcome_uncertain());
        release.notify_one();

        let result = facade
            .local_operations
            .wait(1, Duration::from_secs(1))
            .await
            .expect("admitted operation should remain in the lower registry");
        assert!(matches!(result, MutationResult::Completed(Ok(()))));
        assert!(!facade.outcome_uncertain());
    }

    #[tokio::test]
    async fn local_operation_panic_latches_uncertain() {
        let facade = CoreFacade::new_local();
        let error = facade
            .run_local_mutation("test mutation", async {
                panic!("injected lower mutation panic");
                #[allow(unreachable_code)]
                Ok(())
            })
            .await
            .unwrap_err();

        assert!(error.to_string().contains("panicked after admission"));
        assert!(facade.outcome_uncertain());
    }

    #[tokio::test]
    async fn terminal_local_operation_error_does_not_latch_uncertain() {
        let facade = CoreFacade::new_local();
        let error = facade
            .run_local_mutation("test mutation", async {
                anyhow::bail!("expected terminal failure")
            })
            .await
            .unwrap_err();

        assert!(error.to_string().contains("expected terminal failure"));
        assert!(!facade.outcome_uncertain());
    }

    #[test]
    fn endpoint_down_restart_policy_only_restarts_explicitly_stopped_daemons() {
        use chimera_ipc::types::ServiceStatus;

        assert_eq!(
            service_restart_decision(ServiceStatus::Running, 0, false, 3),
            ServiceRestartDecision::Ignore
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::NotInstalled, 0, false, 3),
            ServiceRestartDecision::Ignore
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::Stopped, 0, false, 3),
            ServiceRestartDecision::Restart { next_attempt: 1 }
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::Stopped, 2, false, 3),
            ServiceRestartDecision::Restart { next_attempt: 3 }
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::Stopped, 3, false, 3),
            ServiceRestartDecision::Exhaust
        );
        assert_eq!(
            service_restart_decision(ServiceStatus::Stopped, 1, true, 3),
            ServiceRestartDecision::Ignore
        );
    }

    #[tokio::test]
    async fn in_place_mutation_cancellation_latches_uncertain() {
        let uncertain = Arc::new(AtomicBool::new(false));
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let waiter = {
            let uncertain = uncertain.clone();
            let started = started.clone();
            let release = release.clone();
            tokio::spawn(async move {
                run_in_place_mutation(uncertain, "test service mutation", async move {
                    started.notify_one();
                    release.notified().await;
                    Ok(())
                })
                .await
            })
        };

        started.notified().await;
        waiter.abort();
        let _ = waiter.await;
        assert!(uncertain.load(Ordering::Acquire));
    }
}
