# Hotkey binding unit-test contract

These contracts cover `backend/chimera-core/src/client/hotkey/tests.rs`,
`backend/tauri/src/{desktop,adapters}/hotkey/tests.rs`, desktop
`hotkey/registration_tests.rs`, the main-thread handoff and
`frontend/chimera/tests/parse-hotkey.test.ts`.

## Persisted accelerator parsing

- Contract ID: `hotkey-bindings-parse`
- Boundary: Rust unit test and pure frontend parser test.
- Initial state: a fresh list of persisted `action,accelerator` strings; the
  platform parser test uses the locked `global-hotkey` parser through
  `PlatformAcceleratorValidator`.
- Operation: parse the stored strings, or normalize one keyboard event's
  `key` and `code` values.
- Authoritative result: the resulting `HotkeyBindings` map, typed parse error,
  or exact key token returned by `parseHotkey`.
- Regression sensitivity: malformed entries, unknown action names, empty key
  segments, missing modifiers, rejected platform names, unrecognized `CMD`, a
  `PLUS` token that is not canonicalized, or keypad plus being recorded as the
  main keyboard plus will fail the expected assertions.
- Simulated boundaries: no UI, IPC, configuration file, or OS registration is
  exercised. The actor parser tests use an identity validator; the dedicated
  canonicalization tests use the actual locked parser.
- Persistence, page reload, and cold start: not applicable to these pure
  parsing contracts.

## Binding diffs and actor reconciliation

- Contract ID: `hotkey-bindings-reconcile`
- Boundary: Rust unit tests over the production `HotkeyClient` and actor with a
  recording fake `ShortcutRegistrar` and fake action sink.
- Initial state: a newly spawned owner with no confirmed registrations, or a
  known set installed by a prior reconcile in the same test.
- Operation: submit one desired binding set with a specified revision; the
  partial-failure case changes the fake registrar's refusal and submits the
  next revision once.
- Authoritative result: the returned `EffectStatus`, owner status snapshot, and
  independently recorded registrar call sequence / registered map.
- Regression sensitivity: the tests fail if registration precedes releases,
  invalid desired input tears down a valid old binding, a partial success is
  forgotten or all keys are needlessly retried, a stale revision changes OS
  state, shutdown accepts a late reconcile, or a pressed action reaches the
  wrong sink.
- Wait budget: actor RPCs use the production bounded call path; tests do not
  sleep or poll for completion.
- Simulated boundaries: the fake registrar does not call the Tauri plugin and
  cannot prove macOS registration, permission behavior, shortcut conflicts,
  keyboard-layout behavior, or host cleanup.
- Resources and cleanup: all registered state belongs to the fake. Each test
  runs with its own actor/runtime state and has no host-level side effects.

## Desktop registration, ownership and recovery

The L2 desktop change after `dd0dddbb` uses read-only ref
`beddab47874580f81b70664d37dd92d0a626d428` and Chimera runtime
`9267c866`. The same desktop-only actor now lives in
`tauri/src/desktop/hotkey`. The registrar and window adapters live in
`tauri/src/adapters/hotkey.rs`. The paths and symbols match those below
`ref/backend` with `nyanpasu_*` mapped to `chimera_*` and
`NyanpasuClient` to `ChimeraClient`.

- `setup::build_application_effects` constructs the proxy and hotkey actors
  on the same runtime and tracker as the other startup owners. The proxy
  actor is returned to the existing desktop transaction facade as well.
  The existing widget, logger and effect adapters remain until presentation
  and application effects have separate ports as in ref. The test-only
  Core bridge stays injectable. The PAC constructor is exercised with
  a temporary cache override. Its actual path argument is checked before
  creating the HTTP client, without issuing a request or changing OS proxy
  settings.
- `HotkeyActor` uses the upstream mailbox, state, validation, reconciliation
  order, typed registration errors and callback. Only `post_stop` differs
  among its 11 implementation functions. It sends one final result to
  the desktop effects owner as well. The client cancels a child token,
  retains a five-second reply bound and shares the result, including a
  failed OS release, between shutdown callers. Retire the extra reply
  once the desktop effects port no longer requires it. The tracked drain
  can still wait for a stuck native operation.
- `HotkeyEffectError` uses `EffectFailureCode` and `failure_text` from the
  shared protocol. The effect health bridge still needs static strings.
  Four typed hotkey codes must round-trip through the actual wire spelling.
  Keep the timeout and release diagnostics until all consumers migrate.
- The main shortcut editor uses `useHotkeys` and `set_hotkeys`. The
  shared application mutation path, tray action dispatcher, preferred
  Main or Legacy dashboard and agent access remain intact. No duplicate
  configuration store or new agent command is involved. The read-only
  HTTP queries retain the same data. Shared parsing and dispatch remain in
  `chimera-core/src/client/hotkey`. Keep saved `CMD` and `PLUS`, Linux
  action availability, Script mode, user-provided listener ports and the
  localized error boundary. Recheck these against the next ref parser,
  shared validation and refusal attribution migration. No IPC schema or
  persisted identifier changes.
- `utils/main_thread.rs` follows ref for process thread identity.
  The existing Unix nix dependency enables the process feature for Linux.
  `desktop/main_thread.rs` and `adapters/main_thread.rs` keep the handoff,
  with the cancellation signal chosen by the actual destination. With
  ref's original two files, an accepted task produced
  `Ready(Err(EventLoopLost))` while the shutdown receiver was still
  holding it. The old queue's loss cannot complete a task assigned to
  its replacement. Recheck when ref ties cancellation to the accepting
  queue. See [the panic exit contract](desktop-panic-exit.md) for
  the subsequent integration of the fatal hook with this mechanism.

### Regression contracts

- `hotkey-bindings-authority` loads a valid YAML file in a temporary
  directory through the application actor. The shortcut setter and
  configuration patch must each reject invalid and duplicate shortcuts,
  keep all file bytes and the complete committed state unchanged and
  emit no events on the injected UI and Core ports. An injected mirror
  and a recording client isolate the calls. These do not observe direct
  `Handle::refresh_verge()` calls, WebDriver, cold restart or a real tray.
  The transport keeps localized rejection messages. The independent
  expectation caught `Invalid hotkey: {hotkey}` and a duplicate shortcut
  with the same uninterpolated placeholder in the old locale files.
  Check the real key, entry and action text in all six locales through
  rust-i18n 4.2.4. The typed upstream error retains its original accelerator.
- `hotkey-bindings-drain` drops the last desktop client before partial
  setup cleanup, and races explicit effects cleanup with parent shutdown.
  Assert real tracker completion, no sibling cancellation, one OS call,
  retained operation revision and the injected failure cause. A paused
  Tokio clock and a notification hold the registrar beyond the caller
  bound. Cleanup must remain pending and resolve once without another
  OS call. The other tracker waits have two-second failure bounds.
  The transparent-effect fixture records commands on the test thread.
  Its former fake panicked on the normal Stop during successful teardown,
  the same false pass as the startup fixture. Require no operation during
  the effect and one Stop during cleanup.
- `desktop-main-thread-handoff` uses Tauri's mock runtime and a real
  channel. Poll an accepted task once before running it. The answer
  must remain pending until its actual result or the receiver is dropped.
  Later work must fail after loss. Old-loop stranding, inline execution,
  dropped callbacks and a worker thread's identity are separate cases.
  No task is scheduled on the real window server.

The locked dependency sources checked were global-hotkey 0.8.0,
tauri-plugin-global-shortcut 2.4.0, ractor 0.16.5, Tokio 1.53.3 and
tokio-util 0.7.19. The tests use Cargo's registered library targets.
All files, tasks, channel endpoints and fake registrations belong to the
test runtime. Local diagnostics stay in ignored task logs. No live shortcuts,
host settings, service or privileged execution are needed. Revert the
desktop hotkey change together with its call sites and fixtures to roll back.

## Execution and CI

Run the focused contracts with:

```sh
cargo test --locked --manifest-path backend/Cargo.toml -p chimera -p chimera-core --lib -- hotkey main_thread setup:: client::effects:: failure_text --nocapture
pnpm test:hotkeys
```

The Ubuntu job in `.github/workflows/ci.yaml` includes the frontend parser in
`pnpm test:frontend` and the Rust tests in `pnpm test:backend` when their respective
change filters match.
They are unit tests only; a dedicated macOS desktop run is still required to
claim real global-shortcut registration or callback behavior.
