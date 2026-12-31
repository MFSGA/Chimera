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

use crate::actor_v2::{
    CoreClient, facade::CoreFacade, router::CoreStatusProjection, service_actor::ServiceClient,
};
use crate::client::core_lifecycle::ServiceOperation;
use chimera_runtime_values::core_status::ServiceHostStatus;
use std::sync::Arc;
use tokio::sync::watch;

enum Command {
    Startup,
    Start,
    Retry,
    StopCore,
    ReplaceCoreBinary(super::core_lifecycle::ports::PreparedCoreBinary),
    InstallService,
    StartService(std::time::Duration),
    StopService,
    RestartService(std::time::Duration),
    UpdateService,
    UninstallService,
    InterruptConnections,
    Shutdown,
    ScriptStorageCommitted(u64),
}

enum Output {
    Unit,
    Startup(Box<super::app_lifecycle::CompletedLifecycleOperation>),
    Interruption(Option<chimera_contracts::runtime::Degradation>),
}

fn refuse(command: Command, error: &anyhow::Error) {
    if let Command::ReplaceCoreBinary(artifact) = command {
        worker::finish_binary_progress(artifact.progress.as_ref(), Some(&error.to_string()));
    }
}

/// The actor's own watch is the only source for shared service reads.
/// Existing lifecycle commands still cross the desktop transition port.
pub struct RuntimeReconcilerClient(Arc<ClientInner>);
struct ClientInner {
    runtime: Option<Arc<super::runtime::RuntimeSnapshotStore>>,
    reconciler: Option<watch::Receiver<ReconcilerStatus>>,
    handoff: Arc<tokio::sync::RwLock<()>>,
    core: Option<CoreClient>,
    ref_facade: Option<CoreFacade>,
    service_status: watch::Receiver<ServiceHostStatus>,
    _service: ServiceClient,
    lifecycle: Option<Arc<dyn facade::RuntimeReconciler>>,
}
impl RuntimeReconcilerClient {
    pub(super) fn new(
        core: Option<CoreClient>,
        service: ServiceClient,
        lifecycle: Option<Arc<dyn facade::RuntimeReconciler>>,
    ) -> Self {
        Self(Arc::new(ClientInner {
            runtime: lifecycle.as_ref().and_then(|owner| owner.snapshot_store()),
            reconciler: lifecycle
                .as_ref()
                .and_then(|owner| owner.subscribe_reconciler()),
            handoff: lifecycle
                .as_ref()
                .map(|runtime| runtime.handoff())
                .unwrap_or_default(),
            ref_facade: core
                .as_ref()
                .map(|core| CoreFacade::new(core.clone(), service.clone())),
            core,
            service_status: service.subscribe(),
            _service: service,
            lifecycle,
        }))
    }
    pub(super) fn lifecycle(&self) -> Option<&Arc<dyn facade::RuntimeReconciler>> {
        self.0.lifecycle.as_ref()
    }
    #[cfg(feature = "test-support")]
    pub(super) fn replace_lifecycle(&mut self, lifecycle: Arc<dyn facade::RuntimeReconciler>) {
        let inner = Arc::get_mut(&mut self.0).expect("one fixture owner");
        inner.handoff = lifecycle.handoff();
        inner.runtime = lifecycle.snapshot_store();
        inner.reconciler = lifecycle.subscribe_reconciler();
        inner.lifecycle = Some(lifecycle);
    }
    #[cfg(feature = "test-support")]
    pub(super) fn replace_service(&mut self, service: ServiceClient) {
        let inner = Arc::get_mut(&mut self.0).expect("one fixture owner");
        inner.service_status = service.subscribe();
        inner._service = service;
    }

    pub(super) fn core_api(&self) -> &Option<CoreClient> {
        &self.0.core
    }
    pub(super) fn ref_facade(&self) -> &Option<CoreFacade> {
        &self.0.ref_facade
    }
    #[cfg(feature = "test-support")]
    pub(super) fn replace_core(&mut self, core: Option<CoreClient>) {
        Arc::get_mut(&mut self.0).expect("one fixture owner").core = core;
    }
    #[cfg(feature = "test-support")]
    pub(super) fn replace_facade(&mut self, facade: Option<CoreFacade>) {
        Arc::get_mut(&mut self.0)
            .expect("one fixture owner")
            .ref_facade = facade;
    }
    pub fn core_status(&self) -> Option<CoreStatusProjection> {
        if let Some(facade) = self.ref_facade() {
            return Some(facade.core_status());
        }
        self.0.core.as_ref().map(CoreClient::status)
    }
    pub fn core_events(&self) -> Option<tokio::sync::broadcast::Receiver<CoreStatusProjection>> {
        self.0.core.as_ref().map(CoreClient::subscribe_events)
    }
    pub fn service_status(&self) -> ServiceHostStatus {
        self.0.service_status.borrow().clone()
    }
    pub fn service_events(&self) -> watch::Receiver<ServiceHostStatus> {
        self.0.service_status.clone()
    }
    fn commands(&self) -> anyhow::Result<&dyn facade::RuntimeReconciler> {
        self.0
            .lifecycle
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("runtime reconciler is not connected"))
    }
    pub fn observe_service_status(&self, info: chimera_ipc::types::StatusInfo<'static>) {
        if let Some(owner) = self.lifecycle() {
            owner.observe_service_status(info);
        }
    }

    pub fn observe_service_probe_failure(&self) {
        if let Some(owner) = self.lifecycle() {
            owner.observe_service_probe_failure();
        }
    }

    pub async fn request_service_endpoint_down_if(
        &self,
        still_current: impl Fn() -> bool + Send + 'static,
    ) {
        if let Some(owner) = self.lifecycle() {
            owner
                .request_service_endpoint_down_if(Box::new(still_current))
                .await;
        }
    }

    pub fn request_runtime_rebuild(&self) {
        if let Some(owner) = self.lifecycle() {
            owner.request_runtime_rebuild();
        }
    }

    pub fn status(&self) -> anyhow::Result<mailbox::CoreLifecycleStatus> {
        Ok(self.commands()?.status())
    }

    pub(super) fn snapshot_store(&self) -> Option<Arc<super::runtime::RuntimeSnapshotStore>> {
        self.0.runtime.clone()
    }

    pub fn runtime(&self) -> super::runtime::RuntimeReadView {
        self.0
            .runtime
            .as_ref()
            .map(|store| store.read())
            .unwrap_or_default()
    }

    pub fn subscribe_reconciler(&self) -> Option<watch::Receiver<ReconcilerStatus>> {
        self.0.reconciler.clone()
    }

    pub(super) fn reconciler_status(&self) -> anyhow::Result<ReconcilerStatus> {
        match &self.0.reconciler {
            Some(status) => Ok(status.borrow().clone()),
            None => Ok(self.commands()?.reconciler_status()),
        }
    }

    pub(super) async fn settled(
        &self,
        domain: committed::SourceDomain,
        version: u64,
    ) -> Option<ReconcilerStatus> {
        // A source-only acknowledgement cannot confirm a runtime application.
        status::runtime_settled(self.subscribe_reconciler()?, domain, version).await
    }

    pub async fn startup_reconcile(&self) -> startup_policy::StartupReport {
        super::app_lifecycle::startup_report(match self.call(Command::Startup).await {
            Ok(Output::Startup(completed)) => Ok(*completed),
            Ok(_) => unreachable!(),
            Err(error) => Err(error),
        })
    }

    pub(super) async fn script_storage_committed(&self, revision: u64) -> anyhow::Result<()> {
        self.unit(Command::ScriptStorageCommitted(revision)).await
    }

    pub(super) async fn script_storage_settled(&self, revision: u64) -> Option<ReconcilerStatus> {
        Some(status::script_storage_settled(self.subscribe_reconciler()?, revision).await)
    }

    pub fn source_committed(
        &self,
        domain: committed::SourceDomain,
        version: u64,
        reconcile_requested: bool,
    ) {
        if let Some(owner) = self.0.lifecycle.as_ref() {
            owner.source_committed(domain, version, reconcile_requested)
        }
    }

    pub(super) async fn patch_application_config(
        &self,
        patch: chimera_config::application::ChimeraAppConfigPatch,
    ) -> anyhow::Result<super::core_lifecycle::command::ApplicationPatchResult> {
        self.commands()?.patch_application_config(patch).await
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
        self.unit(Command::Retry).await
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
        super::runtime_recovery::ObservedRuntime::from_status(&self.core_status()?)
            .confirmed_applied_kind(|| self.snapshot_store()?.last_confirmed_runtime_receipt())
    }

    pub async fn install_service(&self) -> anyhow::Result<()> {
        self.unit(Command::InstallService).await
    }
    pub async fn start_service(&self, ready_timeout: std::time::Duration) -> anyhow::Result<()> {
        self.unit(Command::StartService(ready_timeout)).await
    }
    pub async fn stop_service(&self) -> anyhow::Result<()> {
        self.unit(Command::StopService).await
    }
    pub async fn restart_service(&self, ready_timeout: std::time::Duration) -> anyhow::Result<()> {
        self.unit(Command::RestartService(ready_timeout)).await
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
        let owner = match self.commands() {
            Ok(owner) => owner,
            Err(error) => {
                refuse(command, &error);
                return Err(error);
            }
        };
        match command {
            Command::Startup => {
                return Ok(Output::Startup(Box::new(owner.startup_reconcile().await?)));
            }
            Command::Start => owner.start_core().await?,
            Command::StopCore => owner.stop_core().await?,
            Command::Retry => owner.reconcile().await?,
            Command::Shutdown => owner.shutdown().await?,
            Command::ScriptStorageCommitted(revision) => {
                owner.script_storage_committed(revision).await?
            }
            Command::InterruptConnections => {
                return Ok(Output::Interruption(owner.interrupt_connections().await?));
            }
            Command::ReplaceCoreBinary(artifact) => owner.replace_core_binary(artifact).await?,
            Command::InstallService => owner.unit(ServiceOperation::Install).await?,
            Command::StartService(timeout) => owner.unit(ServiceOperation::Start(timeout)).await?,
            Command::StopService => owner.unit(ServiceOperation::Stop).await?,
            Command::RestartService(timeout) => {
                owner.unit(ServiceOperation::Restart(timeout)).await?
            }
            Command::UpdateService => owner.unit(ServiceOperation::Update).await?,
            Command::UninstallService => owner.unit(ServiceOperation::Uninstall).await?,
        }
        Ok(Output::Unit)
    }
}
pub use plan::Conclusion;
pub use status::ReconcilerStatus;
