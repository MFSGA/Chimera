//! Publishes the application's shared observations on the [`EventBus`], so
//! every frontend of every shell receives them: configuration status, core and
//! service status, proxy changes, the Clash stream and the core log status, and
//! changes to the frontend's key-value storage.
//!
//! The sources are the facade's own subscriptions and the shared storage, so a
//! shell only chooses where to run the returned futures. Which runtime spawns
//! them and which owner tracks them until shutdown is the shell's decision.

use std::{future::Future, pin::Pin, sync::Arc};

use chimera_contracts::logs::CoreLogStatusSummary;
use chimera_core::{
    clash::ws::{ClashWsPacket, ClashWsUpdate},
    client::{ChimeraClient, StateChanged, UiEventSink},
    storage,
    storage::{Storage, StorageNotification},
};
use chimera_rpc_protocol::{
    EventName,
    types::{CoreLogsChanged, CoreLogsSummaryChanged},
};
use chimera_runtime_values::{
    core_status::CoreStatusInfo,
    observation::{ConfigurationStatusSummary, CoreStatusSummary, ServiceStatusSummary},
    storage::StorageRevision,
};
use serde::Serialize;
use tokio::sync::broadcast::error::RecvError;

use crate::events::EventBus;

/// One forwarding loop. It ends when its source closes.
pub type Forwarder = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// The payload of `storage-value-changed-event`.
#[derive(Debug, Clone, Serialize)]
struct StorageValueChanged {
    pub key: String,
    /// The new JSON-encoded value, or `None` if the key was removed.
    pub value: Option<String>,
    pub revision: StorageRevision,
}

/// The payload of `storage-resync-event`: every storage value must be read again.
#[derive(Debug, Clone, Serialize)]
struct StorageResync {}

fn publish(events: &EventBus, name: EventName, payload: &impl Serialize) {
    match serde_json::to_value(payload) {
        Ok(payload) => events.publish(name.as_str(), payload),
        Err(error) => {
            tracing::warn!(%error, event = name.as_str(), "failed to serialize a shared event")
        }
    }
}

/// Subscribes to every shared source now and returns one forwarder per source.
///
/// Subscribing here closes the subscription gap before a forwarder first runs.
/// Existing watch coalescing and bounded broadcast lag semantics are unchanged.
/// `ui` receives the state-change hint a proxy change produces, like every other state hint.
pub fn forwarders(
    client: &ChimeraClient,
    storage: &Storage,
    events: &EventBus,
    ui: Arc<dyn UiEventSink>,
) -> Vec<Forwarder> {
    vec![
        Box::pin(configuration_status(client.clone(), events.clone())),
        Box::pin(core_status(client, events.clone())),
        Box::pin(proxy_changes(client, ui)),
        Box::pin(service_status(client, events.clone())),
        Box::pin(core_logs(client, events.clone())),
        Box::pin(clash_ws(client.clone(), events.clone())),
        Box::pin(storage_changes(storage, events.clone())),
        Box::pin(sync_status(client.clone(), events.clone())),
    ]
}

/// Publishes every full sync status. The status carries a revision, so a
/// delayed delivery cannot replace a newer value on the receiving side.
async fn sync_status(client: ChimeraClient, events: EventBus) {
    let mut status = client.subscribe_sync_status();
    loop {
        let current = status.borrow_and_update().clone();
        publish(&events, EventName::SyncStatusChanged, &current);
        if status.changed().await.is_err() {
            break;
        }
    }
}

async fn optional_change<T>(
    source: &mut Option<tokio::sync::watch::Receiver<T>>,
) -> Result<(), tokio::sync::watch::error::RecvError> {
    match source {
        Some(rx) => rx.changed().await,
        None => std::future::pending().await,
    }
}

fn configuration_status(
    client: ChimeraClient,
    events: EventBus,
) -> impl Future<Output = ()> + Send + use<> {
    let changes = client.subscribe_configuration_changes();
    async move {
        let Some((mut reconciler, mut effects, mut sources, mut refused, mut evictions)) = changes
        else {
            return;
        };
        loop {
            let changed = tokio::select! {
                result = reconciler.changed() => result,
                result = optional_change(&mut effects) => result,
                result = sources.changed() => result,
                result = refused.changed() => result,
                // A row stops offering a candidate the session dropped.
                result = optional_change(&mut evictions) => result,
            };
            if changed.is_err() {
                break;
            }
            // One read feeds both views, so they describe the same convergence.
            let Ok(status) = client.configuration_status_snapshot() else {
                tracing::warn!("configuration owners unavailable during forwarding");
                break;
            };
            publish(&events, EventName::ConfigurationStatusChanged, &status);
            publish(
                &events,
                EventName::ConfigurationStatusSummaryChanged,
                &ConfigurationStatusSummary::from(&status),
            );
        }
    }
}

fn core_status(
    client: &ChimeraClient,
    events: EventBus,
) -> impl Future<Output = ()> + Send + use<> {
    let core_events = client.subscribe_core_events();
    async move {
        let Some(mut core_events) = core_events else {
            return;
        };
        loop {
            match core_events.recv().await {
                Ok(status) => {
                    let status = CoreStatusInfo::from(status);
                    publish(&events, EventName::CoreStatusChanged, &status);
                    publish(
                        &events,
                        EventName::CoreStatusSummaryChanged,
                        &CoreStatusSummary::from(&status),
                    );
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            }
        }
    }
}

fn proxy_changes(
    client: &ChimeraClient,
    ui: Arc<dyn UiEventSink>,
) -> impl Future<Output = ()> + Send + use<> {
    let mut proxy_changes = client.subscribe_proxy_changes();
    async move {
        while proxy_changes.changed().await.is_ok() {
            ui.state_changed(StateChanged::Proxies);
        }
    }
}

fn service_status(
    client: &ChimeraClient,
    events: EventBus,
) -> impl Future<Output = ()> + Send + use<> {
    let mut service_events = client.subscribe_service_events();
    async move {
        // The desktop also announces the initial Service observation.
        service_events.mark_changed();
        while service_events.changed().await.is_ok() {
            let status = service_events.borrow_and_update().clone();
            publish(&events, EventName::ServiceStatusChanged, &status);
            publish(
                &events,
                EventName::ServiceStatusSummaryChanged,
                &ServiceStatusSummary::from(&status),
            );
        }
    }
}

fn core_logs(client: &ChimeraClient, events: EventBus) -> impl Future<Output = ()> + Send + use<> {
    let mut logs = client.subscribe_core_logs();
    async move {
        while logs.changed().await.is_ok() {
            let status = chimera_core::logs::query::safe_status(logs.borrow_and_update().clone());
            publish(
                &events,
                EventName::CoreLogsChanged,
                &CoreLogsChanged {
                    status: status.clone(),
                },
            );
            publish(
                &events,
                EventName::CoreLogsSummaryChanged,
                &CoreLogsSummaryChanged {
                    status: CoreLogStatusSummary::from(&status),
                },
            );
        }
    }
}

/// A receiver that fell behind is told the whole state again, as a reset.
fn clash_ws(client: ChimeraClient, events: EventBus) -> impl Future<Output = ()> + Send + use<> {
    let mut packets = client.subscribe_clash_ws();
    async move {
        loop {
            let packet = match packets.recv().await {
                Ok(packet) => packet,
                Err(RecvError::Lagged(_)) => match client.clash_ws_snapshot().await {
                    Ok(snapshot) => ClashWsPacket {
                        sequence: snapshot.sequence,
                        update: ClashWsUpdate::Reset(Box::new(snapshot)),
                    },
                    Err(error) => {
                        tracing::warn!(%error, "failed to resync Clash streams");
                        continue;
                    }
                },
                Err(RecvError::Closed) => break,
            };
            publish(&events, EventName::ClashWs, &packet);
        }
    }
}

fn storage_changes(storage: &Storage, events: EventBus) -> impl Future<Output = ()> + Send + use<> {
    storage::forward_storage_changes(
        storage.subscribe(),
        move |notification| match notification {
            StorageNotification::Changed(change) => publish(
                &events,
                EventName::StorageValueChanged,
                &StorageValueChanged {
                    key: change.key,
                    value: change
                        .value
                        .map(|value| String::from_utf8_lossy(&value).into_owned()),
                    revision: change.revision,
                },
            ),
            StorageNotification::Resync => {
                publish(&events, EventName::StorageResync, &StorageResync {})
            }
        },
    )
}

#[cfg(test)]
mod storage_tests {
    use super::*;
    use chimera_core::storage::WebStorage;

    #[tokio::test]
    async fn storage_subscribes_before_the_first_poll() {
        let dir = tempfile::tempdir().unwrap();
        let store = Storage::try_new(&dir.path().join("forward.redb")).unwrap();
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let forward = storage_changes(&store, bus);
        let revision = store.set_item("web:css", &"a{}").unwrap();
        tokio::select! {
            _ = forward => panic!("storage forwarder stopped"),
            result = tokio::time::timeout(std::time::Duration::from_secs(2), events.recv()) => {
                let (name, payload) = result.unwrap().unwrap();
                assert_eq!(name, EventName::StorageValueChanged.as_str());
                assert_eq!(payload, serde_json::json!({"key":"web:css","value":"\"a{}\"","revision":revision}));
            }
        }
    }
}
