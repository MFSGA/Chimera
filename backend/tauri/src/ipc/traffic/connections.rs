//! The desktop-only `traffic.connections` commands. The shared ones are in
//! `chimera_rpc::commands::traffic::connections`.

use crate::{
    adapters::connection_details::{ConnectionDetailSubscriptions, DetailsSink, SubscriptionId},
    client::ChimeraClient,
    ipc::{IpcError, Result},
};

// Subscription control uses the desktop transport. Frames use a native Channel.
// HTTP consumers use the dedicated SSE adapter instead of a webview channel.
#[tauri::command]
#[specta::specta]
pub async fn subscribe_clash_connection_details(
    window: tauri::Window,
    client: tauri::State<'_, ChimeraClient>,
    subscriptions: tauri::State<
        '_,
        crate::adapters::connection_details::ConnectionDetailSubscriptions,
    >,
    on_frame: tauri::ipc::Channel<std::sync::Arc<chimera_core::clash::ws::ClashConnectionDetails>>,
) -> Result<crate::adapters::connection_details::SubscriptionId> {
    subscribe_for_webview(&client, &subscriptions, window.label(), on_frame).await
}

// A reload can race the actor reply. Reserve the page's slot before the
// first await and release it on an actor error or a dropped command future.
struct PendingSubscription<'a> {
    subscriptions: &'a ConnectionDetailSubscriptions,
    webview: &'a str,
    id: Option<SubscriptionId>,
}

impl Drop for PendingSubscription<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            let _ = self.subscriptions.unsubscribe(id, self.webview);
        }
    }
}

async fn subscribe_for_webview(
    client: &ChimeraClient,
    subscriptions: &ConnectionDetailSubscriptions,
    webview: &str,
    on_frame: impl DetailsSink,
) -> Result<SubscriptionId> {
    let parent = client.shutdown_child_token();
    let (id, cancel) = subscriptions.register(&parent, webview.to_string());
    let mut pending = PendingSubscription {
        subscriptions,
        webview,
        id: Some(id),
    };
    let receiver = tokio::select! {
        biased;
        () = cancel.cancelled() => {
            return Err(IpcError::Custom("connection detail subscription cancelled".into()));
        }
        result = client.subscribe_clash_connection_details() => result?,
    };
    tokio::spawn(client.track_until_shutdown(
        &cancel,
        crate::adapters::connection_details::forward_details(receiver, on_frame),
    ));
    pending.id = None;
    Ok(id)
}

#[tauri::command]
#[specta::specta]
pub fn unsubscribe_clash_connection_details(
    window: tauri::Window,
    subscriptions: tauri::State<
        '_,
        crate::adapters::connection_details::ConnectionDetailSubscriptions,
    >,
    id: crate::adapters::connection_details::SubscriptionId,
) -> Result {
    subscriptions.unsubscribe(id, window.label())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        client::tests::recording_client,
        consts::{LEGACY_WINDOW_LABEL, MAIN_WINDOW_LABEL},
    };

    #[tokio::test(flavor = "current_thread")]
    async fn reload_while_waiting_for_the_stream_does_not_revive_the_old_page() {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            let (client, _) = recording_client(false).await;
            let subscriptions = ConnectionDetailSubscriptions::new();
            for label in [MAIN_WINDOW_LABEL, LEGACY_WINDOW_LABEL] {
                let pending = subscribe_for_webview(
                    &client,
                    &subscriptions,
                    label,
                    tauri::ipc::Channel::new(|_| Ok(())),
                );
                tokio::pin!(pending);
                // The same-thread actor cannot answer until we yield.
                assert!(futures::poll!(&mut pending).is_pending());
                subscriptions.cancel_for_webview(label);
                let result = pending.await;
                assert!(result.is_err(), "reloaded {label} received {result:?}");

                let fresh = subscribe_for_webview(
                    &client,
                    &subscriptions,
                    label,
                    tauri::ipc::Channel::new(|_| Ok(())),
                )
                .await
                .unwrap();
                subscriptions.unsubscribe(fresh, label).unwrap();
            }
            client.request_shutdown();
            client.tasks().wait().await;
        })
        .await
        .expect("reload, resubscribe and teardown must not wait for traffic");
    }

    #[tokio::test(flavor = "current_thread")]
    async fn dropped_or_shutdown_pending_command_releases_its_slot() {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            let (client, _) = recording_client(false).await;
            for shutdown in [false, true] {
                let subscriptions = ConnectionDetailSubscriptions::new();
                let id: SubscriptionId = serde_json::from_str("0").unwrap();
                let mut pending = Box::pin(subscribe_for_webview(
                    &client,
                    &subscriptions,
                    MAIN_WINDOW_LABEL,
                    tauri::ipc::Channel::new(|_| Ok(())),
                ));
                assert!(futures::poll!(&mut pending).is_pending());
                // A foreign owner can only release a missing id.
                assert!(subscriptions.unsubscribe(id, LEGACY_WINDOW_LABEL).is_err());
                if shutdown {
                    client.request_shutdown();
                    assert!(matches!(pending.await, Err(IpcError::Custom(_))));
                } else {
                    drop(pending);
                }
                subscriptions.unsubscribe(id, LEGACY_WINDOW_LABEL).unwrap();
            }
            client.tasks().wait().await;
        })
        .await
        .expect("pending registration must not keep the actor alive");
    }
}
