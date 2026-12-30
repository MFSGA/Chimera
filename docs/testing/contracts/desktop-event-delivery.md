# Desktop event delivery

L2 on `codex/backend-entry-restart-02cbbfbf`. Map clean local
`ref@beddab47874580f81b70664d37dd92d0a626d428` from
`backend/nyanpasu-{core,rpc}` to `backend/chimera-{core,rpc}` and use
the same paths in `backend/tauri`. Keep runtime `9267c866`.

- `setup` installs `adapters/event_delivery.rs::TauriEventDelivery`.
  `rpc/src/events.rs` publishes inline to native windows before the
  bounded stream. `BusAppUpdateEventSink` and `BusUiEventSink` replace
  duplicate native publication. `forward::forwarders` subscribes to
  Core, proxies, Service, logs and Clash packets before startup
  reconciliation. The root tracks and cancels the loops. A lagging
  packet receiver gets the snapshot reset from upstream.
- `client/mod.rs` requires Service and accepts optional Core fixtures. The Service
  watch also publishes its initial value. The desktop keeps log errors
  sanitized and projects the existing flat log event. Full Service and
  configuration observations stay off native broadcasts. Keep the
  Main and Legacy deep-link wake, tray refresh, connection notifications
  and runtime port binding. Agent, commands and grants remain unchanged.
- Configuration observations still use the existing owner and the same
  bus. Revisit when refused-change and recovery sources match upstream.
  Keep storage notifications native until an explicit transport review.
  There is no corresponding sync owner in this composition. The prior
  RPC startup record's Service observation now belongs to `forward.rs`.

Run with isolated application roots from `backend/`.

```sh
cargo test --offline --locked -p chimera -p chimera-rpc --lib -- adapters::event_delivery:: adapters::events:: client::event_sink:: events::tests::bus_ events::tests::shared_events ipc::system::os::tests::a_committed_switch_wakes
```

Nine desktop and two RPC checks passed on macOS. The transferred native
fixture checks targets, errors and overflow directly against the bounded
receiver. This does not cover live SSE, an installed Service, real
windows or a running core. Roll back the bus, observers and desktop
composition together. There is no data migration.
