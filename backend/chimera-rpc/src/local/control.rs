//! Local-socket actor, route binding, and `LocalSocketControl` implementation.

use std::{path::PathBuf, sync::Arc, time::Duration};

use anyhow::Result;
use chimera_config::application::LocalSocketAccessConfig;
use chimera_core::client::local_socket::{
    Error, LocalSocketControl, LocalSocketFault, LocalSocketStatus,
};
use chimera_rpc_protocol::{ServerInfo, ShellCapability};
use chimera_single_instance::endpoint::{Endpoint, EndpointListener};
use ractor::{Actor, ActorProcessingErr, ActorRef, RpcReplyPort, rpc::CallResult};
use tokio_util::sync::CancellationToken;

use super::{
    ENDPOINT_NAMESPACE,
    server::{ConnectionLimits, LocalServer},
};
use crate::registry::{CommandHandlers, RpcDependencies, SetupError, UnifiedRpc};

const DRAIN_TIMEOUT: Duration = Duration::from_secs(2);
const STOP_JOIN_TIMEOUT: Duration = Duration::from_secs(3);

/// Infrastructure is assembled by the composition root, never by an enable command.
pub trait LocalRoutes: Send + Sync + 'static {
    fn build(&self) -> Result<UnifiedRpc>;
}
impl<F: Fn() -> Result<UnifiedRpc> + Send + Sync + 'static> LocalRoutes for F {
    fn build(&self) -> Result<UnifiedRpc> {
        self()
    }
}

/// Filled once by the composition root after the application facade exists.
/// A weak dependency graph avoids an idle local-socket actor retaining its own client.
struct InstalledLocalRoutes {
    dependencies: std::sync::Weak<RpcDependencies>,
    server: ServerInfo,
    provided: Vec<ShellCapability>,
    transport_policy: chimera_rpc_protocol::permission::HostTransportPolicy,
    commands: CommandHandlers,
}

#[derive(Default)]
pub struct RpcLocalRoutes(std::sync::OnceLock<InstalledLocalRoutes>);

impl RpcLocalRoutes {
    pub fn install(&self, rpc: &UnifiedRpc) -> Result<(), SetupError> {
        self.0
            .set(InstalledLocalRoutes {
                dependencies: Arc::downgrade(&rpc.dependencies),
                server: rpc.server.clone(),
                provided: rpc.provided.clone(),
                transport_policy: rpc.transport_policy,
                commands: rpc.commands.clone(),
            })
            .map_err(|_| SetupError::InstallRoutes)
    }
}

impl LocalRoutes for RpcLocalRoutes {
    fn build(&self) -> Result<UnifiedRpc> {
        let installed = self
            .0
            .get()
            .ok_or_else(|| anyhow::anyhow!("local RPC routes not installed"))?;
        Ok(UnifiedRpc {
            dependencies: installed
                .dependencies
                .upgrade()
                .ok_or_else(|| anyhow::anyhow!("application has shut down"))?,
            server: installed.server.clone(),
            provided: installed.provided.clone(),
            transport_policy: installed.transport_policy,
            commands: installed.commands.clone(),
        })
    }
}

pub struct LocalSocketArgs {
    pub data_directory: PathBuf,
    pub endpoint_override: Option<PathBuf>,
    pub routes: Arc<dyn LocalRoutes>,
}

pub enum Message {
    Configure {
        config: LocalSocketAccessConfig,
        reply: RpcReplyPort<LocalSocketStatus>,
    },
    Status(RpcReplyPort<LocalSocketStatus>),
    Stopped(u64),
}

struct Running {
    generation: u64,
    endpoint: String,
    cancellation: CancellationToken,
    task: tokio::task::JoinHandle<()>,
}

/// Waits for a stopped listener's task to finish, and aborts it past [`STOP_JOIN_TIMEOUT`].
async fn join_stopped(mut task: tokio::task::JoinHandle<()>) {
    match tokio::time::timeout(STOP_JOIN_TIMEOUT, &mut task).await {
        Ok(result) => chimera_owner_support::blocking::join(result),
        Err(_) => {
            task.abort();
            if let Err(error) = task.await
                && error.is_panic()
            {
                std::panic::resume_unwind(error.into_panic());
            }
        }
    }
}

pub struct LocalSocketActor;
pub struct LocalSocketState {
    data_directory: PathBuf,
    endpoint_override: Option<PathBuf>,
    routes: Arc<dyn LocalRoutes>,
    running: Option<Running>,
    /// Listeners that no longer admit connections but still flush their in-flight replies.
    draining: Vec<tokio::task::JoinHandle<()>>,
    fault: Option<LocalSocketFault>,
    generation: u64,
}

impl LocalSocketState {
    fn status(&self) -> LocalSocketStatus {
        LocalSocketStatus {
            enabled: self.running.is_some(),
            endpoint: self.running.as_ref().map(|r| r.endpoint.clone()),
            fault: self.fault,
        }
    }

    async fn start(&mut self, myself: ActorRef<Message>) {
        let directory = self.data_directory.clone();
        let override_path = self.endpoint_override.clone();
        let endpoint = match chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || {
                Endpoint::discover(ENDPOINT_NAMESPACE, &directory, override_path.as_deref())
            })
            .await,
        ) {
            Ok(endpoint) => endpoint,
            Err(error) => {
                tracing::warn!(%error, "the local RPC endpoint could not be discovered");
                self.fault = Some(LocalSocketFault::BindFailed);
                return;
            }
        };
        let listener = match EndpointListener::bind(&endpoint).await {
            Ok(listener) => listener,
            Err(error) => {
                tracing::warn!(%error, "the local RPC listener could not bind");
                self.fault = Some(LocalSocketFault::BindFailed);
                return;
            }
        };
        let rpc = match self.routes.build() {
            Ok(rpc) => rpc,
            Err(error) => {
                tracing::warn!(%error, "the local RPC routes could not be prepared");
                self.fault = Some(LocalSocketFault::BindFailed);
                return;
            }
        };
        self.generation += 1;
        let generation = self.generation;
        let endpoint_path = endpoint.path().to_string_lossy().into_owned();
        let cancellation = CancellationToken::new();
        let shutdown = cancellation.clone();
        let task = tokio::spawn(async move {
            if let Err(error) = LocalServer::new(rpc, ConnectionLimits::default())
                .serve_with_drain(listener, shutdown, DRAIN_TIMEOUT)
                .await
            {
                tracing::error!(%error, "local RPC listener stopped");
            }
            let _ = myself.cast(Message::Stopped(generation));
        });
        self.fault = None;
        self.running = Some(Running {
            generation,
            endpoint: endpoint_path,
            cancellation,
            task,
        });
    }

    async fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            running.cancellation.cancel();
            join_stopped(running.task).await;
        }
    }

    /// Stops admission and releases the endpoint without waiting for in-flight calls.
    ///
    /// A call may itself be the request that disables the listener, such as
    /// `set_remote_access` sent over this socket. Waiting for its reply to flush would then wait
    /// for the very answer this owner has not yet given, so the drain finishes in the background
    /// and is awaited before the next start and at shutdown.
    async fn release(&mut self) {
        self.reap_finished().await;
        if let Some(running) = self.running.take() {
            running.cancellation.cancel();
            self.draining.push(running.task);
        }
    }

    async fn reap_finished(&mut self) {
        let (finished, pending) = std::mem::take(&mut self.draining)
            .into_iter()
            .partition(|task| task.is_finished());
        self.draining = pending;
        for task in finished {
            join_stopped(task).await;
        }
    }

    async fn finish_draining(&mut self) {
        for task in std::mem::take(&mut self.draining) {
            join_stopped(task).await;
        }
    }
}

impl Actor for LocalSocketActor {
    type Msg = Message;
    type State = LocalSocketState;
    type Arguments = LocalSocketArgs;

    async fn pre_start(
        &self,
        _: ActorRef<Message>,
        args: LocalSocketArgs,
    ) -> Result<Self::State, ActorProcessingErr> {
        Ok(LocalSocketState {
            data_directory: args.data_directory,
            endpoint_override: args.endpoint_override,
            routes: args.routes,
            running: None,
            draining: Vec::new(),
            fault: None,
            generation: 0,
        })
    }

    async fn handle(
        &self,
        myself: ActorRef<Message>,
        message: Message,
        state: &mut Self::State,
    ) -> Result<(), ActorProcessingErr> {
        match message {
            Message::Status(reply) => {
                let _ = reply.send(state.status());
            }
            Message::Stopped(generation) => {
                if state
                    .running
                    .as_ref()
                    .is_some_and(|r| r.generation == generation)
                {
                    state.stop().await;
                }
            }
            Message::Configure { config, reply } => {
                if !config.enabled {
                    state.release().await;
                    state.fault = None;
                } else if state.running.is_some() {
                    state.fault = None;
                } else {
                    state.finish_draining().await;
                    state.start(myself).await;
                }
                let _ = reply.send(state.status());
            }
        }
        Ok(())
    }

    async fn post_stop(
        &self,
        _: ActorRef<Message>,
        state: &mut Self::State,
    ) -> Result<(), ActorProcessingErr> {
        state.stop().await;
        state.finish_draining().await;
        Ok(())
    }
}

#[derive(Clone)]
pub struct LocalSocketClient(Arc<LocalSocketClientInner>);
struct LocalSocketClientInner {
    actor: ActorRef<Message>,
    task: tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl LocalSocketClient {
    pub async fn spawn(
        data_directory: PathBuf,
        endpoint_override: Option<PathBuf>,
        routes: Arc<dyn LocalRoutes>,
    ) -> std::result::Result<Self, Error> {
        let (actor, task) = Actor::spawn(
            None,
            LocalSocketActor,
            LocalSocketArgs {
                data_directory,
                endpoint_override,
                routes,
            },
        )
        .await
        .map_err(|source| Error::SpawnActor { source })?;
        let task = tokio::spawn(async move { chimera_owner_support::blocking::join(task.await) });
        Ok(Self(Arc::new(LocalSocketClientInner {
            actor,
            task: tokio::sync::Mutex::new(Some(task)),
        })))
    }

    async fn ask<T>(&self, make: impl FnOnce(RpcReplyPort<T>) -> Message) -> Result<T>
    where
        T: Send + 'static,
    {
        match self.0.actor.call(make, None).await? {
            CallResult::Success(result) => Ok(result),
            _ => anyhow::bail!(
                "local socket response unavailable; inspect its status before retrying"
            ),
        }
    }

    pub async fn configure(&self, config: &LocalSocketAccessConfig) -> Result<LocalSocketStatus> {
        let config = config.clone();
        self.ask(|reply| Message::Configure { config, reply }).await
    }

    pub async fn status(&self) -> Result<LocalSocketStatus> {
        self.ask(Message::Status).await
    }

    pub async fn shutdown(&self) -> Result<()> {
        self.configure(&LocalSocketAccessConfig::default()).await?;
        self.0.actor.get_cell().drain_and_wait(None).await?;
        if let Some(task) = self.0.task.lock().await.take() {
            chimera_owner_support::blocking::join(task.await);
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl LocalSocketControl for LocalSocketClient {
    async fn status(&self) -> Result<LocalSocketStatus> {
        Self::status(self).await
    }

    async fn configure(&self, config: &LocalSocketAccessConfig) -> Result<LocalSocketStatus> {
        Self::configure(self, config).await
    }

    async fn shutdown(&self) -> Result<()> {
        Self::shutdown(self).await
    }
}

impl Drop for LocalSocketClientInner {
    fn drop(&mut self) {
        self.actor.stop(None);
    }
}

#[cfg(test)]
#[path = "control_tests.rs"]
mod tests;
