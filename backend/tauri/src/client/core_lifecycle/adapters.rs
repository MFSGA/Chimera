//! Desktop implementations of the client core-lifecycle ports.

use async_trait::async_trait;

use serde_yaml::Mapping;
use std::sync::Arc;

use super::ports::{RunningConfigPort, ServiceLifecyclePort, ServiceTransitionLease};

/// Only manager fixtures can omit the actor. Desktop builds have one source.
#[derive(Clone)]
pub(crate) enum ServiceSource {
    Actor(chimera_core::actor_v2::service_actor::ServiceClient),
    #[cfg(test)]
    ManagerFixture,
}

struct LegacyServiceTransition {
    inner: crate::core::actor_v2::facade::ServiceTransition,
    /// Compatibility fallback for lifecycle fixtures without the shared Core
    /// recovery facade. Production re-adopts the returned endpoint in
    /// `CoreLifecyclePort::recover_service_endpoint` instead.
    source: ServiceSource,
}

#[async_trait]
impl ServiceLifecyclePort for CoreFacade {
    fn runtime_owned(&self, info: &chimera_ipc::types::StatusInfo<'_>) -> bool {
        crate::core::service::is_service_runtime_owned(info)
    }

    fn actor_status(&self) -> Option<chimera_core::actor_v2::service_status::ServiceHostStatus> {
        match &self.source {
            ServiceSource::Actor(actor) => Some(
                crate::client::service_status::project_actor_service_status(&actor.status()),
            ),
            #[cfg(test)]
            ServiceSource::ManagerFixture => None,
        }
    }

    fn set_service_health_check(&self, enabled: bool) {
        match &self.source {
            ServiceSource::Actor(actor) => actor.set_health_check(enabled),
            #[cfg(test)]
            ServiceSource::ManagerFixture => {}
        }
    }

    fn actor_status_updates(
        &self,
    ) -> Option<
        tokio::sync::watch::Receiver<chimera_core::actor_v2::service_router::ServiceHostStatus>,
    > {
        match &self.source {
            ServiceSource::Actor(actor) => Some(actor.subscribe()),
            #[cfg(test)]
            ServiceSource::ManagerFixture => None,
        }
    }

    async fn probe(&self) -> anyhow::Result<chimera_ipc::types::StatusInfo<'static>> {
        match &self.source {
            ServiceSource::Actor(service) => {
                let status = service.probe().await?;
                Ok(chimera_ipc::types::StatusInfo {
                    name: status.name,
                    version: status.version,
                    status: status.status,
                    server: status.server,
                })
            }
            #[cfg(test)]
            ServiceSource::ManagerFixture => self.probe_service().await,
        }
    }

    async fn command_settled(&self) -> bool {
        match &self.source {
            ServiceSource::Actor(service) => {
                // A failed Actor query cannot prove the last OS helper settled.
                service.command_settled().await.unwrap_or(false)
            }
            #[cfg(test)]
            ServiceSource::ManagerFixture => self.service_command_settled().await,
        }
    }

    fn restart_policy(
        &self,
    ) -> chimera_core::actor_v2::service_policy::ServiceRestartPolicySnapshot {
        match &self.source {
            ServiceSource::Actor(service) => {
                let status = service.status();
                chimera_core::actor_v2::service_policy::ServiceRestartPolicySnapshot {
                    attempts: status.restart_attempts,
                    exhausted: status.phase
                        == chimera_core::actor_v2::service_router::ServicePhase::Exhausted,
                }
            }
            #[cfg(test)]
            ServiceSource::ManagerFixture => self.service_restart_policy(),
        }
    }

    async fn begin_transition(&self) -> anyhow::Result<Box<dyn ServiceTransitionLease>> {
        Ok(Box::new(LegacyServiceTransition {
            inner: self.begin_service_transition().await?,
            source: self.source.clone(),
        }))
    }

    async fn try_begin_transition(&self) -> anyhow::Result<Box<dyn ServiceTransitionLease>> {
        Ok(Box::new(LegacyServiceTransition {
            inner: self.try_begin_service_transition().await?,
            source: self.source.clone(),
        }))
    }
}

#[async_trait]
impl ServiceTransitionLease for LegacyServiceTransition {
    async fn report_endpoint_down(&mut self) -> anyhow::Result<()> {
        match &self.source {
            ServiceSource::Actor(service) => {
                // Test-only compatibility path. Production uses the lifecycle
                // Core facade so the returned endpoint is re-adopted by its router.
                if let Err(error) = service.recover_endpoint().await {
                    tracing::warn!(%error, "ref ServiceActor could not recover the down endpoint");
                }
                Ok(())
            }
            #[cfg(test)]
            ServiceSource::ManagerFixture => self.inner.report_endpoint_down().await,
        }
    }

    async fn install_daemon(&mut self) -> anyhow::Result<()> {
        self.inner.install_daemon().await
    }

    async fn uninstall_daemon(&mut self) -> anyhow::Result<()> {
        self.inner.uninstall_daemon().await
    }

    async fn update_daemon(&mut self) -> anyhow::Result<()> {
        self.inner.update_daemon().await
    }

    async fn start_daemon(&mut self) -> anyhow::Result<()> {
        self.inner.start_daemon().await
    }

    async fn restart_daemon(&mut self) -> anyhow::Result<()> {
        self.inner.restart_daemon().await
    }

    async fn stop_daemon(&mut self) -> anyhow::Result<()> {
        self.inner.stop_daemon().await
    }

    async fn confirm_ready(&mut self, timeout: std::time::Duration) -> anyhow::Result<()> {
        self.inner.confirm_ready(timeout).await
    }

    async fn confirm_stopped(&mut self) -> anyhow::Result<()> {
        self.inner.confirm_stopped().await
    }
}
use crate::core::{actor_v2::CoreFacade, clash::api::ClashRuntimeConfig};

/// Production running Clash API config follows the ref CoreActor's
/// instance-bound capability, not the desktop facade's host cache.
pub(crate) struct ActorRunningConfigBridge {
    core: chimera_core::actor_v2::CoreClient,
}

impl ActorRunningConfigBridge {
    pub(crate) fn new(core: chimera_core::actor_v2::CoreClient) -> Self {
        Self { core }
    }

    async fn api_client(&self) -> anyhow::Result<crate::core::actor_v2::api::ApiClient> {
        Ok(self.core.api_client().await?)
    }
}

#[async_trait]
impl RunningConfigPort for ActorRunningConfigBridge {
    async fn read(&self) -> anyhow::Result<ClashRuntimeConfig> {
        self.api_client().await?.get_configs().await
    }

    async fn patch(&self, patch: &Mapping) -> anyhow::Result<()> {
        self.api_client().await?.patch_configs(patch).await
    }
}
