//! Latest ref RuntimeReconciler decision engine.
//! Shared policy and serialized execution; the sole reconciler owns state.

pub mod adapters;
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

use crate::actor_v2::service_actor::ServiceClient;
use chimera_runtime_values::core_status::ServiceHostStatus;
use std::sync::Arc;
use tokio::sync::watch;

/// The actor's own watch is the only source for shared service reads.
/// Existing lifecycle commands still cross the desktop transition port.
pub struct RuntimeReconcilerClient(Arc<ClientInner>);
struct ClientInner {
    service_status: watch::Receiver<ServiceHostStatus>,
    _service: ServiceClient,
    lifecycle: Option<Arc<dyn facade::RuntimeReconciler>>,
}
impl RuntimeReconcilerClient {
    pub(super) fn new(
        service: ServiceClient,
        lifecycle: Option<Arc<dyn facade::RuntimeReconciler>>,
    ) -> Self {
        Self(Arc::new(ClientInner {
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
        Arc::get_mut(&mut self.0)
            .expect("one fixture owner")
            .lifecycle = Some(lifecycle);
    }
    #[cfg(feature = "test-support")]
    pub(super) fn replace_service(&mut self, service: ServiceClient) {
        *self = Self::new(service, self.0.lifecycle.clone());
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
    pub async fn install_service(&self) -> anyhow::Result<()> {
        self.commands()?.install_service().await
    }
    pub async fn start_service(&self, ready_timeout: std::time::Duration) -> anyhow::Result<()> {
        self.commands()?.start_service(ready_timeout).await
    }
    pub async fn stop_service(&self) -> anyhow::Result<()> {
        self.commands()?.stop_service().await
    }
    pub async fn restart_service(&self, ready_timeout: std::time::Duration) -> anyhow::Result<()> {
        self.commands()?.restart_service(ready_timeout).await
    }
    pub async fn update_service(&self) -> anyhow::Result<()> {
        self.commands()?.update_service().await
    }
    pub async fn uninstall_service(&self) -> anyhow::Result<()> {
        self.commands()?.uninstall_service().await
    }
}

pub use plan::Conclusion;
pub use status::ReconcilerStatus;
