# Desktop entry and queued deep links

## Task and boundaries

This L2 change starts at Chimera `30f16685`. The pinned read-only source
is `ref@beddab47874580f81b70664d37dd92d0a626d428`, runtime `9267c866`.
The additional read-only comparison at `02cbbfbfd1b995e76f612bb573e851d298059b29`
also keeps a desktop queue and a notification with no payload.

A link accepted by the app must wait for a mounted frontend. Only one of
Main and Legacy may claim each occurrence. No link or subscription token
belongs in the notification or the receipt log. Silent startup yields to a
pending link. A tray click, hotkey, second instance or macOS reopen must
honor the selected UI. Preserve the activation shutdown handshake, the
two UI routes and their import interactions. Do not modify install or
update endpoints, releases, host privileges, service control, agent tools,
network settings or persisted config schemas.

## Implementation map

- In `backend/tauri/src/lib.rs::run`, manage
  `ipc::system::os::PendingDeepLinks` before the first page. Hand the sole
  custom URL argument and macOS `Opened` to `desktop/deep_link.rs`.
  The product handles `chimera` alone, matching the bundle configuration.
  The two upstream schemes are not additional aliases. Keep the Tauri
  bundle declaration and remove the separate desktop plugin which also
  broadcast complete URLs on macOS. `desktop::deep_link::register` uses
  the pinned platform implementations, including the Linux desktop entry,
  AppImage path and Windows registry. Windows uses the existing lockfile
  version `windows-registry 0.6.1`. Registration failures are warnings.
  Keep release registration on Windows with the installer. A test binary
  built with `e2e` must not register as a handler.
- `desktop/instance.rs::serve` keeps shutdown admission and startup wake
  coalescing. Ordinary launches go through `show_app_entry`. The
  `desktop/first_run.rs` entry triggers feed one decision for both
  presentation modes. The hotkey pump awaits the window request, using
  the manager's wanted state for rapid toggles. Shortcut registration
  still uses its main-thread executor. The Webview tray's Main command
  goes through the User trigger. The explicit UI switch can still create
  Main before updating the selected UI. There is no upstream usage notice
  store or handoff window in this slice. A new persisted notice gate would
  require a separate product decision and approval.
- `backend/nyanpasu-core/src/client/mod.rs::app_config_snapshot` maps to
  `backend/chimera-core/src/client/facade.rs`. The synchronous snapshot
  reads the same application owner. `ipc/system/os.rs` routes directory
  requests from the frontend and tray through the managed path resolver.
  It also contains `open_that`, `flush_system_dns_cache` and the queue.
  Shared Rust identifiers use `nyanpasu_` → `chimera_` and
  `Nyanpasu` → `Chimera`. In `desktop/deep_link.rs` nine of eleven
  functions match exactly after branding, including whitespace in
  signatures and bodies. `deliver` targets the configured UI through
  `wake_pending` and the managed native event bus. Use `publish_to` with
  the selected window instead of ref's all-window publication while Main
  and Legacy can coexist. A failed delivery leaves the URL queued.
  `show_app_entry` looks
  up the desktop wrapper. Attributes and other modules require separate
  review. This is partial alignment.
- `frontend/nyanpasu/src/{utils/deep-link.ts,hooks/use-deep-link-import.ts}`
  maps under `frontend/chimera/src/`. `SchemeProvider` mounts the hook.
  The shared parsing logic handles single-slash forms and decodes
  install names once. Other commands retain their routing and checks.
  The generated `scheme-request-received-event` carries `null`. Only a
  queue read exposes a URL. The event does not change a setting.
- The reference takes a complete list of strings. Here the same drain
  accepts typed entries. The existing list and claim commands keep
  separate IDs even for repeated URLs, including consecutive toggles.
  Claim just before handling an entry. A disposed listener leaves
  subsequent entries for its successor.
  Tauri 2.12.5 admits an `Any` listener even for a targeted event. A
  previously selected UI can remain mounted under the Hide policy. Bind
  the listener to the actual WebviewWindow. The backend checks the native
  caller against the committed window type on both list and claim. A
  switch may create its destination window before committing. A post-commit
  app settings notification wakes it again if an entry is waiting.
  Keep the per-entry scheme until a replacement
  can preserve both UI consumers, explicit repeats and unfinished batches.
  A claim is not proof of a successful import or durable delivery after
  a process crash. No new queue or persistence layer is introduced.

## Verification

The Rust checks exercise the desktop ledger and single-instance protocol,
including competing claims, delays, remounts and an isolated subprocess.
The pinned frontend queue tests use a Node event-loop turn to finish
pending promise callbacks. They retain the reference string semantics.
The Chromium fixtures use Tauri API 2.12.4 `mockWindows`, `mockIPC` and
the real generated commands, event and hook. Fake destinations capture
Main confirmation, Legacy creation and route metadata. A fake settings
gateway records the two opposing patches. These tests also cover a stale
claim, cancellation, delayed processing across a remount, a rejected
listener, a failed import and an unrelated editor. They exercise the
JavaScript event listener. The standard event mock ignores targets.
Two cases inspect the actual plugin listen requests instead. A Rust test
registers both window listeners with the Tauri mock runtime, applies real
client selection changes and injects the post-commit notification. It
checks for one null payload at the selected label only and no notification
after the queue drains.

```sh
cd backend
cargo test --offline --locked -p chimera --lib desktop::
cargo test --offline --locked -p chimera --lib ipc::system::os::
cargo test --offline --locked -p chimera --lib specta_export::tests::update_typescript_bindings -- --exact --ignored
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib --all-features
cd ..
pnpm test:frontend deep-link
pnpm typecheck
pnpm lint:frontend-boundaries
pnpm test:frontend
```

On macOS, Rust used nightly 2026-12-24 with 2026-11-23 nightly Cargo,
an isolated target and no dev debug info. The targeted runs passed 16
desktop and 8 OS tests. The generated bindings writer ran separately.
The five libraries passed 2,098 tests by default and 2,110 with all
features, with the same five normal exclusions as the
[stream tests](desktop-stream-lifetime.md). The frontend passed 33
focused and 916 total tests in 154 files. Keep Paraglide writers serial.

An extra macOS fixture compiled the Linux platform body in a temporary
crate, substituting a temporary data directory and a private PATH with
only two stub commands. It exercised quoting, missing cache updater,
unchanged file, AppImage, cache failure and rejected or missing MIME
handler. The stub trace and the generated entry were checked. This does
not exercise Linux desktop integration, a Windows registry, installer
metadata, a real window, system network changes or full desktop E2E.

Revert this unit including the lockfile and generated bindings to restore
the prior delivery and registration paths. No persisted data conversion
is involved. No system handler was registered during verification.

## Startup follow-up on `37ca04cb`

L2 against clean `ref@beddab47874580f81b70664d37dd92d0a626d428`.
The runtime stays at `9267c866`. In `run`, the optional heap and trace
profilers now use ref's `utils/profiling.rs::output_file` with Jiff.
Only the path crate and tracing targets use Chimera names. The local
timestamp pattern and log directory are unchanged. Restore the optional
`trace-chrome` feature with ref's locked `tracing-chrome 0.7.2`. Neither
profiler is enabled by default. Treat captured span arguments as private.
Check both with `cargo check --locked -p chimera --lib --features trace-chrome,dhat-heap`.

For the later launch handoff, run
`cargo test --offline --locked -p chimera --lib -- a_committed_switch_wakes_the_new_window_if_the_queue_is_not_empty`
from `backend` with isolated application roots. The existing MockRuntime
fixture uses the production delivery adapter. Check the null wake on
the bus before the configuration invalidation and on only the selected
window. No URL should leave the queue in an event. This does not exercise
OS registration, a real desktop, profiler capture or external traffic.
No permission, persistence, agent or frontend API changes. Revert this
unit to restore direct emission and the prior timestamp formatter.
