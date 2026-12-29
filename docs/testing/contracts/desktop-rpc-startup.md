# Desktop RPC registration and listener startup

## Scope and ownership

L2 on `codex/backend-entry-restart-02cbbfbf`. Use the clean pinned
`ref@beddab47874580f81b70664d37dd92d0a626d428` and keep the
Chimera runtime at `9267c866`. Roll the registry, both transports,
composition, error mapping and tests back together. No listener
settings or user data migration is required.

- Follow `backend/tauri/src/lib.rs::run` through `resolve_setup` to
  `setup::setup_unified_rpc` before deep links. Keep the empty route,
  authenticator and TLS slots in managed state while the owners start.
  Register the authenticator, TLS source, HTTP routes and local routes
  in that order. Map installation errors through `UnifiedRpcError` and
  `StartupFailure::from_rpc`. Reconcile the existing settings once the
  owners and routes are ready. A bind fault leaves the app usable.
- Map `backend/nyanpasu-rpc/src/{registry,http/routes,local/control,local/server}.rs`
  to their `chimera-rpc` counterparts. `RpcDependencies.events` now
  supplies both transports. `InstalledHttpRoutes` and `InstalledLocalRoutes`
  have weak references. Remove the additional bus argument in the Rust
  constructors. The earlier production calls also passed clones of the
  same bus. No earlier delivery loss was established.
- Map `nyanpasu-core/src/client/mod.rs::reconcile_remote_access` to
  `chimera-core/src/client/facade.rs`. Acquire the existing optional
  owner and preserve its stopped error. `setup/local_rpc.rs` still
  composes the desktop owners and broadcasts the Service summary.
  Keep `CHIMERA_LOCAL_RPC_ENDPOINT`, `x-chimera-client-id` and the
  Chimera version. `setup::http_server_frontend` uses `tauri::is_dev()`
  because the app does not define ref's `custom-protocol` feature.
- Keep the existing `ChimeraClient` as the managed state for typed
  IPC and icons. It supplies the managed storage and paths to the
  registry. Publish the completed registry on that client before
  starting listeners. Desktop production code cannot lazily install
  a smaller table. Mobile and isolated client fixtures retain lazy
  setup. Keep the five supplied shell capabilities and nine linked
  native commands until the corresponding native inventory exists.
  Retain the current sensitive-resource checks. Ref's broader host
  transport policy, generated native dispatch and diagnostic archive
  are separate work. Do not expand remote access for this migration.
- Main's diagnostics use the typed IPC commands. Legacy's route uses
  `useSettings`. Browser observations use the shared status summary.
  Agent setup clones the managed client and has no separate registry.
  No wire command, grant, event name or generated binding changes.

## Integration contracts

The Rust library harness discovers these cases. `ci.yaml` runs
`pnpm test:backend` and `pnpm run test:frontend` when those jobs are
selected. Only the commands below are local evidence.

1. In `setup::local_rpc::tests`, seed the in-memory recording client's
   application document with only the local listener enabled. Check
   both listeners are initially off. Call the real synchronous setup
   on a blocking worker so the actor runtime can progress. Check an
   unchanged application version, connect to the actual endpoint and
   query `get_configuration_status_summary`. Require source versions
   and an event sequence. The detailed ref command is currently a
   trusted desktop read in Chimera. Attach the real Profiles and Jobs
   owners under the client tracker. The original minimal fixture gave
   `application_error` because it had no typed Profiles owner.
2. Observe the initial `ClashWs` reset before publishing a sequenced
   synthetic traffic-history clear on the managed bus. Require the
   exact packet on the wire, successful unsubscribe and closed state.
   Close the client, drain the owners, then require connection refusal.
   Tokio 1.53.3 `watch::Receiver::changed` marks the value seen.
   Wait up to five seconds per change and 200 ms for the final probe.
   This checks real framing with a synthetic notification.
3. Occupy the fixture endpoint before startup. Require a disabled
   listener, bind fault, local degradation and unchanged
   settings. Release the claim, reconcile again, connect and drain.
   Reject each of five occupied installation slots before activating
   the configured listener. Check the exact error source and the setup
   diagnosis with no attributed file. Reuse ref's
   `rpc_failure_uses_the_same_dialog_and_exit_boundary` with a recording
   host. Separately check missing, live, duplicate and released routes.
   No idle route may retain the registry dependencies.
4. Keep the real loopback HTTP, HTTPS, browser session, event and
   revocation cases. Check exact asset lookup with both the fixture
   and a new Vite build. The production transport tests use temporary
   identities and local test data. They run no native window or live
   Core, Service, proxy or TUN operation.
5. A bare Tauri 2.12.5 `mock_app` retained a managed reference after
   drop, also after `cleanup_before_exit`. Two new managed fixtures
   passed their assertions but left a temporary database each inside
   the isolated run directory. Use [parent-owned cleanup](desktop-test-isolation.md)
   for managed clients. The parent checks the exact child selection,
   exit status, marker, absence of writes to the config and data
   sentinels and directory removal. The child must drain the closed
   tracker in five seconds. The parent reaps the child within the
   existing 15-second watchdog or fails it and cleans up. Never
   unmanage live borrowed Tauri state. Store diagnostics in separate
   ignored run logs with synthetic inputs only.

## Local checks

On macOS from the repository root, choose a fresh output directory.
Run frontend generation and tests serially.

```sh
pnpm --filter=chimera-ui exec vite build --outDir "$PWD/.tmp/align-ce536e/j-web"
pnpm typecheck:chimera
pnpm lint:frontend-boundaries
pnpm test:hotkeys
pnpm test:frontend
```

Run in `backend` with disposable application and temporary roots.
The asset override below is relative to the Tauri package test directory.

```sh
cargo test --offline --locked --lib -p chimera-rpc --no-default-features
cargo test --offline --locked --lib -p chimera-rpc --no-default-features --features http
cargo test --offline --locked --lib -p chimera-rpc --no-default-features --features local-server
cargo test --offline --locked --lib -p chimera-rpc --no-default-features --features http,local-server
cargo test --offline --locked -p chimera --lib -- setup::local_rpc:: local_rpc_desktop_ http_rpc_desktop_ rpc_failure_uses_the_same --nocapture
CHIMERA_HTTP_UI_DIST=../../.tmp/align-ce536e/j-web cargo test --offline --locked -p chimera --lib -- production_webui_serves --nocapture
cargo build --offline --locked -p chimera --bin chimera
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics -- setup:: local_rpc_desktop_ http_rpc_desktop_ remote_access:: local:: http:: registry:: events:: shared_rpc_ adapters::icons:: startup_failure:: desktop::first_run:: ipc::system::os:: --nocapture
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics --all-features
```

These checks cover isolated startup and the named packages. They do
not exercise the installed app, real UI actions, an OS restart, remote
network connectivity, Windows named pipes, Linux native integration
or a hosted CI run.
