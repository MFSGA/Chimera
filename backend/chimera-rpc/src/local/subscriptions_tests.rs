//! Recovery and delivery tests independent of a desktop host or HTTP service.
use super::*;
use chimera_rpc_protocol::ResponseVisibility;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const EVENT: EventName = EventName::CoreStatusChanged;

struct Source {
    bus: broadcast::Sender<(&'static str, Value)>,
    reads: AtomicUsize,
    publish_during_reads: usize,
    details: watch::Sender<Option<Arc<ClashConnectionDetails>>>,
}

impl Source {
    fn new(publish_during_reads: usize) -> (Arc<Self>, Events) {
        let (bus, receiver) = broadcast::channel(2);
        let (details, _) = watch::channel(None);
        (
            Arc::new(Self {
                bus,
                reads: AtomicUsize::new(0),
                publish_during_reads,
                details,
            }),
            receiver,
        )
    }
}

#[async_trait::async_trait]
impl SubscriptionSource for Source {
    async fn snapshot(&self, event: EventName, _: ResponseVisibility) -> Result<Value, RpcError> {
        let read = self.reads.fetch_add(1, Ordering::SeqCst) + 1;
        if read <= self.publish_during_reads {
            let _ = self
                .bus
                .send((event.as_str(), json!({"revision": read + 1})));
        }
        Ok(json!({"revision": read}))
    }

    async fn details(&self, _: ResponseVisibility) -> Result<Details, RpcError> {
        Ok(self.details.subscribe())
    }
}

#[tokio::test]
async fn snapshot_retries_observations_published_during_the_read() {
    let (source, mut receiver) = Source::new(1);
    let value = snapshot(
        source.as_ref(),
        EVENT,
        &mut receiver,
        ResponseVisibility::Full,
    )
    .await
    .unwrap();
    assert_eq!(value, json!({"revision": 2}));
    assert_eq!(source.reads.load(Ordering::SeqCst), 2);
    assert!(receiver.try_recv().is_err());
}

#[tokio::test]
async fn continuous_snapshot_changes_exhaust_the_bounded_retry_budget() {
    let (source, mut receiver) = Source::new(usize::MAX);
    assert_eq!(
        snapshot(
            source.as_ref(),
            EVENT,
            &mut receiver,
            ResponseVisibility::Full
        )
        .await,
        Err(SubscriptionErrorCode::ResourceLimit)
    );
    assert_eq!(source.reads.load(Ordering::SeqCst), SNAPSHOT_ATTEMPTS);
}

async fn receive(receiver: &mut mpsc::Receiver<Delivery>) -> Delivery {
    tokio::time::timeout(Duration::from_secs(2), receiver.recv())
        .await
        .expect("frame timeout")
        .expect("stream closed")
}

#[tokio::test]
async fn lag_waits_for_initial_delivery_and_recovers_authoritative_snapshot() {
    let (source, receiver) = Source::new(0);
    let (outgoing, mut output) = mpsc::channel(1);
    let stop = CancellationToken::new();
    let task = tokio::spawn(forward(
        "s1".into(),
        Subscription::Events {
            event: EVENT,
            receiver,
            snapshot: json!({"revision": 0}),
        },
        source.clone(),
        ResponseVisibility::Full,
        Output::new(outgoing),
        stop.clone(),
    ));
    let reset = receive(&mut output).await;
    assert!(
        matches!(reset.frame, Frame::Reset { snapshot, .. } if snapshot == json!({"revision": 0}))
    );
    // The writer has not acknowledged the first frame; the bounded broadcast overflows.
    for revision in 1..=6 {
        source
            .bus
            .send((EVENT.as_str(), json!({"revision": revision})))
            .unwrap();
    }
    assert!(output.try_recv().is_err());
    reset.written.unwrap().send(()).unwrap();
    let lag = receive(&mut output).await;
    assert!(matches!(
        lag.frame,
        Frame::Lag {
            reason: LagReason::Overflow,
            resync: true,
            ..
        }
    ));
    lag.written.unwrap().send(()).unwrap();
    let recovered = receive(&mut output).await;
    assert!(
        matches!(recovered.frame, Frame::Reset { snapshot, .. } if snapshot == json!({"revision": 1}))
    );
    recovered.written.unwrap().send(()).unwrap();
    stop.cancel();
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(source.bus.receiver_count(), 0);
}

#[tokio::test]
async fn cancelling_details_releases_the_owner_demand() {
    let (source, _receiver) = Source::new(0);
    let details = source.details(ResponseVisibility::Full).await.unwrap();
    let (outgoing, _output) = mpsc::channel(1);
    let stop = CancellationToken::new();
    assert_eq!(source.details.receiver_count(), 1);
    let task = tokio::spawn(forward(
        "s1".into(),
        Subscription::Details(details),
        source.clone(),
        ResponseVisibility::Full,
        Output::new(outgoing),
        stop.clone(),
    ));
    stop.cancel();
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(source.details.receiver_count(), 0);
}
