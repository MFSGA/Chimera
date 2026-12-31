//! Latest ref RuntimeReconciler decision engine.
//! Shared policy and serialized execution; the sole reconciler owns state.

pub mod adapters;
mod upgrade;
pub(crate) use upgrade::CoreUpgradeGate;
pub mod plan;
pub mod profiles;

pub mod committed;
pub mod workflow;

pub mod attempt;
pub mod authority;
pub mod checked;
pub mod inputs;
pub mod mutation;
pub mod ports;
pub mod preparation;
pub mod status;

pub mod apply;
pub mod state;

pub mod decision;
pub mod proof;
pub mod release;
pub mod service_evidence;
pub mod startup;

pub mod check;
pub mod check_record;

pub mod round;

pub mod reestablish;

pub mod startup_policy;

pub mod startup_executor;

pub mod committed_round;

pub mod apply_executor;

pub mod source_dispatch;

pub mod completion;

pub mod mutation_policy;
pub mod workflow_mutation;
pub mod workflow_progress;

pub mod mailbox;

pub mod worker;

pub mod convergence_executor;

pub mod source_capture;

pub mod startup_transaction;

pub mod composition;

pub mod application_command;

pub mod dispatch;

pub mod startup_convergence;

pub mod service_observer;

pub mod client;

pub mod actor_state;

pub mod actor;

pub mod application_workflow;

pub mod source_transaction;

pub mod facade;

pub mod legacy_check;

use crate::actor_v2::{CoreObserver, router::CoreStatusProjection, service_actor::ServiceClient};
use chimera_core_manager::OperationId;
use chimera_runtime_values::core_status::ServiceHostStatus;
use std::sync::Arc;
use tokio::sync::watch;

pub enum Command {
    Startup,
    Start,
    Retry,
    StopCore,
    ReplaceCoreBinary(super::core_lifecycle::ports::PreparedCoreBinary),
    InstallService,
    StartService,
    StopService,
    RestartService,
    UpdateService,
    UninstallService,
    InterruptConnections,
    Shutdown,
    ScriptStorageCommitted(u64),
}

pub enum Output {
    Unit,
    Startup(Box<super::app_lifecycle::CompletedLifecycleOperation>),
    Interruption(Option<chimera_contracts::runtime::Degradation>),
}

#[cfg(any(test, feature = "test-support"))]
fn refuse(command: Command, error: &anyhow::Error) {
    if let Command::ReplaceCoreBinary(artifact) = command {
        worker::finish_binary_progress(artifact.progress.as_ref(), Some(&error.to_string()));
    }
}

/// The actor's own watch is the only source for shared service reads.
/// Service and binary changes share the installation handoff gate.
pub struct RuntimeReconcilerClient(Arc<ClientInner>);
#[cfg(not(any(test, feature = "test-support")))]
use {super::runtime, mailbox::CoreLifecycleStatus, tokio::sync::broadcast};
#[cfg(not(any(test, feature = "test-support")))]
struct ClientInner {
    handoff: Arc<tokio::sync::RwLock<()>>,
    core: CoreObserver,
    runtime: runtime::RuntimeSnapshotStore,
    status: watch::Receiver<CoreLifecycleStatus>,
    reconciler: watch::Receiver<ReconcilerStatus>,
    service_status: watch::Receiver<ServiceHostStatus>,
    lifecycle: Arc<facade::Handle>,
    service: ServiceClient,
}
#[cfg(not(any(test, feature = "test-support")))]
impl RuntimeReconcilerClient {
    pub(super) fn new(
        core: CoreObserver,
        runtime: runtime::RuntimeSnapshotStore,
        service: ServiceClient,
        lifecycle: Arc<facade::Handle>,
    ) -> Self {
        Self(Arc::new(ClientInner {
            handoff: lifecycle.handoff(),
            core,
            runtime,
            status: lifecycle.status.clone(),
            reconciler: lifecycle.reconciler.clone(),
            service_status: service.subscribe(),
            lifecycle,
            service,
        }))
    }
    pub(super) fn lifecycle(&self) -> &Arc<facade::Handle> {
        &self.0.lifecycle
    }
    pub fn status(&self) -> CoreLifecycleStatus {
        self.0.status.borrow().clone()
    }
    pub fn reconciler_status(&self) -> ReconcilerStatus {
        self.0.reconciler.borrow().clone()
    }
    pub(crate) fn subscribe_reconciler(&self) -> watch::Receiver<ReconcilerStatus> {
        self.0.reconciler.clone()
    }
    pub(super) fn snapshot_store(&self) -> &runtime::RuntimeSnapshotStore {
        &self.0.runtime
    }
    pub fn runtime(&self) -> runtime::RuntimeLifecycleState {
        self.0.runtime.read()
    }
    pub fn core_status(&self) -> CoreStatusProjection {
        self.0.core.status()
    }
    pub fn core_events(&self) -> broadcast::Receiver<CoreStatusProjection> {
        self.0.core.subscribe_events()
    }
    pub fn service_status(&self) -> ServiceHostStatus {
        self.0.service_status.borrow().clone()
    }
    pub fn service_events(&self) -> watch::Receiver<ServiceHostStatus> {
        self.0.service_status.clone()
    }
}
#[cfg(any(test, feature = "test-support"))]
struct ClientInner {
    handoff: Arc<tokio::sync::RwLock<()>>,
    core: Option<CoreObserver>,
    service: ServiceClient,
    lifecycle: Option<Arc<facade::Handle>>,
}
#[cfg(any(test, feature = "test-support"))]
impl RuntimeReconcilerClient {
    pub(super) fn new(
        core: Option<CoreObserver>,
        service: ServiceClient,
        lifecycle: Option<Arc<facade::Handle>>,
    ) -> Self {
        Self(Arc::new(ClientInner {
            handoff: lifecycle
                .as_ref()
                .map(|owner| owner.handoff())
                .unwrap_or_default(),
            core,
            service,
            lifecycle,
        }))
    }
    pub(super) fn lifecycle(&self) -> Option<&Arc<facade::Handle>> {
        self.0.lifecycle.as_ref()
    }
    #[cfg(feature = "test-support")]
    pub(super) fn replace_lifecycle(&mut self, lifecycle: Arc<facade::Handle>) {
        let inner = Arc::get_mut(&mut self.0).expect("one fixture owner");
        inner.handoff = lifecycle.handoff();
        inner.lifecycle = Some(lifecycle);
    }
    #[cfg(feature = "test-support")]
    pub(super) fn replace_service(&mut self, service: ServiceClient) {
        let inner = Arc::get_mut(&mut self.0).expect("one fixture owner");
        inner.service = service;
    }

    #[cfg(feature = "test-support")]
    pub(super) fn replace_core(&mut self, core: Option<CoreObserver>) {
        Arc::get_mut(&mut self.0).expect("one fixture owner").core = core;
    }

    pub fn status(&self) -> anyhow::Result<mailbox::CoreLifecycleStatus> {
        Ok(self.commands()?.status())
    }

    pub(super) fn snapshot_store(&self) -> Option<super::runtime::RuntimeSnapshotStore> {
        #[cfg(feature = "test-support")]
        return self.lifecycle()?.snapshot_store();
        #[cfg(not(feature = "test-support"))]
        self.lifecycle()?.snapshot_store()
    }

    pub fn runtime(&self) -> super::runtime::RuntimeLifecycleState {
        self.lifecycle()
            .map(|owner| owner.runtime())
            .unwrap_or_default()
    }

    pub fn subscribe_reconciler(&self) -> Option<watch::Receiver<ReconcilerStatus>> {
        #[cfg(feature = "test-support")]
        return self.lifecycle()?.subscribe_reconciler();
        #[cfg(not(feature = "test-support"))]
        Some(self.lifecycle()?.subscribe_reconciler())
    }

    pub(super) fn reconciler_status(&self) -> anyhow::Result<ReconcilerStatus> {
        Ok(self.commands()?.reconciler_status())
    }

    pub fn core_status(&self) -> Option<CoreStatusProjection> {
        self.0.core.as_ref().map(CoreObserver::status)
    }
    pub fn core_events(&self) -> Option<tokio::sync::broadcast::Receiver<CoreStatusProjection>> {
        self.0.core.as_ref().map(CoreObserver::subscribe_events)
    }
    pub fn service_status(&self) -> ServiceHostStatus {
        self.0.service.status()
    }
    pub fn service_events(&self) -> watch::Receiver<ServiceHostStatus> {
        self.0.service.subscribe()
    }
}
impl RuntimeReconcilerClient {
    /// Windows requires an already running, owned Service before enabling TUN.
    /// Refuse a concurrent service action or app upgrade without waiting inside
    /// the lifecycle mailbox.
    #[cfg(windows)]
    pub fn reserve_tun_preflight(
        &self,
    ) -> Result<tokio::sync::OwnedRwLockWriteGuard<()>, chimera_contracts::core_compat::BlockReason>
    {
        self.0
            .handoff
            .clone()
            .try_write_owned()
            .map_err(|_| chimera_contracts::core_compat::BlockReason::Busy)
    }

    #[cfg(windows)]
    pub async fn wait_for_service_ready(
        &self,
        timeout: std::time::Duration,
        project: impl Fn(&ServiceHostStatus) -> crate::actor_v2::service_status::ServiceHostStatus,
    ) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.0.service.command_settled().await?,
            "a previous Service command is unresolved"
        );
        self.0
            .service
            .wait_until_ready(timeout, true, project)
            .await
    }

    #[cfg(any(test, feature = "test-support"))]
    fn commands(&self) -> anyhow::Result<&facade::Handle> {
        self.0
            .lifecycle
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("runtime reconciler is not connected"))
    }
    #[cfg(feature = "test-support")]
    pub fn observe_service_status(&self, info: chimera_ipc::types::StatusInfo<'static>) {
        if let Some(owner) = self.lifecycle() {
            owner.observe_service_status(info);
        }
    }

    #[cfg(feature = "test-support")]
    pub fn observe_service_probe_failure(&self) {
        if let Some(owner) = self.lifecycle() {
            owner.observe_service_probe_failure();
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn request_service_endpoint_down_if(
        &self,
        still_current: impl Fn() -> bool + Send + 'static,
    ) {
        let Some(owner) = self.lifecycle() else {
            return;
        };

        owner
            .request_service_endpoint_down_if(Box::new(still_current))
            .await;
    }

    pub fn request_runtime_rebuild(&self) {
        #[cfg(not(any(test, feature = "test-support")))]
        let owner = &self.0.lifecycle;
        #[cfg(any(test, feature = "test-support"))]
        let Some(owner) = self.lifecycle() else {
            return;
        };

        owner.request_runtime_rebuild();
    }

    pub fn reconciler_events(&self) -> Option<watch::Receiver<ReconcilerStatus>> {
        #[cfg(any(test, feature = "test-support"))]
        return self.subscribe_reconciler();
        #[cfg(not(any(test, feature = "test-support")))]
        Some(self.subscribe_reconciler())
    }
    pub(super) async fn settled(
        &self,
        domain: committed::SourceDomain,
        version: u64,
    ) -> Option<ReconcilerStatus> {
        // A source-only acknowledgement cannot confirm a runtime application.
        status::runtime_settled(self.reconciler_events()?, domain, version).await
    }

    pub async fn startup_reconcile(&self) -> startup_policy::StartupReport {
        let operation_id = OperationId::generate();
        super::app_lifecycle::startup_report(
            operation_id,
            match self.call_as(operation_id, Command::Startup).await {
                Ok(Output::Startup(completed)) => Ok(*completed),
                Ok(_) => unreachable!(),
                Err(error) => Err(error),
            },
        )
    }

    pub(super) async fn script_storage_committed(&self, revision: u64) -> anyhow::Result<()> {
        self.unit(Command::ScriptStorageCommitted(revision)).await
    }

    pub(super) async fn script_storage_settled(&self, revision: u64) -> Option<ReconcilerStatus> {
        Some(status::script_storage_settled(self.reconciler_events()?, revision).await)
    }

    pub fn source_committed(
        &self,
        domain: committed::SourceDomain,
        version: chimera_state_engine::Version,
        reconcile_requested: bool,
    ) {
        #[cfg(not(any(test, feature = "test-support")))]
        let owner = &self.0.lifecycle;
        #[cfg(any(test, feature = "test-support"))]
        let Some(owner) = self.lifecycle() else {
            return;
        };

        #[cfg(feature = "test-support")]
        let version = *version;
        owner.source_committed(domain, version, reconcile_requested)
    }

    pub(super) async fn patch_application_config(
        &self,
        patch: chimera_config::application::ChimeraAppConfigPatch,
    ) -> anyhow::Result<super::core_lifecycle::command::ApplicationPatchResult> {
        #[cfg(any(test, feature = "test-support"))]
        return self.commands()?.patch_application_config(patch).await;
        #[cfg(not(any(test, feature = "test-support")))]
        self.0.lifecycle.patch_application_config(patch).await
    }

    pub async fn reconcile_core(&self) -> anyhow::Result<()> {
        self.unit(Command::Start).await
    }

    pub async fn stop_core(&self) -> anyhow::Result<()> {
        self.unit(Command::StopCore).await
    }

    pub async fn shutdown(&self) -> anyhow::Result<()> {
        self.unit(Command::Shutdown).await
    }

    pub async fn retry_runtime(&self) -> anyhow::Result<()> {
        self.call(Command::Retry).await.map(|_| ())
    }

    pub(super) async fn interrupt_connections(
        &self,
    ) -> anyhow::Result<Option<chimera_contracts::runtime::Degradation>> {
        match self.call(Command::InterruptConnections).await? {
            Output::Interruption(failure) => Ok(failure),
            _ => unreachable!(),
        }
    }

    pub async fn replace_binary(
        &self,
        artifact: super::core_lifecycle::ports::PreparedCoreBinary,
    ) -> anyhow::Result<()> {
        self.unit(Command::ReplaceCoreBinary(artifact)).await
    }

    /// A disconnected projection can still carry the last instance's kind.
    /// Resolve only from the same live observation used for binary replacement.
    pub fn applied_core_kind(&self) -> Option<chimera_core_manager::CoreKind> {
        #[cfg(any(test, feature = "test-support"))]
        return super::runtime_recovery::ObservedRuntime::from_status(&self.core_status()?)
            .confirmed_applied_kind(|| self.snapshot_store()?.last_confirmed_runtime_receipt());
        #[cfg(not(any(test, feature = "test-support")))]
        super::runtime_recovery::ObservedRuntime::from_status(&self.core_status())
            .confirmed_applied_kind(|| self.snapshot_store().last_confirmed_runtime_receipt())
    }

    pub async fn install_service(&self) -> anyhow::Result<()> {
        self.unit(Command::InstallService).await
    }
    pub async fn start_service(&self) -> anyhow::Result<()> {
        self.unit(Command::StartService).await
    }
    pub async fn stop_service(&self) -> anyhow::Result<()> {
        self.unit(Command::StopService).await
    }
    pub async fn restart_service(&self) -> anyhow::Result<()> {
        self.unit(Command::RestartService).await
    }
    pub async fn update_service(&self) -> anyhow::Result<()> {
        self.unit(Command::UpdateService).await
    }
    pub async fn uninstall_service(&self) -> anyhow::Result<()> {
        self.unit(Command::UninstallService).await
    }
    async fn unit(&self, command: Command) -> anyhow::Result<()> {
        match self.call(command).await? {
            Output::Unit => Ok(()),
            _ => unreachable!(),
        }
    }

    async fn call(&self, command: Command) -> anyhow::Result<Output> {
        self.call_as(OperationId::generate(), command).await
    }

    async fn call_as(&self, id: OperationId, command: Command) -> anyhow::Result<Output> {
        #[cfg(not(any(test, feature = "test-support")))]
        let owner = &self.0.lifecycle;
        #[cfg(any(test, feature = "test-support"))]
        let owner = match self.commands() {
            Ok(owner) => owner,
            Err(error) => {
                refuse(command, &error);
                return Err(error);
            }
        };
        owner.call_as(id, command).await
    }
}
pub use plan::Conclusion;
pub use status::ReconcilerStatus;
