//! Native Reconciler composition. The shared actor owns the production
//! workflow, mailbox, checked inbox, and client; only host capabilities enter here.
use crate::client::{
    ChimeraClient,
    application::ApplicationClient,
    clash_config::ClashConfigClient,
    core_lifecycle::{
        CoreLifecyclePort, CoreStatusSnapshot, PreparedCoreBinary, RuntimeTransformDiagnostics,
        ports,
    },
    runtime::RuntimePaths,
};
use chimera_core::actor_v2::service_status::ServiceHostStatus;
pub use chimera_core::client::app_lifecycle::CompletedLifecycleOperation;
pub use chimera_core::client::reconciler::mailbox::{
    CoreLifecycleOperationResult, CoreLifecycleStatus,
};
use std::{sync::Arc, time::Duration};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

#[cfg(not(test))]
pub(crate) use chimera_core::client::reconciler::composition::NativeReconcilerClient as RuntimeReconcilerClient;
#[cfg(test)]
#[path = "actor_fixture.rs"]
mod fixture;
#[cfg(test)]
pub(crate) use fixture::RuntimeReconcilerClient;

fn host_hooks() -> chimera_core::client::reconciler::actor_state::HostHooks {
    chimera_core::client::reconciler::actor_state::HostHooks {
        legacy_runtime_owned: crate::core::service::is_service_runtime_owned,
        legacy_service_connected: || crate::core::service::ipc::get_ipc_state().is_connected(),
        checked_clash_notice: |notice| {
            #[cfg(not(test))]
            crate::core::handle::Handle::notice_message(&crate::core::handle::Message::SetConfig(
                notice,
            ));
            #[cfg(test)]
            let _ = notice;
        },
    }
}
#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
pub(in crate::client) async fn spawn_with_profiles_and_content(
    core: Arc<dyn CoreLifecyclePort>,
    application: ApplicationClient,
    clash: ClashConfigClient,
    profiles: Option<chimera_core::state::StateSnapshot<chimera_config::profile::Profiles>>,
    content_reader: Option<crate::state::mutation::ProfileContentReader>,
    content_source: Option<
        Arc<dyn chimera_config::runtime::executor::ProfileContentSource + Send + Sync>,
    >,
    _runtime_paths: RuntimePaths,
    installer: Arc<dyn ports::BinaryInstaller>,
    service: Arc<dyn ports::ServiceLifecyclePort>,
    shutdown: CancellationToken,
    tasks: &TaskTracker,
) -> anyhow::Result<RuntimeReconcilerClient> {
    chimera_core::client::reconciler::composition::spawn_native_reconciler(
        chimera_core::client::reconciler::composition::NativeReconcilerArgs {
            application,
            clash: (*clash).clone(),
            profiles,
            content_reader,
            content_source,
            core,
            installer,
            service,
            profiles_dir: crate::utils::dirs::app_profiles_dir,
            host: host_hooks(),
            shutdown,
            tasks,
        },
        crate::client::service_status::project_actor_service_status,
    )
    .await
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(in crate::client) async fn spawn_with_profiles_and_content(
    core: Arc<dyn CoreLifecyclePort>,
    application: ApplicationClient,
    clash: ClashConfigClient,
    profiles: Option<chimera_core::state::StateSnapshot<chimera_config::profile::Profiles>>,
    content_reader: Option<crate::state::mutation::ProfileContentReader>,
    content_source: Option<
        Arc<dyn chimera_config::runtime::executor::ProfileContentSource + Send + Sync>,
    >,
    runtime_paths: RuntimePaths,
    installer: Arc<dyn ports::BinaryInstaller>,
    service: Arc<dyn ports::ServiceLifecyclePort>,
    shutdown: CancellationToken,
    tasks: &TaskTracker,
) -> anyhow::Result<RuntimeReconcilerClient> {
    RuntimeReconcilerClient::spawn_with_profiles_and_content(
        core,
        application,
        clash,
        profiles,
        content_reader,
        content_source,
        runtime_paths,
        installer,
        service,
        shutdown,
        tasks,
    )
    .await
}

impl ChimeraClient {
    pub(crate) async fn core_status(&self) -> anyhow::Result<CoreStatusSnapshot> {
        // Legacy frontend IPC only has Running/Stopped. Do not collapse ref's
        // Starting/Switching/Degraded projections into a fake Stopped result;
        // keep this compatibility endpoint until the UI consumes the typed
        // CoreActor projection directly.
        self.inner.shared.core().status().await
    }

    pub(crate) fn service_status(&self) -> ServiceHostStatus {
        if let Some(service) = self.inner.shared.service_actor() {
            return crate::client::service_status::project_actor_service_status(&service.status());
        }
        // Injected legacy lifecycle fixtures deliberately omit ServiceActor.
        // Production always owns the ref ServiceClient from Tauri setup().
        self.inner.reconciler().service_status()
    }

    pub(crate) fn observe_service_status(&self, info: chimera_ipc::types::StatusInfo<'static>) {
        self.inner.reconciler().observe_service_status(info);
    }

    pub(crate) fn observe_service_probe_failure(&self) {
        self.inner.reconciler().observe_service_probe_failure();
    }

    pub(crate) async fn request_service_endpoint_down(&self) {
        self.inner
            .reconciler()
            .request_service_endpoint_down()
            .await;
    }

    pub(crate) async fn request_service_endpoint_down_if<F>(&self, still_current: F)
    where
        F: Fn() -> bool + Send + 'static,
    {
        self.inner
            .reconciler()
            .request_service_endpoint_down_if(Box::new(still_current))
            .await;
    }

    pub(crate) fn core_lifecycle_status(&self) -> CoreLifecycleStatus {
        self.inner.reconciler().status()
    }

    pub(crate) fn request_runtime_rebuild(&self) {
        self.inner.reconciler().request_runtime_rebuild();
    }

    pub(crate) fn runtime_transform_diagnostics(
        &self,
    ) -> anyhow::Result<Option<RuntimeTransformDiagnostics>> {
        self.inner.shared.core().runtime_transform_diagnostics()
    }

    /// Ref: selecting a core is an Application source transaction, not a
    /// second mutating CoreLifecycle command. Preserve the commit receipt
    /// and post-commit runtime degradations for the UI.
    pub(crate) async fn change_core(
        &self,
        clash_core: crate::config::chimera::ClashCore,
    ) -> anyhow::Result<crate::client::runtime::MutationOutcome<()>> {
        self.patch_app_config(chimera_config::application::ChimeraAppConfigPatch {
            core: Some(clash_core),
            ..Default::default()
        })
        .await
    }

    pub(crate) async fn start_core(&self) -> anyhow::Result<()> {
        self.inner.shared.start_core().await
    }

    pub(crate) async fn stop_core(&self) -> anyhow::Result<()> {
        self.inner.shared.stop_core().await
    }

    pub(crate) async fn shutdown_core(&self) -> anyhow::Result<()> {
        self.inner.shared.shutdown_core().await
    }

    pub(crate) async fn replace_core_binary(
        &self,
        artifact: PreparedCoreBinary,
    ) -> anyhow::Result<()> {
        self.inner.shared.replace_core_binary(artifact).await
    }

    pub(crate) async fn stop_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler().stop_service().await
    }

    pub(crate) async fn install_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler().install_service().await
    }

    pub(crate) async fn uninstall_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler().uninstall_service().await
    }

    pub(crate) async fn update_service(&self) -> anyhow::Result<()> {
        self.inner.reconciler().update_service().await
    }

    pub(crate) async fn start_service(&self, ready_timeout: Duration) -> anyhow::Result<()> {
        self.inner.reconciler().start_service(ready_timeout).await
    }

    pub(crate) async fn restart_service(&self, ready_timeout: Duration) -> anyhow::Result<()> {
        self.inner.reconciler().restart_service(ready_timeout).await
    }
}
