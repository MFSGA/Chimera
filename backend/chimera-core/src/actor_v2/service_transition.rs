//! Admission to the single shared Service transition lock, with explicit
//! desktop readiness observations. ServiceActor owns production restart policy.
#[cfg(any(test, feature = "test-support"))]
use super::service_policy::{ServiceRestartDecision, service_restart_decision};
#[cfg(any(test, feature = "test-support"))]
use super::{service_command_port::ServiceCommandPort, service_process::ServiceCommand};
#[cfg(any(test, feature = "test-support"))]
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::{future::Future, pin::Pin, sync::Arc, time::Duration};
#[cfg(any(test, feature = "test-support"))]
const SERVICE_RESTART_BUDGET: u8 = 3;

#[derive(Clone, Copy)]
pub struct ServiceTransitionHooks {
    pub wait_until_ready: fn(Duration) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>,
    pub mark_disconnected: fn(),
}

#[cfg(any(test, feature = "test-support"))]
pub struct FixtureTransition {
    _guard: tokio::sync::MutexGuard<'static, ()>,
    service_commands: Arc<dyn ServiceCommandPort>,
    hooks: ServiceTransitionHooks,
    #[cfg(any(test, feature = "test-support"))]
    legacy_restart: Option<(Arc<AtomicU8>, Arc<AtomicBool>)>,
}

#[cfg(any(test, feature = "test-support"))]
impl FixtureTransition {
    pub async fn begin(
        lock: &'static tokio::sync::Mutex<()>,
        service_commands: Arc<dyn ServiceCommandPort>,
        hooks: ServiceTransitionHooks,
        nonblocking: bool,
        is_uncertain: impl Fn() -> bool,
    ) -> anyhow::Result<Self> {
        let guard = if nonblocking {
            let guard = lock
                .try_lock()
                .map_err(|_| anyhow::anyhow!("another Service host transition is in progress"))?;
            if service_commands.has_outstanding() && !service_commands.try_reap_finished().await {
                anyhow::bail!(
                    "a previous elevated Service command is still running or awaiting recovery"
                );
            }
            guard
        } else {
            let guard = lock.lock().await;
            if !service_commands.command_settled().await {
                anyhow::bail!("a previous elevated Service command is still running");
            }
            guard
        };
        if is_uncertain() {
            anyhow::bail!(
                "previous lower core-host mutation has an uncertain outcome; restart the application before further mutations"
            );
        }
        Ok(Self {
            _guard: guard,
            service_commands,
            hooks,
            #[cfg(any(test, feature = "test-support"))]
            legacy_restart: None,
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn with_fixture_restart_policy(
        mut self,
        attempts: Arc<AtomicU8>,
        exhausted: Arc<AtomicBool>,
    ) -> Self {
        self.legacy_restart = Some((attempts, exhausted));
        self
    }
}
#[cfg(any(test, feature = "test-support"))]
impl FixtureTransition {
    #[cfg(any(test, feature = "test-support"))]
    fn rearm_restart_policy(&self) {
        if let Some((attempts, exhausted)) = &self.legacy_restart {
            attempts.store(0, Ordering::Release);
            exhausted.store(false, Ordering::Release);
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn report_endpoint_down(&mut self) -> anyhow::Result<()> {
        let Some((restart_attempts, restart_exhausted)) = &self.legacy_restart else {
            anyhow::bail!("legacy restart policy requires an isolated fixture");
        };
        if restart_exhausted.load(Ordering::Acquire) {
            return Ok(());
        }

        let info = match tokio::time::timeout(Duration::from_secs(5), self.service_commands.probe())
            .await
        {
            Ok(Ok(info)) => info,
            Ok(Err(error)) => {
                tracing::warn!(%error, "service endpoint-down probe failed; not restarting blindly");
                return Ok(());
            }
            Err(_) => {
                tracing::warn!("service endpoint-down probe timed out; not restarting blindly");
                return Ok(());
            }
        };
        if info.status != chimera_ipc::types::ServiceStatus::Stopped {
            return Ok(());
        }

        let attempts = restart_attempts.load(Ordering::Acquire);
        match service_restart_decision(
            info.status,
            attempts,
            restart_exhausted.load(Ordering::Acquire),
            SERVICE_RESTART_BUDGET,
        ) {
            ServiceRestartDecision::Ignore => return Ok(()),
            ServiceRestartDecision::Exhaust => {
                restart_exhausted.store(true, Ordering::Release);
                return Ok(());
            }
            ServiceRestartDecision::Restart { next_attempt } => {
                restart_attempts.store(next_attempt, Ordering::Release);
            }
        }

        if let Err(error) = self.service_commands.command(ServiceCommand::Start).await {
            tracing::warn!(%error, "service auto-restart failed");
        }
        Ok(())
    }

    pub async fn install_daemon(&mut self) -> anyhow::Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        self.rearm_restart_policy();
        self.service_commands
            .command(ServiceCommand::Install)
            .await
            .map_err(Into::into)
    }

    pub async fn uninstall_daemon(&mut self) -> anyhow::Result<()> {
        self.service_commands.uninstall().await
    }

    pub async fn update_daemon(&mut self) -> anyhow::Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        self.rearm_restart_policy();
        self.service_commands
            .command(ServiceCommand::Update)
            .await
            .map_err(Into::into)
    }

    pub async fn start_daemon(&mut self) -> anyhow::Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        self.rearm_restart_policy();
        self.service_commands
            .command(ServiceCommand::Start)
            .await
            .map_err(Into::into)
    }

    pub async fn restart_daemon(&mut self) -> anyhow::Result<()> {
        #[cfg(any(test, feature = "test-support"))]
        self.rearm_restart_policy();
        self.service_commands
            .command(ServiceCommand::Restart)
            .await
            .map_err(Into::into)
    }

    pub async fn stop_daemon(&mut self) -> anyhow::Result<()> {
        self.service_commands
            .command(ServiceCommand::Stop)
            .await
            .map_err(Into::into)
    }

    pub async fn confirm_ready(&mut self, timeout: Duration) -> anyhow::Result<()> {
        (self.hooks.wait_until_ready)(timeout).await?;
        Ok(())
    }

    pub async fn confirm_stopped(&mut self) -> anyhow::Result<()> {
        if !self.service_commands.daemon_not_running().await {
            anyhow::bail!("Chimera Service did not prove it stopped");
        }
        (self.hooks.mark_disconnected)();
        Ok(())
    }
}

/// The host gate lives through readiness and post-command reconciliation.
/// The shared CoreFacade alone owns pending actions, including cancelled calls.
pub struct ServiceTransition {
    _guard: tokio::sync::MutexGuard<'static, ()>,
    core: Arc<tokio::sync::Mutex<super::facade::CoreFacade>>,
    hooks: ServiceTransitionHooks,
}

impl ServiceTransition {
    pub fn new(
        guard: tokio::sync::MutexGuard<'static, ()>,
        core: Arc<tokio::sync::Mutex<super::facade::CoreFacade>>,
        hooks: ServiceTransitionHooks,
    ) -> Self {
        Self {
            _guard: guard,
            core,
            hooks,
        }
    }
}

#[async_trait::async_trait]
impl crate::client::core_lifecycle::ports::ServiceTransitionLease for ServiceTransition {
    async fn install_daemon(&mut self) -> anyhow::Result<()> {
        Ok(self.core.lock().await.install_service().await?)
    }
    async fn uninstall_daemon(&mut self) -> anyhow::Result<()> {
        Ok(self.core.lock().await.uninstall_service().await?)
    }
    async fn update_daemon(&mut self) -> anyhow::Result<()> {
        Ok(self.core.lock().await.update_service().await?)
    }
    async fn start_daemon(&mut self) -> anyhow::Result<()> {
        Ok(self.core.lock().await.start_service().await?)
    }
    async fn stop_daemon(&mut self) -> anyhow::Result<()> {
        Ok(self.core.lock().await.stop_service().await?)
    }
    async fn restart_daemon(&mut self) -> anyhow::Result<()> {
        let mut core = self.core.lock().await;
        core.stop_service().await?;
        Ok(core.start_service().await?)
    }

    async fn confirm_ready(&mut self, timeout: Duration) -> anyhow::Result<()> {
        (self.hooks.wait_until_ready)(timeout).await
    }

    async fn confirm_stopped(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.core.lock().await.daemon_not_running().await?,
            "Chimera Service did not prove it stopped"
        );
        (self.hooks.mark_disconnected)();
        Ok(())
    }
}
