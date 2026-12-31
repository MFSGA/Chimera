//! Native builds retain the concrete mailbox handle. Only desktop fixtures
//! inject a direct implementation without a running actor.
#[cfg(not(feature = "test-support"))]
pub type Handle = super::composition::NativeReconcilerClient;
#[cfg(feature = "test-support")]
pub type Handle = dyn RuntimeReconciler;
use super::client::ActorClient;
#[cfg(feature = "test-support")]
use super::{committed::SourceDomain, mailbox::CoreLifecycleStatus, status::ReconcilerStatus};
use crate::client::core_lifecycle::command::Command;
#[cfg(feature = "test-support")]
use crate::{
    actor_v2::service_status::ServiceHostStatus,
    client::core_lifecycle::command::ApplicationPatchResult,
};
use std::sync::Arc;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
type ProxyHandle = crate::client::system_proxy::SystemProxyClient;
#[cfg(any(target_os = "android", target_os = "ios"))]
type ProxyHandle = ();

#[cfg(feature = "test-support")]
#[async_trait::async_trait]
pub trait RuntimeReconciler: Send + Sync {
    fn handoff(&self) -> Arc<tokio::sync::RwLock<()>>;
    async fn call_as(
        &self,
        id: chimera_core_manager::OperationId,
        command: super::Command,
    ) -> anyhow::Result<super::Output>;
    fn status(&self) -> CoreLifecycleStatus;
    fn snapshot_store(&self) -> Option<crate::client::runtime::RuntimeSnapshotStore> {
        None
    }
    fn runtime(&self) -> crate::client::runtime::RuntimeLifecycleState {
        self.snapshot_store()
            .map(|store| store.read())
            .unwrap_or_default()
    }
    fn subscribe_reconciler(&self) -> Option<tokio::sync::watch::Receiver<ReconcilerStatus>>;
    fn reconciler_status(&self) -> ReconcilerStatus;
    async fn settled(&self, domain: SourceDomain, version: u64) -> ReconcilerStatus;
    fn source_committed(&self, domain: SourceDomain, version: u64, reconcile_requested: bool);
    fn request_runtime_rebuild(&self);
    async fn request_service_endpoint_down_if(
        &self,
        still_current: Box<dyn Fn() -> bool + Send + 'static>,
    );
    fn service_status(&self) -> ServiceHostStatus;
    fn observe_service_status(&self, info: chimera_ipc::types::StatusInfo<'static>);
    fn observe_service_probe_failure(&self);
    async fn patch_application_config(
        &self,
        patch: chimera_config::application::ChimeraAppConfigPatch,
    ) -> anyhow::Result<ApplicationPatchResult>;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    async fn disable_stale_system_proxy(
        &self,
        system_proxy: crate::client::system_proxy::SystemProxyClient,
        expected_port: u16,
        expected_core_state_changed_at: i64,
        desired_before: bool,
        original: chimera_contracts::system_proxy::OsProxyConfig,
        notifications: Arc<dyn crate::client::effects::ports::CommitNotifications>,
        persist_legacy_mirror: Arc<dyn Fn() -> anyhow::Result<()> + Send + Sync>,
    ) -> Result<(), crate::client::system_proxy::SystemProxyActionError>;
    async fn request_service_endpoint_down(&self) {
        self.request_service_endpoint_down_if(Box::new(|| true))
            .await;
    }
}

#[cfg(feature = "test-support")]
#[async_trait::async_trait]
impl<W: Send + 'static> RuntimeReconciler for ActorClient<W, ProxyHandle> {
    fn handoff(&self) -> Arc<tokio::sync::RwLock<()>> {
        self.handoff.clone()
    }
    async fn call_as(
        &self,
        id: chimera_core_manager::OperationId,
        command: super::Command,
    ) -> anyhow::Result<super::Output> {
        ActorClient::call_as(self, id, command).await
    }
    fn status(&self) -> CoreLifecycleStatus {
        ActorClient::status(self)
    }

    fn snapshot_store(&self) -> Option<crate::client::runtime::RuntimeSnapshotStore> {
        ActorClient::snapshot_store(self)
    }

    fn runtime(&self) -> crate::client::runtime::RuntimeLifecycleState {
        ActorClient::runtime(self)
    }

    fn subscribe_reconciler(&self) -> Option<tokio::sync::watch::Receiver<ReconcilerStatus>> {
        Some(ActorClient::subscribe_reconciler(self))
    }

    fn reconciler_status(&self) -> ReconcilerStatus {
        ActorClient::reconciler_status(self)
    }

    async fn settled(&self, domain: SourceDomain, version: u64) -> ReconcilerStatus {
        ActorClient::settled(self, domain, version).await
    }

    fn source_committed(&self, domain: SourceDomain, version: u64, reconcile_requested: bool) {
        ActorClient::source_committed(
            self,
            domain,
            chimera_state_engine::Version::new(version),
            reconcile_requested,
        )
    }

    fn request_runtime_rebuild(&self) {
        ActorClient::request_runtime_rebuild(self)
    }

    async fn request_service_endpoint_down_if(
        &self,
        still_current: Box<dyn Fn() -> bool + Send + 'static>,
    ) {
        ActorClient::request_service_endpoint_down_if(self, still_current).await
    }

    fn service_status(&self) -> ServiceHostStatus {
        ActorClient::service_status(self)
    }

    fn observe_service_status(&self, info: chimera_ipc::types::StatusInfo<'static>) {
        ActorClient::observe_service_status(self, info)
    }

    fn observe_service_probe_failure(&self) {
        ActorClient::observe_service_probe_failure(self)
    }

    async fn patch_application_config(
        &self,
        patch: chimera_config::application::ChimeraAppConfigPatch,
    ) -> anyhow::Result<ApplicationPatchResult> {
        ActorClient::patch_application_config(self, patch).await
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    async fn disable_stale_system_proxy(
        &self,
        system_proxy: crate::client::system_proxy::SystemProxyClient,
        expected_port: u16,
        expected_core_state_changed_at: i64,
        desired_before: bool,
        original: chimera_contracts::system_proxy::OsProxyConfig,
        notifications: Arc<dyn crate::client::effects::ports::CommitNotifications>,
        persist_legacy_mirror: Arc<dyn Fn() -> anyhow::Result<()> + Send + Sync>,
    ) -> Result<(), crate::client::system_proxy::SystemProxyActionError> {
        ActorClient::disable_stale_system_proxy(
            self,
            system_proxy,
            expected_port,
            expected_core_state_changed_at,
            desired_before,
            original,
            notifications,
            persist_legacy_mirror,
        )
        .await
    }
}

impl<W: Send + 'static> ActorClient<W, ProxyHandle> {
    pub fn handoff(&self) -> Arc<tokio::sync::RwLock<()>> {
        self.handoff.clone()
    }
    pub async fn call_as(
        &self,
        id: chimera_core_manager::OperationId,
        command: super::Command,
    ) -> anyhow::Result<super::Output> {
        use super::{Command, Output};
        use crate::client::core_lifecycle::{ServiceOperation, command::Command as Lower};
        match command {
            Command::Startup => {
                return Ok(Output::Startup(Box::new(self.startup_as(id, None).await?)));
            }
            Command::Start => {
                self.execute_core_intent(id, super::plan::RunIntent::Running)
                    .await?
            }
            Command::StopCore => {
                self.execute_core_intent(id, super::plan::RunIntent::Stopped)
                    .await?
            }
            Command::Retry => {
                if self.startup_recovery_needed() {
                    self.recover_startup_as(id).await?
                } else {
                    self.submit_as(id, Lower::Reconcile).await?
                }
            }
            Command::Shutdown => self.submit_as(id, Lower::Shutdown).await?,
            Command::ScriptStorageCommitted(revision) => {
                self.submit_as(id, Lower::ScriptStorageCommitted { revision })
                    .await?
            }
            Command::InterruptConnections => {
                return Ok(Output::Interruption(self.interrupt_as(id).await?));
            }
            Command::ReplaceCoreBinary(artifact) => {
                self.submit_as(id, Lower::replace_core_binary(artifact, self.handoff())?)
                    .await?
            }
            Command::InstallService => self.service_as(id, ServiceOperation::Install).await?,
            Command::StartService => self.service_as(id, ServiceOperation::Start).await?,
            Command::StopService => self.service_as(id, ServiceOperation::Stop).await?,
            Command::RestartService => self.service_as(id, ServiceOperation::Restart).await?,
            Command::UpdateService => self.service_as(id, ServiceOperation::Update).await?,
            Command::UninstallService => self.service_as(id, ServiceOperation::Uninstall).await?,
        }
        Ok(Output::Unit)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub async fn disable_stale_system_proxy(
        &self,
        system_proxy: crate::client::system_proxy::SystemProxyClient,
        expected_port: u16,
        expected_core_state_changed_at: i64,
        desired_before: bool,
        original: chimera_contracts::system_proxy::OsProxyConfig,
        notifications: Arc<dyn crate::client::effects::ports::CommitNotifications>,
        persist_legacy_mirror: Arc<dyn Fn() -> anyhow::Result<()> + Send + Sync>,
    ) -> Result<(), crate::client::system_proxy::SystemProxyActionError> {
        self.execute(Command::DisableStaleSystemProxy {
            system_proxy,
            expected_port,
            expected_core_state_changed_at,
            desired_before,
            original,
            notifications,
            persist_legacy_mirror,
        })
        .await
        .map_err(|error| {
            error
                .downcast::<crate::client::system_proxy::SystemProxyActionError>()
                .unwrap_or_else(|error| {
                    crate::client::system_proxy::SystemProxyActionError::Failed(error.to_string())
                })
        })
    }
}
