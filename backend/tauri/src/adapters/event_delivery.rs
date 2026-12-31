//! Synchronous native output of the shared bus. No listener feeds delivery back
//! into publication, and no native queue can lose events when SSE falls behind.

use chimera_rpc::events::{DeliveryTarget, EventDelivery, NativeEventSink};
use serde_json::Value;
use snafu::Snafu;
use tauri::Manager as _;

/// The native emitter boundary is injected so routing and synchronous delivery
/// can be exercised without a webview or a native event loop.
pub(crate) trait NativeEmitter: Send + Sync + 'static {
    fn window_exists(&self, label: &str) -> bool;
    fn emit(&self, name: &str, payload: &Value) -> anyhow::Result<()>;
    fn emit_to(&self, label: &str, name: &str, payload: &Value) -> anyhow::Result<()>;
}

impl<R: tauri::Runtime> NativeEmitter for tauri::AppHandle<R> {
    fn window_exists(&self, label: &str) -> bool {
        self.get_webview_window(label).is_some()
    }

    fn emit(&self, name: &str, payload: &Value) -> anyhow::Result<()> {
        if let Some((name, payload)) = super::events::desktop_event(name, payload)? {
            tauri::Emitter::emit(self, name, payload)?;
        }
        Ok(())
    }

    fn emit_to(&self, label: &str, name: &str, payload: &Value) -> anyhow::Result<()> {
        if let Some((name, payload)) = super::events::desktop_event(name, payload)? {
            tauri::Emitter::emit_to(self, label, name, payload)?;
        }
        Ok(())
    }
}

#[derive(Debug, Snafu)]
enum DeliveryError {
    #[snafu(display("Window '{label}' not found"))]
    FindWindow { label: String },
}

pub(crate) struct TauriEventDelivery<E>(E);

impl<E: NativeEmitter> TauriEventDelivery<E> {
    pub fn new(emitter: E) -> Self {
        Self(emitter)
    }
}

impl<E: NativeEmitter> NativeEventSink for TauriEventDelivery<E> {
    fn deliver(&self, event: &EventDelivery<'_>) -> anyhow::Result<()> {
        match event.target {
            DeliveryTarget::AllWindows => {
                let typed = self.0.emit(event.name, event.payload);
                // Older desktop hooks consume tuples. Keep them off the shared bus.
                use chimera_rpc_protocol::EventName;
                match event.name {
                    name if name == EventName::StorageValueChanged.as_str() => {
                        self.0.emit(
                            "storage_value_changed",
                            &serde_json::json!([event.payload["key"], event.payload["value"]]),
                        )?;
                    }
                    name if name == EventName::StorageResync.as_str() => {
                        self.0.emit("storage_resync_required", &Value::from(0))?;
                    }
                    _ => {}
                }
                typed
            }
            DeliveryTarget::Window(label) => {
                if !self.0.window_exists(label) {
                    return Err(DeliveryError::FindWindow {
                        label: label.clone(),
                    }
                    .into());
                }
                self.0.emit_to(label, event.name, event.payload)
            }
            // The shell resolved existing instances and their per-window payloads.
            DeliveryTarget::WindowType { label, .. } => {
                self.0.emit_to(label, event.name, event.payload)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use chimera_core::client::{StateChanged, UiEventSink as _};
    use chimera_rpc::events::{BusUiEventSink, EventBus};
    use chimera_rpc_protocol::EventName;
    use serde_json::json;
    use tokio::sync::broadcast::error::TryRecvError;

    use super::*;

    #[derive(Debug, PartialEq)]
    struct NativeEmission {
        window: Option<String>,
        name: String,
        payload: Value,
    }

    #[derive(Clone, Default)]
    struct RecordingEmitter(Arc<Mutex<Vec<NativeEmission>>>);

    impl NativeEmitter for RecordingEmitter {
        fn window_exists(&self, label: &str) -> bool {
            matches!(label, "editor-1" | "editor-2")
        }

        fn emit(&self, name: &str, payload: &Value) -> anyhow::Result<()> {
            self.0.lock().unwrap().push(NativeEmission {
                window: None,
                name: name.into(),
                payload: payload.clone(),
            });
            Ok(())
        }

        fn emit_to(&self, label: &str, name: &str, payload: &Value) -> anyhow::Result<()> {
            self.0.lock().unwrap().push(NativeEmission {
                window: Some(label.into()),
                name: name.into(),
                payload: payload.clone(),
            });
            Ok(())
        }
    }

    fn bus() -> (EventBus, RecordingEmitter) {
        let emitter = RecordingEmitter::default();
        (
            EventBus::new_with_native(Arc::new(TauriEventDelivery::new(emitter.clone()))),
            emitter,
        )
    }

    #[test]
    fn storage_aliases_stay_native() {
        let (bus, emitter) = bus();
        let mut stream = bus.subscribe();
        bus.publish(
            EventName::StorageValueChanged.as_str(),
            json!({"key":"theme","value":null,"revision":1}),
        );
        bus.publish(EventName::StorageResync.as_str(), json!({}));
        let sent = emitter.0.lock().unwrap();
        assert_eq!(sent.len(), 4);
        assert_eq!(sent[1].name, "storage_value_changed");
        assert_eq!(sent[1].payload, json!(["theme", null]));
        assert_eq!(sent[3].name, "storage_resync_required");
        assert_eq!(sent[3].payload, json!(0));
        assert_eq!(
            stream.try_recv().unwrap().0,
            EventName::StorageValueChanged.as_str()
        );
        assert_eq!(
            stream.try_recv().unwrap().0,
            EventName::StorageResync.as_str()
        );
        assert!(stream.try_recv().is_err());
    }

    #[test]
    fn native_delivery_preserves_single_window_target() {
        let (bus, emitter) = bus();
        let mut stream = bus.subscribe();
        let payload = json!({"from":"main", "to":"editor-1", "event":"open", "payload":{"id":42}});
        bus.publish_to(
            EventName::WindowMessage.as_str(),
            payload.clone(),
            DeliveryTarget::Window("editor-1".into()),
        )
        .unwrap();
        assert_eq!(
            *emitter.0.lock().unwrap(),
            [NativeEmission {
                window: Some("editor-1".into()),
                name: EventName::WindowMessage.as_str().into(),
                payload: payload.clone(),
            }]
        );
        assert_eq!(stream.try_recv().unwrap().1, payload);
    }

    #[test]
    fn native_delivery_preserves_window_type_target() {
        let (bus, emitter) = bus();
        let mut stream = bus.subscribe();
        for label in ["editor-1", "editor-2"] {
            let payload = json!({"from":"main", "to":label, "event":"reload", "payload":null});
            bus.publish_to(
                EventName::WindowMessage.as_str(),
                payload.clone(),
                DeliveryTarget::WindowType {
                    base_label: "editor".into(),
                    label: label.into(),
                },
            )
            .unwrap();
            assert_eq!(stream.try_recv().unwrap().1, payload);
        }
        let recorded = emitter.0.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        for (event, label) in recorded.iter().zip(["editor-1", "editor-2"]) {
            assert_eq!(event.window.as_deref(), Some(label));
            assert_eq!(event.payload["to"], label);
        }
    }

    #[test]
    fn native_delivery_preserves_all_windows_payload() {
        let (bus, emitter) = bus();
        let payload = json!({"from":"main", "to":"*", "event":"reload", "payload":[1,2]});
        bus.publish_to(
            EventName::WindowMessage.as_str(),
            payload.clone(),
            DeliveryTarget::AllWindows,
        )
        .unwrap();
        assert_eq!(
            *emitter.0.lock().unwrap(),
            [NativeEmission {
                window: None,
                name: EventName::WindowMessage.as_str().into(),
                payload
            }]
        );
    }

    #[test]
    fn native_delivery_rejects_missing_window() {
        let (bus, emitter) = bus();
        let mut stream = bus.subscribe();
        let error = bus
            .publish_to(
                EventName::WindowMessage.as_str(),
                json!({"to":"missing"}),
                DeliveryTarget::Window("missing".into()),
            )
            .unwrap_err();
        let chimera_rpc::events::PublishError::Deliver { source } = error else {
            panic!("expected native target validation")
        };
        assert!(
            matches!(source.downcast_ref::<DeliveryError>(), Some(DeliveryError::FindWindow { label }) if label == "missing")
        );
        assert_eq!(source.to_string(), "Window 'missing' not found");
        assert!(emitter.0.lock().unwrap().is_empty());
        assert!(matches!(stream.try_recv(), Err(TryRecvError::Empty)));
    }

    #[test]
    fn tauri_delivery_survives_async_subscriber_overflow() {
        let (bus, emitter) = bus();
        let mut stream = bus.subscribe();
        for sequence in 0..300 {
            bus.publish(EventName::ClashWs.as_str(), json!(sequence));
            let recorded = emitter.0.lock().unwrap();
            assert_eq!(
                recorded.len(),
                sequence + 1,
                "native delivery must finish before publish returns"
            );
            assert_eq!(recorded[sequence].payload, json!(sequence));
        }
        assert!(matches!(stream.try_recv(), Err(TryRecvError::Lagged(44))));
        assert_eq!(stream.try_recv().unwrap().1, json!(44));
    }

    #[test]
    fn bus_adapters_do_not_echo_events() {
        // Guard the composition boundary too: a native input bridge would recurse
        // on synchronous delivery, not merely duplicate an async notification.
        for source in [
            include_str!("../setup.rs"),
            include_str!("../client/event_sink.rs"),
        ] {
            assert!(
                !source.contains(&["listen", "_any"].concat()),
                "native output must never feed back into the bus"
            );
            assert!(!source.contains(&["bridge", "_tauri_events"].concat()));
        }
        let (bus, emitter) = bus();
        let mut stream = bus.subscribe();
        BusUiEventSink::new(bus.clone()).state_changed(StateChanged::Proxies);
        assert_eq!(emitter.0.lock().unwrap().len(), 1);
        assert_eq!(
            stream.try_recv().unwrap(),
            (EventName::StateChanged.as_str(), json!({"kind":"proxies"}))
        );
        assert!(matches!(stream.try_recv(), Err(TryRecvError::Empty)));
    }
}
