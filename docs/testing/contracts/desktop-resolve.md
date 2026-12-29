# Desktop startup and tray proxy selection

L2 on `codex/backend-entry-restart-02cbbfbf`. Compare with clean local
`ref@beddab47874580f81b70664d37dd92d0a626d428`. Keep runtime `9267c866`.
Map `nyanpasu-{core,rpc}` to `chimera-{core,rpc}` and keep Tauri paths.

- `lib.rs::run` no longer activates Clash streams early. `setup.rs`
  subscribes traffic and Legacy connection consumers, and registers the
  same shared client Arc used by the desktop compatibility adapter.
  `utils/resolve.rs::resolve_setup` sizes the Chimera icons, reconciles,
  releases background sources, starts streams, opens the application
  entry, then starts the tray proxy observer.
- `client/app_lifecycle.rs` owns the startup calls. Keep the richer
  failure report, acknowledged profile gate (`DIFF-PROFILE-06`) and
  optional fixture owners. `prepare_desktop` keeps the legacy events,
  Chimera Service preparation and session port. The shell still projects
  effects and the E2E startup phase. Retire those adapters as their
  owners converge. Keep the initial tray rebuild and tracked shutdown.
- Copy `core/tray/proxies.rs` with root cancellation in `setup_proxies`.
  Move `current_proxy_group_layout` to `client/facade.rs`. Move selection
  strategy lookup to `client/clash_api.rs` for the tray, Main and Legacy
  IPC, and `commands/proxy/groups.rs`. The two internal calls lose the
  policy parameter. Keep the current synchronous settings reader, typed
  shared outcomes, desktop outcome conversion, RPC grants and agent
  boundary. No wire, permission or data migration.

Review traced a second startup path through host selection. The old
`CoreFacade::refresh_ws_binding` and Service polling task only called
the idempotent stream start through a global handle. Remove both.
`actor_v2/api.rs::ApiLease` already watches and revokes the binding.
`clash/ws.rs::run` reacquires it. The sole desktop activation now
follows producer release in `resolve_setup`, as in ref.

From `backend/` with isolated application roots on macOS, 22 desktop
and two core checks passed.

```sh
cargo test --offline --locked -p chimera -p chimera-core --lib -- core::tray::proxies::tests:: client::clash_api::shared_proxy_outcome_tests:: utils::resolve:: client::app_lifecycle::tests::lost_startup client::app_lifecycle::tests::known_startup
```

After that review correction the following three checks passed. A
source check also found one desktop activation site, after producer
release and before opening the window.

```sh
cargo test --offline --locked -p chimera -p chimera-core --lib -- clash::ws::tests::log_file_survives_controller_rebind clash::ws::tests::replacement_rejects_old_capability core::actor_v2::facade::tests::facade_nonblocking_service_transition
```

This covers menu projection, startup failure reporting, readiness and
the desktop result shape. Real tray interaction, startup against a
live core, Service, proxy changes and other hosts were not exercised.
Revert the desktop and shared changes together.
