//! Opt-in same-user desktop RPC. No network listener.
use crate::client::ChimeraClient;
use chimera_config::application::LocalSocketAccessConfig;
use chimera_rpc::{
    events::EventBus,
    local::control::{LocalSocketClient, RpcLocalRoutes},
};
use chimera_rpc_protocol::EventName;
use std::sync::Arc;

pub(super) async fn start(
    client: &ChimeraClient,
    paths: &chimera_paths::PathResolver,
    events: EventBus,
) -> anyhow::Result<LocalSocketClient> {
    let routes = Arc::new(RpcLocalRoutes::default());
    routes.install(client.rpc()?)?;
    let socket = LocalSocketClient::spawn(
        paths.app_data_dir().as_std_path().to_owned(),
        None,
        routes,
        events,
    )
    .await?;
    let status = socket
        .configure(&LocalSocketAccessConfig { enabled: true })
        .await?;
    if status.fault.is_some() || status.endpoint.is_none() {
        socket.shutdown().await?;
        anyhow::bail!("local RPC listener failed to bind: {:?}", status.fault);
    }
    Ok(socket)
}

pub(super) async fn observe_service(
    mut updates: tokio::sync::watch::Receiver<
        chimera_core::actor_v2::service_router::ServiceHostStatus,
    >,
    events: EventBus,
    shutdown: tokio_util::sync::CancellationToken,
) {
    loop {
        let status = updates.borrow_and_update().clone();
        if let Err(error) = events.publish_serialized(EventName::ServiceStatusChanged, &status) {
            tracing::warn!(%error, "local RPC service status publication failed");
        }
        tokio::select! {
            biased;
            () = shutdown.cancelled() => break,
            result = updates.changed() => if result.is_err() { break; },
        }
    }
}
