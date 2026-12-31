//! Application-level command execution, with one shared attempt owner.
use super::{startup_transaction::startup_report_result, workflow_progress::WorkflowProgress};
use crate::client::{core_lifecycle::command::Command, effects::ports::CommitNotifications};
use chimera_config::runtime::executor::ResolvedPortBindings;

#[async_trait::async_trait]
pub trait ApplicationCommandHost:
    AsRef<crate::client::core_lifecycle::CoreLifecycleWorkflow> + Send + Sync
{
    type SystemProxy: Send + 'static;
    async fn execute_lower(
        &self,
        operation_id: chimera_core_manager::OperationId,
        command: Command<Self::SystemProxy>,
    ) -> anyhow::Result<bool>;
    async fn effect_port_binding(&self) -> Option<ResolvedPortBindings>;
}

/// The caller must settle a previous attempt before the mailbox replies.
/// Test fixtures still have a separate TCC participant for that settlement.
pub enum ApplicationCommandOutcome {
    Settled { service_reconnected: bool },
    RecoverPrevious,
}

pub async fn execute_application_command<H: ApplicationCommandHost>(
    progress: &mut WorkflowProgress,
    lifecycle: &H,
    notifications: Option<&dyn CommitNotifications>,
    operation_id: chimera_core_manager::OperationId,
    command: Command<H::SystemProxy>,
) -> anyhow::Result<ApplicationCommandOutcome> {
    match command {
        Command::StartupReconcile {
            operation_id,
            #[cfg(any(test, feature = "test-support"))]
                transition: _transition,
        } => {
            let report = progress
                .startup_reconcile(operation_id, lifecycle.as_ref())
                .await;
            startup_report_result(&report)?;
            Ok(ApplicationCommandOutcome::Settled {
                service_reconnected: false,
            })
        }
        Command::RecoverStartup {
            operation_id,
            #[cfg(any(test, feature = "test-support"))]
                transition: _transition,
        } => {
            let report = progress
                .recover_startup(operation_id, lifecycle.as_ref())
                .await;
            startup_report_result(&report)?;
            Ok(ApplicationCommandOutcome::Settled {
                service_reconnected: false,
            })
        }
        Command::RetryStartup {
            operation_id,
            identity,
            #[cfg(any(test, feature = "test-support"))]
                transition: _transition,
        } => {
            let report = progress
                .retry_startup(operation_id, identity, lifecycle.as_ref())
                .await;
            startup_report_result(&report)?;
            Ok(ApplicationCommandOutcome::Settled {
                service_reconnected: false,
            })
        }
        Command::FollowService {
            operation_id,
            #[cfg(any(test, feature = "test-support"))]
                transition: _transition,
        } => {
            progress
                .follow_service(operation_id, lifecycle.as_ref())
                .await?;
            Ok(ApplicationCommandOutcome::Settled {
                service_reconnected: false,
            })
        }
        command @ Command::InterruptConnections { .. } => {
            lifecycle.execute_lower(operation_id, command).await?;
            Ok(ApplicationCommandOutcome::Settled {
                service_reconnected: false,
            })
        }
        Command::RecoverCore => {
            lifecycle
                .execute_lower(operation_id, Command::RecoverCore)
                .await?;
            Ok(ApplicationCommandOutcome::RecoverPrevious)
        }
        command @ (Command::Reconcile
        | Command::ReconcileSource
        | Command::ScriptStorageCommitted { .. })
            if progress.has_unresolved_attempt() =>
        {
            // Preserve the original ref trigger when recovering a legacy
            // committed target: explicit Retry is forced, whereas a
            // SourceCommitted notice must not replay a known refusal.
            lifecycle.execute_lower(operation_id, command).await?;
            Ok(ApplicationCommandOutcome::RecoverPrevious)
        }
        Command::CacheStartupUnsettled {
            operation_id,
            reason,
        } => {
            if progress.cache_startup_unsettled(operation_id, reason.clone()) {
                if let Some(notifications) = notifications {
                    let ports = lifecycle.effect_port_binding().await;
                    notifications.publish_full(ports);
                }
            }
            anyhow::bail!(reason)
        }
        command => {
            let source_only_patch = matches!(
                &command,
                Command::PatchApplicationConfig {
                    patch,
                    service_connected,
                    ..
                } if !crate::state::mutation::impact::
                    application_patch_requires_reconcile(patch, *service_connected)
            );
            let preserve_unresolved_attempt = progress.begin_lifecycle_attempt(
                operation_id,
                source_only_patch || matches!(&command, Command::Shutdown),
            );
            let refresh_startup_retry_identity =
                matches!(&command, Command::PatchApplicationConfig { .. });

            let refresh_startup_target = match &command {
                Command::Reconcile
                | Command::ReconcileSource
                | Command::ScriptStorageCommitted { .. }
                | Command::RecoverCore
                | Command::RetryDeferredProfiles { .. } => true,
                #[cfg(any(test, feature = "test-support"))]
                Command::SelectCore(_) | Command::ReconcileProfiles { .. } => true,
                Command::PatchApplicationConfig {
                    patch,
                    service_connected,
                    ..
                } => crate::state::mutation::impact::application_patch_requires_reconcile(
                    patch,
                    *service_connected,
                ),
                _ => false,
            };
            let outcome = lifecycle.execute_lower(operation_id, command).await;
            let service_reconnected = matches!(outcome, Ok(true));
            let result = outcome.map(|_| ());
            if refresh_startup_target {
                progress
                    .refresh_startup_retry_target_after_reconcile(lifecycle.as_ref(), &result)
                    .await;
            } else if refresh_startup_retry_identity && result.is_ok() {
                progress
                    .reschedule_startup_retry_after_committed_config_patch(lifecycle.as_ref())
                    .await;
            }
            progress.finish_lifecycle_attempt(
                preserve_unresolved_attempt,
                lifecycle.as_ref().outcome_uncertain(),
                &result,
            );
            result.map(|()| ApplicationCommandOutcome::Settled {
                service_reconnected,
            })
        }
    }
}
