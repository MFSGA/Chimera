//! Shared lower Service endpoint recovery, following the ref retry budget.
use super::{CoreLifecycleWorkflow, ports::ServiceTransitionLease, status::RunType};
use crate::client::reconciler::plan::Trigger;
use chimera_ipc::api::status::CoreState;

impl CoreLifecycleWorkflow {
    pub(super) async fn uninstall_service(
        &self,
        operation_id: chimera_core_manager::OperationId,
        transition: &mut dyn ServiceTransitionLease,
    ) -> anyhow::Result<()> {
        let service_generation = self
            .router
            .as_ref()
            .map(|router| router.status())
            .filter(|status| {
                status.host == chimera_contracts::execution_host::ExecutionHost::Service
            })
            .map(|status| status.generation);
        self.recovery.lock().suppress();
        transition.uninstall_daemon().await?;
        transition.confirm_stopped().await?;
        // The stopped daemon can no longer answer a status refresh. Leave
        // the released endpoint before checking run intent, even when idle.
        if let Some(generation) = service_generation {
            self.select_local_after_confirmed_service_release(Some(generation))
                .await?;
        }
        let app = &self.application.load().state;
        if !app.enable_service_mode || self.progress.lock().stopped(app) {
            return Ok(());
        }

        let before = self.core_status().await?;
        if !matches!(before.state, CoreState::Running) || before.run_type == RunType::Service {
            self.reconcile_with_trigger(operation_id, Trigger::ServiceOperation)
                .await?;
        }

        let after = self.core_status().await?;
        anyhow::ensure!(
            matches!(after.state, CoreState::Running) && after.run_type != RunType::Service,
            "core did not recover to the local host after Service uninstall"
        );
        Ok(())
    }

    pub(super) async fn start_service(
        &self,
        operation_id: chimera_core_manager::OperationId,
        transition: &mut dyn ServiceTransitionLease,
        restart: bool,
        ready_timeout: std::time::Duration,
    ) -> anyhow::Result<()> {
        if restart {
            transition.restart_daemon().await?;
        } else {
            transition.start_daemon().await?;
        }
        self.recovery.lock().rearm();
        let app = &self.application.load().state;
        if !app.enable_service_mode {
            return Ok(());
        }

        transition.confirm_ready(ready_timeout).await?;
        let app = &self.application.load().state;
        if !app.enable_service_mode || self.progress.lock().stopped(app) {
            return Ok(());
        }
        // A prepared apply never switches hosts. Complete the handoff under
        // this daemon lease, without starting a second daemon operation.
        let local = self.router.as_ref().is_some_and(|router| {
            router.status().host == chimera_contracts::execution_host::ExecutionHost::Local
        });
        if local {
            let (service, generation) = self.service_evidence().await;
            anyhow::ensure!(
                matches!(service, ServiceEvidence::CoreStopped { ready: true, .. })
                    && self.service_usable(service.phase(), generation) == Some(true),
                "Service handoff requires a ready daemon with a stopped Core"
            );
            let app = &self.application.load().state;
            if !app.enable_service_mode || self.progress.lock().stopped(app) {
                return Ok(());
            }
        }
        if local || self.recovery_incomplete() {
            self.adopt_ready_service().await?;
        }
        let before = self.core_status().await?;
        if !matches!(before.state, CoreState::Running) || before.run_type != RunType::Service {
            self.reconcile_with_trigger(operation_id, Trigger::ServiceOperation)
                .await?;
        }

        transition
            .confirm_ready(std::time::Duration::from_secs(5))
            .await?;
        let after = self.core_status().await?;
        anyhow::ensure!(
            matches!(after.state, CoreState::Running) && after.run_type == RunType::Service,
            "core did not reach the Chimera Service host"
        );
        Ok(())
    }

    pub(super) async fn stop_service(
        &self,
        operation_id: chimera_core_manager::OperationId,
        transition: &mut dyn ServiceTransitionLease,
    ) -> anyhow::Result<()> {
        let service_generation = self
            .router
            .as_ref()
            .map(|router| router.status())
            .filter(|status| {
                status.host == chimera_contracts::execution_host::ExecutionHost::Service
            })
            .map(|status| status.generation);
        self.recovery.lock().suppress();
        transition.stop_daemon().await?;
        transition.confirm_stopped().await?;
        // The stopped daemon can no longer answer a status refresh. Leave
        // the released endpoint before checking run intent, even when idle.
        if let Some(generation) = service_generation {
            self.select_local_after_confirmed_service_release(Some(generation))
                .await?;
        }
        let app = &self.application.load().state;
        if !app.enable_service_mode || self.progress.lock().stopped(app) {
            return Ok(());
        }

        let before = self.core_status().await?;
        if !matches!(before.state, CoreState::Running) || before.run_type == RunType::Service {
            self.reconcile_with_trigger(operation_id, Trigger::ServiceOperation)
                .await?;
        }

        let after = self.core_status().await?;
        anyhow::ensure!(
            matches!(after.state, CoreState::Running) && after.run_type != RunType::Service,
            "core did not recover to the local host after Service stop"
        );
        Ok(())
    }
}
#[cfg(any(test, feature = "test-support"))]
use crate::actor_v2::service_status::ServiceHostStatus;
use crate::client::reconciler::service_evidence::ServiceEvidence;

impl CoreLifecycleWorkflow {
    pub async fn service_evidence(&self) -> (ServiceEvidence, u64) {
        let service = self.service.as_ref();
        if let Some(actor) = service.service_client() {
            // Phase, ownership and generation must refer to the same probe.
            return match actor.probe().await {
                Ok(status) => {
                    let evidence =
                        crate::client::reconciler::service_observer::project_service_status(
                            service, &status,
                        );
                    (
                        ServiceEvidence::from_status(&evidence),
                        status.ready_generation,
                    )
                }
                Err(_) => (
                    ServiceEvidence::Unreadable {
                        phase: crate::actor_v2::service_policy::ServicePhase::Unknown,
                    },
                    actor.status().ready_generation,
                ),
            };
        }
        #[cfg(not(any(test, feature = "test-support")))]
        return (
            ServiceEvidence::Unreadable {
                phase: crate::actor_v2::service_policy::ServicePhase::Unknown,
            },
            0,
        );
        #[cfg(any(test, feature = "test-support"))]
        self.fixture_service_evidence().await
    }

    #[cfg(any(test, feature = "test-support"))]
    async fn fixture_service_evidence(&self) -> (ServiceEvidence, u64) {
        let service = self.service.as_ref();
        let legacy_status = self.service_status.as_ref();
        let probe = service.probe().await;
        if let Some(status) = service.actor_status() {
            // Actor-backed fixtures use ServiceActor for both the ownership evidence
            // and the readiness generation. Do NOT derive another generation
            // from CoreLifecycle's independent probe cache; it can disagree
            // across a daemon handoff or failed startup attempt.
            let generation = status.ready_generation;
            let evidence = if probe.is_ok() {
                ServiceEvidence::from_status(&status)
            } else {
                // An unanswered ref Actor probe is not a stop or Ready proof,
                // even if a previous watch snapshot was healthy.
                ServiceEvidence::Unreadable {
                    phase: crate::actor_v2::service_policy::ServicePhase::Unknown,
                }
            };
            return (evidence, generation);
        }
        let Ok(info) = probe else {
            let generation = legacy_status
                .map(|status| status.borrow().ready_generation)
                .unwrap_or_default();
            return (
                ServiceEvidence::Unreadable {
                    phase: crate::actor_v2::service_policy::ServicePhase::Unknown,
                },
                generation,
            );
        };
        // Legacy-only tests keep their injected probe/watch and restart-policy
        // semantics. No second read is performed against a production host.
        let runtime_owned = service.runtime_owned(&info);
        let previous = legacy_status
            .map(|status| status.borrow().clone())
            .unwrap_or_else(ServiceHostStatus::probing);
        let status = previous.observe_probe(info, runtime_owned, Some(service.restart_policy()));
        let generation = status.ready_generation;
        (ServiceEvidence::from_status(&status), generation)
    }
}
