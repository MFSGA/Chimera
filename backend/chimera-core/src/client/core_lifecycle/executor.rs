//! Lower lifecycle execution shared by the only runtime owner.
//! The host supplies source snapshots and platform ports, never a second
//! command queue or independent Core controller.
use super::{CoreLifecycleWorkflow, command::Command};
use crate::client::reconciler::plan::Trigger;
use std::sync::atomic::Ordering;

#[async_trait::async_trait]
pub trait LifecycleHost: Send + Sync {
    type SystemProxy: Send + 'static;
    // Only the host's extension can own fixture-specific state. Production
    // execution must not require the test-only StartupRetryTarget.
    type ExtensionState: Send;
    fn lifecycle(&self) -> &CoreLifecycleWorkflow;
    async fn execute_extension(
        &self,
        command: Command<Self::SystemProxy>,
        extension_state: &mut Self::ExtensionState,
    ) -> anyhow::Result<()>;
}

pub async fn execute<H: LifecycleHost + ?Sized>(
    extension: &H,
    operation_id: chimera_core_manager::OperationId,
    command: Command<H::SystemProxy>,
    extension_state: &mut H::ExtensionState,
) -> anyhow::Result<()> {
    let host = extension.lifecycle();
    // Reference's explicit interruption does not invalidate a confirmed
    // runtime selection or start another apply/recovery round.
    if let Command::InterruptConnections { reply } = command {
        host.clear_round_effects();
        host.progress.lock().clear_pending();
        let failure = if host.clash.get()?.break_connection.on_mode_change {
            crate::client::reconciler::apply::CheckedConnectionEffect {
                change: crate::client::reconciler::committed::SelectionChange::Mode,
                replaced: Some(false),
                context: CoreLifecycleWorkflow::prepare_apply(
                    host.core.as_ref(),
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
    host.progress.lock().clear_pending();
    // Retain selection only for the exact checked apply or ref's prepared
    // selection reuse paths. Never carry stale evidence across a new round.
    let prepared_selection_candidate = matches!(
        &command,
        Command::ReconcileSource | Command::ScriptStorageCommitted { .. } | Command::Reconcile
    ) || (host.canonical_convergence_session()
        && matches!(&command, Command::StartCore | Command::RecoverCore));
    if !prepared_selection_candidate && !matches!(&command, Command::ApplyChecked { .. }) {
        host.progress.lock().invalidate_selection();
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
            host.recovery.lock().suppress();
            host.core.stop().await
        }
        Command::StopCore => host.core.stop().await,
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
        Command::ReplaceCoreBinary(artifact, _lease) => {
            use super::workflow::RestartIntent;
            let desired_core = host.application.get_typed().core;
            let restart = host.replace_binary(&artifact).await?;
            if restart == RestartIntent::Owed {
                host.progress.lock().binary_restart = true;
                artifact.progress.restarting();
            } else if desired_core != artifact.target
                || host.progress.lock().run
                    != Some(crate::client::reconciler::plan::RunIntent::Running)
            {
                return Ok(());
            }
            // A previously missing selected executable can now satisfy a pending start.
            host.reconcile_with_trigger(operation_id, Trigger::BinaryReplaced { restart: true })
                .await?;
            Ok(())
        }
        Command::Service {
            _lease,
            operation,
            mut transition,
        } => {
            host.execute(operation_id, operation, transition.as_mut())
                .await
        }
        Command::MaintainServiceRelease => host.maintain_service_release().await,
        Command::ServiceEndpointDown(mut transition) => {
            match host.report_service_endpoint_down(transition.as_mut()).await {
                Ok(recovered) => {
                    if recovered {
                        host.service_recovery_reconnected
                            .store(true, Ordering::Release);
                    }
                    Ok(())
                }
                Err(error) => Err(error),
            }
        }
        command => extension.execute_extension(command, extension_state).await,
    };

    if prepared_selection_candidate && result.is_err() {
        host.progress.lock().invalidate_selection();
    }
    host.refresh_service_recovery_host().await;
    result
}
