//! Shared lower Service endpoint recovery, following the ref retry budget.
#[cfg(any(test, feature = "test-support"))]
use super::ports::ServiceTransitionLease;
use super::{CoreLifecycleWorkflow, status::RunType};
use crate::client::reconciler::plan::Trigger;
use chimera_ipc::api::status::CoreState;

impl CoreLifecycleWorkflow {
    #[cfg(any(test, feature = "test-support"))]
    pub(super) async fn execute_fixture_service(
        &self,
        command: super::ServiceOperation,
        transition: &mut dyn ServiceTransitionLease,
    ) -> anyhow::Result<()> {
        use super::ServiceOperation;
        if matches!(
            command,
            ServiceOperation::Update | ServiceOperation::Uninstall
        ) {
            anyhow::ensure!(
                self.core_status().await?.run_type != RunType::Service,
                chimera_contracts::runtime_error::RuntimeError::ServiceHostsCore
            );
        }
        match command {
            ServiceOperation::Install => return transition.install_daemon().await,
            ServiceOperation::Start => transition.start_daemon().await?,
            ServiceOperation::Restart => transition.restart_daemon().await?,
            ServiceOperation::Update => transition.update_daemon().await?,
            ServiceOperation::Stop | ServiceOperation::Uninstall => {
                self.recovery.lock().suppress();
                return if matches!(command, ServiceOperation::Stop) {
                    transition.stop_daemon().await
                } else {
                    transition.uninstall_daemon().await
                };
            }
        }
        self.recovery.lock().rearm();
        Ok(())
    }

    async fn confirm_ready(
        &self,
        timeout: std::time::Duration,
        #[cfg(any(test, feature = "test-support"))]
        transition: &mut super::ports::FixtureTransition,
    ) -> anyhow::Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        if self.shared_core.is_none() {
            return transition
                .as_deref_mut()
                .ok_or_else(|| anyhow::anyhow!("missing fixture transition"))?
                .confirm_ready(timeout)
                .await;
        }
        let actor = self
            .service
            .service_client()
            .ok_or_else(|| anyhow::anyhow!("Service actor unavailable"))?;
        actor
            .wait_until_ready(timeout, false, |status| {
                crate::client::reconciler::service_observer::project_service_status(
                    self.service.as_ref(),
                    status,
                )
            })
            .await
    }

    pub(super) async fn after_service_stop(
        &self,
        operation_id: chimera_core_manager::OperationId,
        service_generation: Option<u64>,
        #[cfg(any(test, feature = "test-support"))]
        transition: &mut super::ports::FixtureTransition,
    ) -> anyhow::Result<()> {
        if let Some(core) = &self.shared_core {
            anyhow::ensure!(
                core.lock().await.daemon_not_running().await?,
                "Chimera Service did not prove it stopped"
            );
        } else {
            #[cfg(any(test, feature = "test-support"))]
            transition
                .as_deref_mut()
                .ok_or_else(|| anyhow::anyhow!("missing fixture transition"))?
                .confirm_stopped()
                .await?;
        }
        // The stopped daemon can no longer answer a status refresh. Leave
        // the released endpoint before checking run intent, even when idle.
        if let Some(generation) = service_generation {
            self.select_local_after_confirmed_service_release(Some(generation))
                .await?;
            self.mark_owner_proven(crate::actor_v2::endpoint::ExecutionHost::Local);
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
            "core did not recover to the local host after Service shutdown"
        );
        Ok(())
    }

    pub(super) async fn after_service_start(
        &self,
        operation_id: chimera_core_manager::OperationId,
        #[cfg(any(test, feature = "test-support"))]
        transition: &mut super::ports::FixtureTransition,
    ) -> anyhow::Result<()> {
        let app = &self.application.load().state;
        if !app.enable_service_mode {
            return Ok(());
        }

        self.confirm_ready(
            std::time::Duration::from_secs(8),
            #[cfg(any(test, feature = "test-support"))]
            transition,
        )
        .await?;
        let app = &self.application.load().state;
        if !app.enable_service_mode || self.progress.lock().stopped(app) {
            return Ok(());
        }
        // A prepared apply never switches hosts. Complete the handoff in
        // this serialized round, without starting a second daemon operation.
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
        let adopted =
            (local || self.recovery_incomplete()) && self.adopt_ready_service().await?.completed();
        let unconfirmed = if adopted {
            let receipt = self.active_runtime_receipt().await;
            if !matches!(&receipt, Ok(Some(_)))
                && let Some(ports) = &self.ports
            {
                ports.invalidate();
            }
            receipt?.is_none()
        } else {
            false
        };
        let before = self.core_status().await?;
        if unconfirmed
            || !matches!(before.state, CoreState::Running)
            || before.run_type != RunType::Service
        {
            self.reconcile_with_trigger(operation_id, Trigger::ServiceOperation)
                .await?;
        }

        self.confirm_ready(
            std::time::Duration::from_secs(5),
            #[cfg(any(test, feature = "test-support"))]
            transition,
        )
        .await?;
        let after = self.core_status().await?;
        anyhow::ensure!(
            matches!(after.state, CoreState::Running) && after.run_type == RunType::Service,
            "core did not reach the Chimera Service host"
        );
        self.mark_owner_proven(crate::actor_v2::endpoint::ExecutionHost::Service);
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
