# Desktop transport and connection lifetime

## Scope

Continue from Chimera `90463ea4`, remote master `a29ce103`, clean
`ref@beddab47874580f81b70664d37dd92d0a626d428` and runtime `9267c866`.
The separate read-only checkout `02cbbfbfd1b995e76f612bb573e851d298059b29`
adds a polling API for non-streaming transports. This change implements
the pinned streaming paths. The application change is L2. The two
maintainer-approved L3 lessons entries record the generator collision
and the stale subscription reproduced during review. CI, signing, release feeds, privileges, network settings, native
installation, authentication and persisted schemas are outside this change.

A consumer may be a Main or Legacy route or a WebUI traffic page. The last
consumer releases its subscription. Reloading or destroying one window
must leave the other window live. Shutdown must drain even if the stream
never sends another frame. A revoked browser view must hide its last frame.
Window and RPC readers must not receive private store diagnostics.
A failed log clear must not emit a success notification.

## Shared source and retained differences

Paths below are relative to the two repositories. The Rust product
substitutions are `nyanpasu_` → `chimera_` and `Nyanpasu` → `Chimera`.
The clean reference and its file notices are unchanged.

- In `backend/tauri/src/lib.rs::run`, prepare the transport before creating
  the Tauri context, manage logging, then mount events in setup.
  `specta_export.rs::build_transport_builder` retains the linked native
  commands and agent extensions. The existing desktop bindings go to
  `frontend/interface/src/ipc/bindings.ts` until the separate upstream
  transport, query and RPC schemas can serve all consumers. Format a
  sibling temporary file before replacing the destination. The E2E
  plugin and three harness commands stay behind the E2E feature. Debug
  startup does not generate bindings under E2E.
- `backend/tauri/src/adapters/connection_details.rs` replaces the old
  `core/clash/connection_details.rs`. Both page load and destruction call
  `cancel_for_webview`. Register before mounting any window in `setup.rs`.
  The two functions in `ipc/traffic/connections.rs` retain their native
  Tauri registration, desktop client wrapper and existing error wire
  format until native UnifiedRpc registration is available. The generated
  `SubscriptionId` is a number. HTTP and local details retain their
  transport-specific admission and cancellation.
  The order of registration in the pinned and supplemental subscription
  commands reproduced a stale subscription after page reload. Poll the
  command once on the actor's thread, cancel the page and then let the
  actor answer. The old code returned a new ID. Register before waiting,
  prefer cancellation and remove any unfinished registration on drop.
  Recheck the ordering against ref when it covers pending calls.
- `backend/nyanpasu-core/src/client/{app_lifecycle,clash_streams,error}.rs`
  maps to `backend/chimera-core/src/client/`. The client registers each
  producer with its own task tracker before spawning. A child token extends
  down to each window subscription. The existing facade supplies the same
  streams owner and a reader over that owner's log observer. The old
  `clash_api::ClashReadError` import remains valid. The full log reader
  sanitizes reads. The internal observer watch carries raw storage errors.
  Its Tauri adapter applies `safe_status` before sending to any transport. The RPC summary type erases storage
  details, with conversion to the existing desktop error shape at the
  boundary. Keep clearing through the streams owner while desktop and
  local consumers use its sequenced `HistoryCleared` event.
- `backend/nyanpasu-rpc/src/commands/{logs/core,traffic/connections}.rs`
  maps to `backend/chimera-rpc/src/commands/`. Tauri IPC, HTTP and local
  consumers, widgets and agent diagnostics now use the shared client
  reads. The RPC transport scopes, HTTP admission checks, log privacy and
  generated command names stay unchanged. No Meow logbook owner exists here.
- `frontend/query/src/provider/clash-connection-details-provider.tsx`
  and its browser test map into `frontend/interface/`. The provider uses
  the pinned register, freeze, retry and teardown logic. Keep the existing
  runtime detector, native binding adapter and WebUI `enabled` guard for
  closed-only views and missing permissions. Main and Legacy share
  `ConnectionDetailsBridge`. A WebUI view may lose access while the shared
  connector is still connected. Its render must immediately hide stale data.

## Checks

For a literal source check, compare the two adapter files after the two
Rust substitutions above. Include whitespace, tests, docs and comments.
For a function check, compare the complete definition from visibility or
signature through the closing brace. Include body whitespace and comments,
exclude outer attributes, tests and external docs. File-level registration
and attributes need separate review. Observed pinned matches are 7/7 in
the adapter, 1/2 in desktop traffic connections, 13/14 in client streams,
5/7 in RPC logs and 4/5 in RPC connections. The adapter and traffic
`mod.rs` match in full. The differences are pending registration, log clearing in two
layers, the unavailable logbook query and the explicit unit result on
history clearing. This is partial alignment of startup and transport.

Rust library cases use a real tracker, a watch stream, a temporary log
database, local fixtures and an unavailable store. Observe receiver
counts, the surviving consumer's next sequence, event order, a real
record before clearing and `RecordGone` for the same cursor afterward.
Compare the unavailable store sentinel in the observer with the projected
event, the status query and the serialized summary. A closed sink, rejected
foreign release, cancelled token or unsuccessful clear must leave no false
success. The exporter test breaks Prettier configuration in a temporary
directory. The dedicated update test writes the generated file.

```sh
cd backend
cargo test --offline --locked -p chimera --lib specta_export::tests::update_typescript_bindings -- --exact --ignored
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support --lib
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support --lib --all-features
```

Run frontend commands sequentially from the repository root. Vitest 5.1.2
discovers the browser file through the existing project pattern. Chromium
uses the Tauri API 2.12.4 mock callback registry and real JS Channel, a
fixture EventSource and the application provider. It checks unresolved
subscribe cleanup, late callbacks, retry, freezing and revocation. Keep
the provider mounted as the number of consumers goes from two to one
to zero and back to one. Check frames and teardown calls at each step.
There are no fixed sleeps. The component suite cannot prove a real desktop
IPC round trip or host service operations.

```sh
pnpm typecheck:interface
pnpm typecheck:chimera
pnpm lint:ts:tests
pnpm lint:frontend-boundaries
pnpm exec oxlint frontend/interface/src/provider/clash-connection-details-provider.tsx frontend/interface/tests/clash-connection-details-provider.browser.test.tsx
pnpm test:frontend
```

On macOS the four library targets passed 2,054 tests by default and
2,066 with all features. Both runs used the pinned 2026-12-24 nightly
compiler with 2026-11-23 nightly Cargo, a separate target directory and
dev debug info disabled. Five cases are ignored per run. The binding
writer ran separately, the crash fixture runs through its parent, and the
dictionary writer and two measurements were not run.

The final frontend run passed 889 tests in 152 files after the generator
collision described in the lessons log. No Windows, Linux, native desktop
E2E, release package, live core network or real Service operation is
claimed. Revert this change as one unit, including generated bindings,
to restore the prior subscription and reporting paths. No data migration
is needed.
