# Windows session end and the desktop exit boundary

## Scope

L2 on top of `2680a4f8`. Follow `run` through `setup`, the desktop
session callback, the exit gate and the owner drain. Defer a session
stop until Windows confirms it. Preserve normal exit, single-instance
handoff, restart and the existing cleanup IPC error path. No real shutdown, console signals, process control,
service changes, host networking, migration, CI or release work.

## Source mapping

- Pinned read-only ref `beddab47874580f81b70664d37dd92d0a626d428`
  and runtime `9267c866`. The complete
  `backend/tauri/src/shutdown_hook.rs` matches the reference after
  mapping `nyanpasu_utils` and the Windows cleanup text to Chimera.
  The shared hook filters unconfirmed and cancelled messages. It
  deduplicates confirmed session ends, distinguishes console stops,
  and limits the callback's readiness wait to 30 seconds. The OS can
  terminate the process earlier.
- `setup.rs::setup` constructs one stop strategy. The hook and local
  Core supervisor receive the same object. Following ref, failure to
  install the optional hook produces a warning. The session callback
  uses `ExitTrigger::request_exit` and the ordinary event loop. It no
  longer runs the updater's blocking cleanup from the hook. The internal
  shutdown helper and process group handling in the runtime are unchanged.
- In `utils/exit.rs`, the reference `ExitGate`, `ExitIntent` and
  `on_exit_requested` cover both desktop windows and the shared client.
  The gate suppresses relaunch during session termination. Keep the
  synchronous single-instance notification, fallible owner drain, legacy
  window state and native relaunch arguments. Their compatibility
  conditions are described in the startup and app entry contracts.
  `ShutdownOwner::wait_shutdown` keeps returning the client error until
  updater cleanup has another verified way to convey failure. In
  `ipc.rs`, `cleanup_processes` propagates failure. The separate
  `install_app_update` command uses the existing plugin path. Its
  callback in `adapters/app_update.rs` logs failure and continues.
  These tests cover the gate, not every installer invocation.
- No IPC, saved data or UI surface changes. Neither the agent nor the
  legacy UI owns a separate shutdown path. Roll back the session hook,
  setup callback, gate, dev feature and tests together.

## Windows compatibility boundary

Console handling here covers a console inherited at hook installation.
The independent hidden window still handles GUI session messages. In
Chimera's pinned runtime, `process/engine.rs::spawn` lazily calls
`process/windows_shutdown.rs::prepare_shutdown_console` on the first
local Core launch, possibly after switching from Service. A GUI started
without a console may then attach a hidden one. The older fallback
calls `AllocConsole`, which [resets the handler table](https://learn.microsoft.com/en-us/windows/console/setconsolectrlhandler).
A subsequent console event can bypass the gate. This is a static risk,
not an observed Windows incident. The pinned ref uses a different
helper. Its desktop hook does not cover this runtime difference.

Keep allocation in the runtime. Close the gap when it can notify the
desktop synchronously on successful allocation so that the same
handler can be registered again. A later status event could miss a
signal. Verify inherited, hidden and unavailable consoles in a Windows
VM, including the older fallback, no-window API, initial local launch
and a later Service-to-local switch. Check ordinary stop, one confirmed
end, no duplicate registration and isolation of a sibling Core. No
runtime pin or helper has been changed here.

As in ref, publishing the process-lifetime sender before Win32 setup
can leave its callback thread waiting on optional hook initialization
failure. Verify failure injection and callback release on Windows
before claiming partial hook initialization is covered. This is separate
from the application owners' tested cleanup.

## Regression checks

`desktop-session-trigger` uses the locked Windows constants on any test
host. Exercise a query, a cancelled session end, a confirmation and an
unknown message. Assert the exact action. Send a normal console event
and overlapping window and console session ends. The channel must
contain one normal stop and a single session end. Check that the ordinary
path stays graceful. On session end the shared strategy must already be
Kill when the boundary is marked and the mark must precede exit.

`desktop-session-restart` gives the real gate a pending restart before
and during cleanup, and after successful external cleanup. Drive the
confirmed trigger through the shared boundary with a recording exit
callback. Check the resulting intent, shutdown signal and a later exit
request. A stale relaunch is a failure. Other gate tests still require
ordinary one-shot restart, a cancelled restart, the original exit code
and the failed external cleanup guard. The partial-owner test bounds its
tracker wait to two seconds.

The tests own only in-process channels, actors, atomics and gates. They
do not register a window, log off a user, launch the desktop or send
a native control event. No UI refresh, persistence or cold restart is
claimed. The registered Rust library tests are selected by the backend
CI suite when its filters match. Cross-target checks are separate local
evidence. Raw logs stay in the ignored task directory.

## Execution

From `backend`, the focused selection was run with the same eleven
packages as the full checks.

```sh
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -- shutdown_hook:: utils::exit:: setup:: main_thread:: desktop::instance:: client::app_lifecycle:: session_end_probe restart --nocapture
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values --all-features
cargo build --offline --locked -p chimera --bin chimera
python3 ../scripts/ci/verify-migration-binary.py "$CARGO_TARGET_DIR/debug/chimera"
```

An isolated temporary Cargo manifest referenced the actual
`shutdown_hook.rs` and `utils/main_thread.rs` by path, the runtime
`chimera-utils` process feature and the locked dependencies. Use
`cargo check --locked --offline --tests` with each of
`--target x86_64-pc-windows-gnu` and
`--target x86_64-unknown-linux-gnu`. The first standalone build omitted
the `oneshot` std feature that the real package obtains via `bolt-load`.
Checking the desktop feature tree and applying its `async` and `std`
features to the harness resolved the harness error. Both module checks
passed with the installed cross-target nightly. They omit Tauri
composition and native linking. The Windows workspace connector returned
an internal error. Actual console and GUI events, time to release under
load, process-group isolation and full native desktop execution remain
unverified. See also the [runtime test contract](windows-core-graceful-shutdown.md).
