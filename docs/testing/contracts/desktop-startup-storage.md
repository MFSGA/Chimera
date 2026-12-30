# Desktop startup storage, migration and logging

## Scope and acceptance

This L2 change continues the [activation contract](secondary-activation-readiness.md)
from Chimera `8dce5e4b`. The process must resolve both roots once, honor the
single-instance result, finish the migration before creating defaults, and
report failures before any client or service starts. Both UIs and the agent
continue to use the same application owners. The CLI must look for the local
endpoint under the selected data root. No new IPC method, migration revision,
scheduled directory move, service installation, CI or host setting is involved.

The pinned submodule is `beddab47874580f81b70664d37dd92d0a626d428`.
The read-only comparison checkout is `02cbbfbfd1b995e76f612bb573e851d298059b29`.
Paths below start at `backend/`. Shared names map from Nyanpasu to Chimera,
including the application name, YAML header and environment prefix.
The runtime submodule remains at `9267c866`.

## Code and retained differences in execution order

### DIFF-STARTUP-ROOTS

- Both references use `nyanpasu-paths/src/{lib,location,unix,windows}.rs`,
  `tauri/src/host_paths.rs::discover`, `startup_failure.rs::discover_paths`
  and `ask_retry_unavailable_dir`. The corresponding Chimera modules use
  `chimera_paths::HostInputs`, `StorageEnvironment`, `ResolvedDir` and
  `PathResolver::discover`. The CLI fills the same inputs in
  `chimera-cli/src/endpoint.rs`. Release variables are
  `CLASH_CHIMERA_CONFIG_DIR` and `CLASH_CHIMERA_DATA_DIR`. Development
  builds insert `DEV_` before the last two words.
- Portable Windows layout takes precedence, then each root uses its environment
  value, the default config directory's `storage-location.yaml`, a Windows
  AppDir value for config only, or the platform default. Only directories
  selected by the location file must already exist. Retry re-reads the
  sources. Exit leaves them untouched. The pinned RFD dialog and five
  bundled translations are used until the newer native dialog is available.
- The E2E build requires both isolated roots. `host_paths::install` freezes
  the GUI's decision for APIs without Tauri state. Remove the adapter and
  `utils/path.rs` projection once existing consumers accept the typed
  resolver directly. Legacy helpers must never rediscover a different pair.
- The reference `nyanpasu-single-instance/src/endpoint/unix.rs` relies
  on descriptor close. A duplicate can keep the advisory lock after
  the owner drops. Chimera's `Claim::drop` unlocks after identity checks
  and socket cleanup. Keep the lock file, the live-owner checks and the
  zero-budget contract. Revisit when upstream handles duplicated descriptors.
- As in `nyanpasu-core/src/client/reconciler/tests/profile_content.rs`,
  the reader needs a fixture-owned directory. The first all-features run
  failed 31 reconciler tests when the fixture called GUI discovery without
  E2E roots. `chimera-core/src/client/core_lifecycle/state.rs::with_host_inputs`
  accepts an owned callback so clones share the same temporary directory.
  Production still supplies `dirs::app_profiles_dir`. The legacy candidate
  check owns its own fixture directory. Keep these fixtures until their
  adapters are replaced by direct profile content sources.
- Main Settings and Legacy Settings call `ipc.rs::set_custom_app_dir`.
  The Windows AppDir adapter follows the fixed-source and overlap checks
  in `nyanpasu-migration/src/relocation/check.rs`. It copies regular files
  under an empty destination and sets AppDir only after completion. A higher
  priority source, an overlapping directory or a linked entry stops the
  operation. A failed copy or registry write can leave files in the new
  directory. Keep the originals and choose another empty directory to retry.
  Replace this adapter when the storage page, move intent, ownership transfer
  and recovery transaction can be ported together. No production code here
  writes a location file or executes a relocation intent.

### DIFF-STARTUP-MIGRATION

- `tauri/src/lib.rs::run` follows the claim with
  `PathResolver::create_base_dirs` and `utils/init/mod.rs::run_pending_migrations`.
  A secondary exits on handoff. Chimera refuses unchecked ownership. The
  existing desktop command `--chimera-internal-migrate` receives both
  absolute roots and its private result file. Retain it until all consumers
  of the versioned outcome protocol can switch together. Mobile uses its
  in-process runner.
- `utils/init/mod.rs::run_migration_command` drains two pipes concurrently
  to one private, atomically replaced `migration.log` under the data root.
  A crash without a valid outcome includes at most 4096 bytes of diagnostics.
  The parent checks the process status and outcome, roots and backup manifest.
  Only a verified snapshot may appear in a recovery report. The parent passes
  that snapshot into setup. Repeating this runner as in upstream setup would
  rewrite migration state and prune backups twice. Recheck when the runner
  can validate without committing or pruning again.
- `chimera-migration/src/runner.rs::has_nothing_to_protect` treats an ordinary
  empty `profiles/` prepared by startup as scaffolding. Nonempty directories,
  files, links and a database still require backup. A read error blocks startup.

### DIFF-STARTUP-LOGGING

- `utils/init/logging.rs::init` attaches the Jobs capture and profiler layer,
  returns the reload sender and capture, and reports writer initialization
  errors. `LoggingShutdown` records startup errors synchronously, including
  at Silent, and drains the worker on bootstrap failure or final exit.
  The ordinary tracing worker retains its bounded shutdown behavior.
- `utils/init/mod.rs::init_config` uses `ProfilesFormat` to stamp the missing
  profiles document. Atomic creation refuses to replace a concurrent write.
  Only after migration may the two compatibility templates be created and
  the legacy logging preferences read. Keep daily rolling files and the
  existing count limit until the settings and log catalog support the
  upstream size-based rotation contract. Remove legacy templates with their
  consumers. No separate business implementation is added for Legacy or agent.

## Reproduction and verification

Every filesystem case owns a temporary root. The process tests use independent
executables and the global logging and resolver fixtures have a 15 second
deadline. They require successful child exit and an explicit completion
marker. Neither test changes the test runner's environment. Failures expose
synthetic file names, the child status or the failed assertion. Keep captured
logs local. Never run these cases against an installed profile.

- At the starting revision, an obstructing file or symlink was replaced by
  directory creation. Both preservation assertions failed. The location
  reader copied from ref also treated a dangling location file as absent.
  Test both before accepting a later upstream directory implementation.
- Preparing the actual startup directories reproduced an unnecessary first
  snapshot. Run the first-install test with `create_base_dirs`, verify the
  revision-4 document, then re-run against the same roots and compare bytes.
  An incomplete or newer config must remain untouched. A malformed legacy
  document must still be present in its verified snapshot.
- With the previous Windows copy options, the selected folder contained
  `current/profiles.yaml`. Reading `profiles.yaml` directly from the
  registered directory failed. The fixture now checks both that file and a
  nested profile before the registry callback. Tests also inject a failed
  callback and prove the original survives. Only the callback is simulated.
- A blocked migration log must stop startup before a child runs. Hard links
  must leave the other file intact and symlinks must be refused. Process
  tests cover both streams, crash handling, tampered backups, initial logging
  failure, live reload and repeated shutdown.
- One E2E feature run failed immediate reclamation. The failing run recorded
  no open descriptors. The separate duplicate-descriptor test reproduced
  delayed release and now verifies the replacement owner keeps exclusivity.
  Ten consecutive runs of the process fixtures passed with eight test
  threads, including the original zero-budget check.

Run from `backend/` with the repository compiler and prepared resources.

```sh
cargo test --offline --locked -p chimera -p chimera-migration -p chimera-paths -p chimera-cli -p chimera-single-instance --lib
cargo test --offline --locked -p chimera -p chimera-migration -p chimera-paths -p chimera-cli -p chimera-single-instance --lib --all-features
cargo test --offline --locked -p chimera-core --lib -- client::core_lifecycle:: client::reconciler::
cargo test --offline --locked -p chimera --lib --features e2e -- host_paths:: desktop:: cmds:: utils::exit:: utils::init:: utils::path:: ipc::tests::custom_app_dir_ startup_failure:: migration_child:: setup::tests:: deep_link startup_window_config
cargo test --offline --locked -p chimera-single-instance --lib
cargo build --locked --offline -p chimera --bin chimera
python3 ../scripts/ci/verify-migration-binary.py "${CARGO_TARGET_DIR:-target}/debug/chimera"
```

On macOS arm64, the five libraries passed 904, 94, 36, 162 and 39 tests
respectively. With all features those five libraries passed 1,247 tests,
including the 31 previously failing cases. Both runs ignored the binding
writer and passed the freshness check. The Core filter passed 191 tests.
The E2E feature selection passed 95 Rust tests. The linked desktop binary
passed six migration scenarios, including the pinned v1.6.1 fixture. The
isolated target used `nightly-2026-12-24` rustc with `nightly-2026-11-23`
Cargo and formatting tools. The repository CI uses `pnpm test:backend`
for the workspace with all features. This local selection covers neither
that whole workspace nor desktop WebDriver interaction, a real Windows
registry change, a physical disk reconnect, or a cold GUI restart.

Rollback by reverting the startup change together with its path and CLI
adapters. Retain both original directories, location settings, logs and
backups. Before launching an older build, confirm that it resolves the
same roots. Older builds do not understand the new location sources.

### Startup follow-up on `57e52507`

L2 on clean `ref@beddab47874580f81b70664d37dd92d0a626d428` and runtime
`9267c866`. The executable lookup, command and reader joins now live in
`utils/init/mod.rs` as in ref. Keep raw bytes for both readers and the
bounded fallback above in place of a second unchecked UTF-8 stderr buffer.
The parent closes its pipe writers before waiting. Both readers finish
before result validation. Keep Chimera's verified backup and failure
adapter until the child protocol converges. In `init_config` use typed
serialization and save errors for stamped profiles while keeping atomic
no-overwrite creation and existing-node checks. Keep `init_legacy_config`
until the two projections no longer need the original defaults.
No frontend, agent, data format or permission changes.

Eight selected checks passed on macOS from `backend` with isolated roots.
The pipe fixture checks both unterminated tails and 16,384 lines per
stream. The other cases cover verified recovery, startup gates and
explicit logging shutdown. No live user migration, mobile, Windows,
Linux or desktop E2E run. Revert the startup changes together to roll
back the code. Do not undo user migrations.

```sh
cargo test --offline --locked -p chimera --lib -- utils::init::tests::migration_output::migration_drains utils::init::tests::blocked_migration_log utils::init::tests::default_config_initialization utils::init::tests::a_dangling_profiles_link utils::init::logging::tests::startup_reload_and_shutdown_flush_the_live_writer migration_child::process_tests::real_child
```
