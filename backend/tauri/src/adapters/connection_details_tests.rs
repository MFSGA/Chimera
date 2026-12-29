//! Chimera integration of the shared adapter with both window labels and
//! the client's real shutdown tracker. No webview or core process is started.
use std::{sync::Arc, time::Duration};

use chimera_core::clash::{connection_rates::ConnectionDetails, ws::ClashConnectionDetails};
use tokio::sync::{mpsc, watch};

use super::connection_details::{
    ConnectionDetailSubscriptions, DetailsSink, SubscriptionId, forward_details,
};
use crate::{
    client::tests::recording_client,
    consts::{LEGACY_WINDOW_LABEL, MAIN_WINDOW_LABEL},
};

struct Sink(mpsc::UnboundedSender<u64>);

impl DetailsSink for Sink {
    fn send(&self, frame: &Arc<ClashConnectionDetails>) -> bool {
        self.0.send(frame.sequence).is_ok()
    }
}

fn frame(sequence: u64) -> Arc<ClashConnectionDetails> {
    Arc::new(ClashConnectionDetails {
        sequence,
        connections: ConnectionDetails::new(
            Arc::new(clash_api::ConnectionsSnapshot {
                download_total: 0,
                upload_total: 0,
                connections: None,
                memory: None,
            }),
            Vec::new(),
        ),
    })
}

#[tokio::test]
async fn main_reload_keeps_legacy_live_and_client_shutdown_drops_its_receiver() {
    tokio::time::timeout(Duration::from_secs(5), async {
        let (client, _) = recording_client(false).await;
        let registry = ConnectionDetailSubscriptions::new();
        let (sender, initial) = watch::channel(Some(frame(1)));
        let subscribe = |label: &str| {
            let (id, cancel) = registry.register(&client.shutdown_child_token(), label.into());
            let (sink, received) = mpsc::unbounded_channel();
            tokio::spawn(
                client
                    .track_until_shutdown(&cancel, forward_details(sender.subscribe(), Sink(sink))),
            );
            (id, received)
        };
        let (main_id, mut main) = subscribe(MAIN_WINDOW_LABEL);
        let (legacy_id, mut legacy) = subscribe(LEGACY_WINDOW_LABEL);
        drop(initial);
        assert_ne!(main_id, legacy_id);
        let wire = serde_json::to_value(legacy_id).unwrap();
        assert!(wire.is_u64());
        let decoded: SubscriptionId = serde_json::from_value(wire).unwrap();
        assert!(registry.unsubscribe(decoded, MAIN_WINDOW_LABEL).is_err());
        assert_eq!(main.recv().await, Some(1));
        assert_eq!(legacy.recv().await, Some(1));

        registry.cancel_for_webview(MAIN_WINDOW_LABEL);
        assert_eq!(main.recv().await, None);
        registry.unsubscribe(main_id, MAIN_WINDOW_LABEL).unwrap();
        sender.send_replace(Some(frame(2)));
        assert_eq!(legacy.recv().await, Some(2));
        assert_eq!(sender.receiver_count(), 1);

        client.request_shutdown();
        client.tasks().wait().await;
        assert_eq!(sender.receiver_count(), 0);
        assert_eq!(
            legacy.try_recv(),
            Err(mpsc::error::TryRecvError::Disconnected)
        );
    })
    .await
    .expect("both webview tasks must drain without a further sample");
}

#[tokio::test]
async fn closed_sink_or_pre_cancelled_subscription_needs_no_next_frame() {
    tokio::time::timeout(Duration::from_secs(5), async {
        let (client, _) = recording_client(false).await;
        let (sender, receiver) = watch::channel(Some(frame(3)));
        let (sink, closed) = mpsc::unbounded_channel();
        drop(closed);
        forward_details(receiver, Sink(sink)).await;
        assert_eq!(sender.receiver_count(), 0);

        let cancel = client.shutdown_child_token();
        let (sink, mut messages) = mpsc::unbounded_channel();
        let tracked =
            client.track_until_shutdown(&cancel, forward_details(sender.subscribe(), Sink(sink)));
        cancel.cancel();
        tracked.await;
        assert_eq!(messages.recv().await, None);
        assert_eq!(sender.receiver_count(), 0);
        client.request_shutdown();
        client.tasks().wait().await;
    })
    .await
    .expect("a closed or cancelled consumer must release the cached frame");
}
