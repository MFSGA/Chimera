# Desktop panic reporting and shutdown

## Scope

L2 from `64363e26`, pinned `ref@beddab47874580f81b70664d37dd92d0a626d428`,
runtime `9267c866`. Continue the desktop `run` path from first hook
installation through the second installation before `resolve_setup`.
Preserve the separate startup-failure reporter and the process's
single-instance shutdown signal. Keep both UIs and the agent on the
same client and exit boundary. No IPC, settings, stored data, installer,
permissions, signatures or CI changes. Revert this slice before reverting
the guarded [profile downloads](profile-download-shutdown.md) or
[blocking Jobs handlers](jobs-blocking-panic.md).

## Reference and exceptions

- `backend/tauri/src/lib.rs::install_panic_hook` uses
  `chimera_panics::setup_panic_hook` and ref's Tauri message-queue
  exception. Leave recoverable failures to the existing guards.
  Begin after the private process dispatch, before discovering any
  application directories. In a worker request exit with code 1 and
  return so unwinding can release locks. On the main thread drain
  without relying on the dying event loop. Before a handle exists,
  exit directly. Use `panic_reporter::exit_after_panic` to exercise
  the decisions with a mock handle. Ref uses the modal fallback
  even on a worker if spawning or handing off the report fails.
  With that ordering the injected dialog callback observed a lock
  held on the panicking worker before the exit request. Run the
  modal fallback only on the main thread. Recheck this exception
  when the upstream worker path no longer waits for presentation.
- `utils/exit.rs::shutdown_on_main_thread` takes over the queue,
  skips window geometry, informs the primary and shutdown subscribers,
  cancels the composed client or partial startup, executes callbacks
  until the drain answers and then clears Tauri resources. Respect
  Chimera's fallible core confirmation and Windows shutdown readiness.
  A dropped drain leaves the handoff's sender alive. A probe using the
  actual queue observed an empty connected channel after dropping the
  only source of Done. The ref receive can then wait indefinitely.
  Bound the wait for work to 30 seconds, log failure and exit. This
  does not interrupt a native callback already executing. Recompare
  when ref ties receiver lifetime to drain completion.
- A separate failure was reproduced in `utils/exit.rs::start_shutdown`.
  A detached cleanup that unwinds cannot finish the gate. The panic
  hook's exit request during `Stopping` was prevented. The next exit
  was still prevented after the worker ended. Await the Tauri task in
  a second task. On join failure, discard any relaunch, block stale
  success requests and admit exit 1. Keep `has_shut_down` false for
  the updater. Ref detaches this work. Recompare when the upstream
  gate observes lost tasks. Healthy shutdown still waits for owners
  and honors one requested restart. This addresses task loss. The
  existing policy for a normally returned core-stop error is unchanged.
  An installer already in progress can outlive its owner. Its
  independent cleanup previously changed both stopping and failed
  exits to clean shutdown and allowed relaunch. Reject these two late
  completions while retaining successful standalone cleanup. This
  protects the exit gate and readiness signal. The platform updater's
  existing callback only logs cleanup errors. It cannot veto the
  installer itself and is unchanged here.
- `cmds/panic_dialog.rs::show` receives ref's `panic-dialog --language`
  command, PID, payload, location and backtrace over stdin. Preserve
  both strict private switches and the shared startup language parser.
  Keep product branding, localized fallback and six locale entries.
  At most 8192 payload characters, 500000 backtrace characters and
  one MiB of encoded input apply to the handoff. The independent
  dialog shows up to 44 lines. The existing native dialog keeps
  early reporting independent of installed paths. Upstream's separate
  Slint diagnostics UI, collection, issue submission and report
  archives remain outside this change. No new diagnostics uploads.
  Recheck when that UI and its storage policy are ported.

## Acceptance and coverage

- Check a literal JSON fixture against both directions, exact encoded
  byte limits, oversized or malformed input, the six supported locale
  names and strict private flags. Use an injected presentation port
  for valid input. `tests/reporter_process.rs` runs the real linked
  desktop binary with invalid input. Require exit 1, the expected
  rejection without the fixture payload and no config or data roots.
  A wrong-type field in syntactically valid JSON exposed its marker
  via the full decode error chain in both panic entry points. Report
  the outer context. Check all four commands with a private marker
  in a value as well as the original truncated-key cases. Ref offers
  a raw-input fallback. Chimera retains bounded, strict rejection.
- Run early, worker, partial and full-client cases in separate
  [parent-owned fixtures](desktop-test-isolation.md). Require the exact
  case, status and completion marker. The worker installs a recording
  process hook and panics holding a lock. Observe one exit request
  while locked and verify release after joining. Test successful
  and failed reporter launch. The partial main-thread case must
  invoke the fallback before cleanup. Tauri 2.12.5's
  `test/mock_runtime.rs` does not implement `request_exit`. The test
  records this call. Tauri-runtime-wry 2.12.3 enqueues `RequestExit`.
  The main callbacks run on the waiting thread and must return
  a reply before shutdown completes. Only the composed client must
  stop the recording core. Observe resource release after task drain.
  Separately drop the drain sender with the handoff alive and verify
  bounded return. Separately exercise a panicking Tauri task in an
  isolated process, cancellation of a pending task and a gated normal
  restart. Test the earlier prevented request and the later terminal
  decision. Simulate a late installation cleanup both before and after
  losing the original shutdown task. Assert that it cannot finish
  another task's exit or revive a failed restart. Keep cancellation
  and child cleanup evidence.
- These checks exercise the policy, queue, real owner shutdown and
  real malformed CLI dispatch. They do not crash a live app, display
  a native dialog, exercise an actual OS event loop, restart the
  desktop or alter real proxy, TUN or Service state. No Windows or
  Linux native run or remote CI is claimed.

## Commands

Run from `backend` under disposable roots on macOS with
`CARGO_TARGET_DIR=$PWD/target/align-ce536e`.

```sh
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics -- panic_reporter:: startup_reporter:: cmds:: utils::exit:: setup:: main_thread:: hotkey:: client::app_lifecycle:: fetch_panic_ ipc::system::os:: host_paths:: --nocapture
cargo test --offline --locked -p chimera --test reporter_process
cargo build --offline --locked -p chimera --bin chimera
python3 ../scripts/ci/verify-migration-binary.py target/align-ce536e/debug/chimera
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics
```

Repeat the reporter integration test and the unfiltered library
selection with `--all-features`. Workspace CI uses `pnpm test:backend`
when its job is selected. The local runs cover the listed packages.
