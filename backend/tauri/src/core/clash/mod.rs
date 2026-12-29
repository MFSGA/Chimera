use backon::ExponentialBuilder;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::Runtime;
use tauri_specta::Event;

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

/// Subscribe the Legacy UI before resolve_setup activates the shared streams.
pub(crate) fn register_legacy_connections<R: Runtime>(
    app_handle: tauri::AppHandle<R>,
    client: &chimera_core::client::ChimeraClient,
) {
    let mut connections = client.subscribe_clash_connections();
    let shutdown = client.shutdown_child_token();
    tauri::async_runtime::spawn(client.track_until_shutdown(&shutdown, async move {
        while let Ok(event) = connections.recv().await {
            if let Err(error) = ClashConnectionsEvent(event).emit(&app_handle) {
                tracing::debug!(%error, "failed to emit Clash connections event");
            }
        }
    }));
}
