//! Lower lifecycle execution shared by the only runtime owner.
//! The host supplies source snapshots and platform ports, never a second
//! command queue or independent Core controller.
use super::{
    CoreLifecycleWorkflow, ServiceOperation,
    command::{ApplicationPatchResult, Command},
    ports::{BinaryInstaller, CoreLifecyclePort, PreparedRuntime, ServiceTransitionLease},
    workflow::ServiceRecovery,
};
use crate::client::reconciler::{
    authority::RuntimeSourceAuthority, committed::SourceDomain, plan::Trigger,
    state::RuntimeProgress,
};
use chimera_config::{
    application::{ChimeraAppConfig, ChimeraAppConfigPatch},
    profile::Profiles,
};
use chimera_core_manager::CoreSpec;
use std::{
    collections::BTreeMap,
    sync::{Arc, atomic::Ordering},
};

#[async_trait::async_trait]
pub trait LifecycleHost: Send + Sync {
    type SystemProxy: Send + 'static;
    // Only the host's extension can own fixture-specific state. Production
    // execution must not require the test-only StartupRetryTarget.
    type ExtensionState: Send;
    async fn replacement_intent(
        &self,
        target: chimera_config::application::ClashCore,
    ) -> anyhow::Result<Arc<crate::actor_v2::intent::RuntimeIntent>>;
    fn application_config(&self) -> ChimeraAppConfig;
    fn core(&self) -> &dyn CoreLifecyclePort;
    fn mode_interruption_enabled(&self) -> anyhow::Result<bool>;
    fn installer(&self) -> &dyn BinaryInstaller;
    fn service_recovery(&self) -> &parking_lot::Mutex<ServiceRecovery>;
    fn progress(&self) -> &parking_lot::Mutex<RuntimeProgress>;
    fn clear_round_effects(&self);
    fn canonical_convergence_session(&self) -> bool;
    async fn reconcile_with_trigger(
        &self,
        operation_id: chimera_core_manager::OperationId,
        trigger: Trigger,
    ) -> anyhow::Result<()>;
    async fn apply_checked_runtime(
        &self,
        operation_id: chimera_core_manager::OperationId,
        prepared: PreparedRuntime,
        core_spec: CoreSpec,
        domain: SourceDomain,
        version: u64,
        authority: Arc<dyn RuntimeSourceAuthority>,
        interrupt_mode: bool,
    ) -> anyhow::Result<()>;
    async fn retry_deferred_profiles(
        &self,
        operation_id: chimera_core_manager::OperationId,
        digest: &str,
    ) -> anyhow::Result<()>;
    async fn reconcile_profiles(
        &self,
        profiles: Arc<Profiles>,
        staged_content: BTreeMap<String, String>,
    ) -> anyhow::Result<()>;
    async fn patch_application_config_with_result(
        &self,
        patch: ChimeraAppConfigPatch,
        service_connected: bool,
    ) -> anyhow::Result<ApplicationPatchResult>;
    async fn maintain_service_release(&self) -> anyhow::Result<()>;
    async fn report_service_endpoint_down(
        &self,
        transition: &mut dyn ServiceTransitionLease,
    ) -> anyhow::Result<bool>;
    fn record_service_reconnected(&self);
    async fn refresh_service_recovery_host(&self);
    async fn execute_extension(
        &self,
        command: Command<Self::SystemProxy>,
        extension_state: &mut Self::ExtensionState,
    ) -> anyhow::Result<()>;
}

pub async fn execute<H: LifecycleHost + ?Sized>(
    host: &H,
    operation_id: chimera_core_manager::OperationId,
    command: Command<H::SystemProxy>,
    extension_state: &mut H::ExtensionState,
) -> anyhow::Result<()> {
    // Reference's explicit interruption does not invalidate a confirmed
    // runtime selection or start another apply/recovery round.
    if let Command::InterruptConnections { reply } = command {
        host.clear_round_effects();
        host.progress().lock().clear_pending();
        let failure = if host.mode_interruption_enabled()? {
            crate::client::reconciler::apply::CheckedConnectionEffect {
                change: crate::client::reconciler::committed::SelectionChange::Mode,
                replaced: Some(false),
                context: super::apply::prepare_apply(
                    host.core(),
                    operation_id,
                    super::apply::RuntimeApplyOptions {
                        interrupt_connections: Some(crate::connections::ConnectionScope::All),
                    },
                )
                .await,
            }
            .finish()
            .await
        } else {
            None
        };
        let _ = reply.send(failure);
        return Ok(());
    }
    host.clear_round_effects();
    host.progress().lock().clear_pending();
    // Retain selection only for the exact checked apply or ref's prepared
    // selection reuse paths. Never carry stale evidence across a new round.
    let prepared_selection_candidate = matches!(
        &command,
        Command::ReconcileSource | Command::ScriptStorageCommitted { .. } | Command::Reconcile
    ) || (host.canonical_convergence_session()
        && matches!(&command, Command::StartCore | Command::RecoverCore));
    if !prepared_selection_candidate && !matches!(&command, Command::ApplyChecked { .. }) {
        host.progress().lock().invalidate_selection();
    }
    let result = match command {
        Command::RecoverCore => {
            host.reconcile_with_trigger(operation_id, Trigger::CoreChanged)
                .await
        }
        Command::Reconcile => {
            host.reconcile_with_trigger(operation_id, Trigger::Retry)
                .await
        }
        Command::ReconcileSource | Command::ScriptStorageCommitted { .. } => {
            host.reconcile_with_trigger(operation_id, Trigger::SourceCommitted)
                .await
        }
        Command::ApplyChecked {
            prepared,
            core_spec,
            domain,
            version,
            authority,
            interrupt_mode,
        } => {
            host.apply_checked_runtime(
                operation_id,
                prepared,
                core_spec,
                domain,
                version,
                authority,
                interrupt_mode,
            )
            .await
        }
        Command::StartCore => {
            host.reconcile_with_trigger(operation_id, Trigger::Start)
                .await
        }
        Command::RetryDeferredProfiles { digest } => {
            host.retry_deferred_profiles(operation_id, &digest).await
        }
        Command::ReconcileProfiles {
            profiles,
            staged_content,
        } => host.reconcile_profiles(profiles, staged_content).await,
        Command::Shutdown => {
            host.service_recovery().lock().suppress();
            host.core().stop().await
        }
        Command::StopCore => host.core().stop().await,
        Command::PatchApplicationConfig {
            patch,
            service_connected,
            degradations,
            runtime_converged,
        } => host
            .patch_application_config_with_result(patch, service_connected)
            .await
            .map(|result| {
                // Notified source apply is a separate queued Core operation. The
                // source-command completion cannot mark it Converged.
                runtime_converged.store(
                    result.notified_version.is_none() && result.degradations.is_empty(),
                    Ordering::Release,
                );
                let _ = degradations.send(result);
            }),
        Command::ReplaceCoreBinary(artifact) => {
            super::binary::replace_binary(host, operation_id, artifact).await
        }
        Command::InstallService(mut transition) => {
            CoreLifecycleWorkflow::execute(
                host,
                operation_id,
                ServiceOperation::Install,
                transition.as_mut(),
                None,
            )
            .await
        }
        Command::StartService {
            mut transition,
            ready_timeout,
        } => {
            CoreLifecycleWorkflow::execute(
                host,
                operation_id,
                ServiceOperation::Start,
                transition.as_mut(),
                Some(ready_timeout),
            )
            .await
        }
        Command::StopService(mut transition) => {
            CoreLifecycleWorkflow::execute(
                host,
                operation_id,
                ServiceOperation::Stop,
                transition.as_mut(),
                None,
            )
            .await
        }
        Command::RestartService {
            mut transition,
            ready_timeout,
        } => {
            CoreLifecycleWorkflow::execute(
                host,
                operation_id,
                ServiceOperation::Restart,
                transition.as_mut(),
                Some(ready_timeout),
            )
            .await
        }
        Command::UpdateService(mut transition) => {
            CoreLifecycleWorkflow::execute(
                host,
                operation_id,
                ServiceOperation::Update,
                transition.as_mut(),
                None,
            )
            .await
        }
        Command::UninstallService(mut transition) => {
            CoreLifecycleWorkflow::execute(
                host,
                operation_id,
                ServiceOperation::Uninstall,
                transition.as_mut(),
                None,
            )
            .await
        }
        Command::MaintainServiceRelease => host.maintain_service_release().await,
        Command::ServiceEndpointDown(mut transition) => {
            match host.report_service_endpoint_down(transition.as_mut()).await {
                Ok(recovered) => {
                    if recovered {
                        host.record_service_reconnected();
                    }
                    Ok(())
                }
                Err(error) => Err(error),
            }
        }
        command => host.execute_extension(command, extension_state).await,
    };

    if prepared_selection_candidate && result.is_err() {
        host.progress().lock().invalidate_selection();
    }
    host.refresh_service_recovery_host().await;
    result
}
