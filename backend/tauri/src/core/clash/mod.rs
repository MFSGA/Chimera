use backon::ExponentialBuilder;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{Manager, Runtime};
use tauri_specta::Event;

use crate::utils::task::spawn_tracked_on_tauri_runtime;

pub mod api;
pub mod core;
pub mod proxies;
pub(crate) mod transaction;
pub mod ws;

pub static CLASH_API_DEFAULT_BACKOFF_STRATEGY: Lazy<ExponentialBuilder> = Lazy::new(|| {
    ExponentialBuilder::default()
        .with_min_delay(std::time::Duration::from_millis(50))
        .with_max_delay(std::time::Duration::from_secs(5))
        .with_max_times(5)
});

#[derive(Serialize, Deserialize, Debug, Clone, Type, Event)]
pub struct ClashConnectionsEvent(pub chimera_core::clash::ws::ClashConnectionsConnectorEvent);

/// Only status metadata is broadcast; preview bodies are page-local RPC reads.
#[derive(Serialize, Deserialize, Debug, Clone, Type, Event)]
pub struct CoreLogsChangedEvent(pub chimera_contracts::logs::CoreLogStatus);

pub async fn restart_ws_connector<R: Runtime>(manager: &impl Manager<R>) -> anyhow::Result<()> {
    let client = manager
        .try_state::<crate::client::ChimeraClient>()
        .ok_or_else(|| anyhow::anyhow!("ChimeraClient is not managed"))?
        .inner()
        .clone();
    client.start_clash_streams().await
}

pub fn setup<R: Runtime, M: Manager<R>>(manager: &M) -> anyhow::Result<()> {
    let client = manager
        .state::<crate::client::ChimeraClient>()
        .inner()
        .clone();
    let owners = manager
        .state::<crate::setup::StartupOwners>()
        .inner()
        .clone();
    let shutdown = owners.shutdown.child_token();
    let tasks = owners.tasks.clone();
    // Shared invalidation runs in chimera_rpc::forward::proxy_changes.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let mut proxy_changes = client.subscribe_proxy_changes();
        let proxy_shutdown = shutdown.clone();
        spawn_tracked_on_tauri_runtime(&tasks, async move {
            loop {
                let changed = tokio::select! {
                    _ = proxy_shutdown.cancelled() => break,
                    changed = proxy_changes.changed() => changed,
                };
                if changed.is_err() {
                    break;
                }
                if let Some(app_handle) = crate::core::handle::Handle::app_handle() {
                    if let Err(error) = crate::core::tray::Tray::request(
                        &app_handle,
                        crate::core::tray::TrayWork::PROXIES,
                    ) {
                        tracing::debug!(%error, "failed to schedule tray proxy refresh");
                    }
                }
            }
        });
    }
    if let Err(error) = client.start_traffic(client.streams().subscribe_connection_frames()) {
        tracing::error!(%error, "failed to start optional traffic recording");
    }
    let app_handle = manager.app_handle().clone();
    // Only the additional legacy connection event stays on this adapter.
    let stream_shutdown = shutdown;
    let mut connections = client.subscribe_clash_connections();
    spawn_tracked_on_tauri_runtime(&tasks, async move {
        if stream_shutdown.is_cancelled() {
            return;
        }
        if let Err(error) = client.start_clash_streams().await {
            tracing::error!(%error, "Clash streams actor failed to start");
        }
        drop(client);
        if stream_shutdown.is_cancelled() {
            return;
        }

        loop {
            let event = tokio::select! {
                _ = stream_shutdown.cancelled() => break,
                event = connections.recv() => event,
            };
            let Ok(event) = event else {
                break;
            };
            if let Err(error) = ClashConnectionsEvent(event).emit(&app_handle) {
                tracing::debug!(%error, "failed to emit Clash connections event");
            }
        }
    });
    Ok(())
}
