# Startup owners, paths and partial failure

## Scope

This L2 change starts at `f6e856a5`. The local reference is
`beddab47874580f81b70664d37dd92d0a626d428` with a clean checkout.
Chimera runtime `9267c866` stays pinned. Keep Chimera application IDs,
paths, package and executable names, its supported core choices and
service, existing startup migration, both UI entry points, E2E and the
agent. No user data migration, public IPC or schema change, privileged
action, network setting, package update, release, workflow or history
change. Reverting this change restores the prior setup code. Keep the
previous backup and database formats. Do not move files between roots.

## Reference mapping

- `tauri/src/lib.rs` calls `setup::run_setup` with a typed failure and
  a `StartupFailureHost`. The callback no longer has to share a captured
  error with setup. The migration child still runs before Tauri. The
  callback receives only a verified backup and does not run migrations
  a second time. Chimera still notifies the single-instance exit boundary.
- `tauri/src/setup.rs` uses the same `start_runtime_owners` in production
  and tests. The call is inside one Tauri runtime entry. Spawn Core first,
  retain it before starting Service, attach the shutdown drain, then open
  Jobs with the resolved path. Use the ref restart budget of three.
  The duplicate-start check remains in the helper. The production path
  also refuses a duplicate before building local control. Chimera still
  uses its desktop shutdown helper, service consent and monitor adapter
  and a separately drained control executor. The executor is retained
  before forwarding a failed spawn result. Once the client is managed
  the exit path selects the client instead of the partial owners.
- Compared after `nyanpasu_` to `chimera_` and `Nyanpasu` to `Chimera`,
  the function signatures and bodies of `run_setup`, `request_shutdown`
  and `hotkey_action_pump` are identical. The pump runs in the shared
  `track_until_shutdown`. The subsequent [desktop hotkey change](hotkey-bindings.md)
  also registers the actor for shutdown and retains the effects reply.
- `nyanpasu-core/src/actor_v2/local_host.rs` maps to the matching
  `chimera-core` path. Pass `chimera_paths::PathResolver` instead of
  rebuilding `LocalHostPaths`. Read `runtime_dir` and `core_working_dir`
  directly. `client/runtime.rs::RuntimePaths::from_resolver` is copied into
  `client/runtime/paths.rs`. Both Core and the candidate transaction
  use the same resolver. Keep typed config precedence over legacy core
  selection and the existing macOS DNS implementation. The local runtime
  lacks the pinned ref's lifetime option, separate native resource root
  and platform DNS builder. Revisit these after a reviewed runtime update.
- `ClientSetupArgs` takes one resolver. Load storage through the same
  `Storage::try_new` after migration and pass it into the client. Keep
  path overrides for observers, runtime files, Jobs, cache, PAC and
  traffic. The old profile file service still takes a projection of the
  config and data roots. Keep that adapter until its constructor is
  migrated. `TrafficOwnerFactory` is the existing shared factory contract.
  A failed optional traffic directory setup disables recording only.
- `tauri/src/startup_failure.rs::StartupFailure::from_setup` preserves
  typed causes and classifies the failed stage. The old core selector
  can fail while reading user config. Prefer its actual file and preserve
  permission, busy and schema diagnostics. Use the resolved control
  directory for manager setup if no more specific path is known. Carry
  the real path of a contested lock or unsafe artifact. Legacy client
  and local RPC setup still return `anyhow::Error`. Hotkey setup now
  has a typed desktop error. Keep the top
  cause downcastable at this boundary until those ports have typed
  errors. `Report::for_setup` uses the log override and checks backup
  availability before advertising recovery.
- Keep `utils/exit.rs::drain_shutdown_owners` as the sole shutdown
  selector. The tests call the production function. `setup_tests.rs`
  ports the reference endpoint, service, failure host and held Jobs
  database test. A test-owned redb handle holds the configured override
  while startup runs. The dialog and retain precede exit. The owner that
  needs the event loop receives an answer and Service releases its
  endpoint before Core stops. Assert closure of the status channel
  and reopen the database. A separate test verifies the ordinary
  storage lock with no corruption quarantine.

## Evidence and exceptions

The old startup calls selected `config/runtime/clash-config.yaml`,
`config/runtime/.candidates`, `data/jobs.redb` and `data/cache/pac.js`
despite injected overrides for all four. These are temporary-root
observations. The normal desktop entry does not configure these overrides.
The regression now checks candidate creation, the selected runtime
root, a real Jobs database under the override and private recording
storage. The [hotkey follow-up](hotkey-bindings.md) also checks the PAC
constructor argument without starting a PAC server.

With the former `open_traffic_store` implementation, the test created a
traffic directory link to a test-owned directory with mode `0750`.
After opening the store the target had mode `0700` (448 decimal, expected
488). Ref also sets permissions by path. Reject a link or reparse point
before securing the directory. On Linux and macOS use a directory handle
opened with `O_DIRECTORY | O_NOFOLLOW` and change permissions on that
handle. Retain the reference Windows ACL call after inspecting the path.
The Windows check is path based and the desktop root must be trusted.
Do not claim protection from concurrent replacement of parent directories.
Recheck against ref once its recording path rejects aliases.

The initial owner check printed eight passes. With `--nocapture` the
stopped endpoint panicked at the two calls from `stop_and_confirm`.
A closed mailbox alone could mask this in the test runner. Reuse the
reference endpoint, complete a Stop with its requested operation ID,
and verify on the test thread that there was no command before shutdown
and exactly one Stop afterward. Both tests observe the real actor, with
no daemon, system proxy, global shortcut or core process started.

`redb` 4.4.0 documents its exclusive database handle in `src/db.rs`.
The test follows the locked `ractor` 0.16.5 drain, `tokio-util` 0.7.19
task tracker, `tokio` 1.53.3 reply channels and Tauri 2.12.5 runtime
sources. The failure host records the presentation request. This is
an actor, filesystem and runtime fixture. There is no WebDriver
interaction, real native dialog, OS daemon, Windows session shutdown
or Main, Legacy or agent end-to-end evidence here.

## Verification

Use the [job owner contract](desktop-jobs.md) for the isolated toolchain
and build directory. Run from `backend/`.

```sh
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths --no-fail-fast -- setup::tests:: setup::actor_tests:: startup_failure::tests:: actor_v2::local_host:: actor_v2::local_runtime:: core::storage::tests:: utils::exit::tests:: client::runtime::paths:: --test-threads=4 --nocapture
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -- setup::actor_tests:: setup::tests::jobs_failure_after --nocapture --test-threads=1
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths --all-features
cargo build --offline --locked -p chimera --bin chimera
python3 ../scripts/ci/verify-migration-binary.py "$CARGO_TARGET_DIR/debug/chimera"
```

The ten library targets passed 2,277 default and 2,289 all-features
tests. Five tests were ignored in each run as detailed in the job
owner contract. The final 97 focused tests with output capture disabled
had no panic messages. The linked macOS arm64 debug desktop binary
passed six migration scenarios using disposable roots. These covered
fresh and repeated startup, the genuine v1.6.1 fixture with two verified
backup files, malformed input, a newer schema, occupied or missing
result destinations and a symlink result. Compilation produced warnings
including a linker unwind-table warning. No distribution build was
made and no desktop binary was installed.
