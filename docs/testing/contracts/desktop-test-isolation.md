# Isolation for desktop tests that use the legacy facade

## Scope

L2 on `bf022e8a`. Keep the actual legacy mirror writes and the two-window
notification test, confine test files to their owners, and clean up on
failure. No new runtime API, directory layout, migration, authorization,
CI job, service change or mutation of installed user files is part of
this fix. Roll back the fixtures as a group only on a disposable OS
account or VM. With the old lookup, providing both overrides could
still read the default location file to report shadowed sources.
A portable layout can also take precedence over the environment.

## Why the paths differ

- The read-only baseline is `ref@beddab47874580f81b70664d37dd92d0a626d428`.
  In `backend/tauri/src/host_paths.rs`, keep the upstream `discover`
  boundary and the local process resolver shared by legacy consumers.
  The extra `current` lookup must prefer an installed pair. Only in
  unit tests without that pair, give each thread its own `TempDir`.
  An operation spanning threads that needs shared state must inject its
  resolver. This fallback does not isolate in-memory singletons.
  `utils/dirs.rs` must initialize profiles and logs for each such root.
  Production retains its process-wide initialization and discovery.
- `config/profile/profiles.rs` only exists in the retained compatibility
  layer. Run the seven transaction tests by default. Check the exact
  materialized bytes and the actual profiles path before commit. Remove
  both unsafe process environment changes. They only supplied one root
  and could interfere with unrelated test threads.
- Ref's `backend/nyanpasu-migration/src/runner.rs::runner_with_store`
  keeps the temporary directory after the test returns. The same helper
  in `backend/tauri/src/core/migration/runner.rs` left a recorded skipped
  migration on disk. Pass the guarded path from the single caller and
  close the directory after checking the skipped step. Recompare when
  ref releases that directory.
- In `ipc/system/os.rs` keep the [Main and Legacy notification
  test](desktop-app-entry.md). The pinned Tauri 2.12.5
  `src/test/mock_runtime.rs` removes runtime windows without delivering
  the `Destroyed` event that `src/app.rs` uses for manager cleanup.
  Unmanaging live state is unsafe. The mock window test now runs as an
  exact child, checks that the real compatibility file was saved and
  awaits the recorded core stop. No native window or proxy is involved.

## Evidence and cleanup

Before the fix the single window test passed and left a temporary
`rpc-test-storage.redb`. With explicit disposable environment overrides
it wrote `chimera-config.yaml` directly to the supplied config root.
The existing client tests also wrote `clash-guard-overrides.yaml`.
Before those overrides were supplied, timestamps of the corresponding
installed mirrors matched the two test runs. No earlier byte comparison
was available. The impact on their contents is unknown. No recovery
was attempted by copying test data or guessing settings.

In a child process, place config and data sentinels directly below the
parent's working directory. Pass the three supported pairs of environment
variables. The sentinels must remain absent. The two worker threads must
resolve distinct pairs below the temporary root, write and read their own
fixtures, and join. This and the switch test failed against the old
lookup. The migration test passed but the isolated run found its file.

`desktop/test_process.rs` and `tests/support/mod.rs` capture diagnostics
and require an exact selection, exit code and completion marker.
Tokio 1.53.3 `process::Child::kill` waits for termination. On timeout
kill the child before closing the parent directory with tempfile 3.27.0
`TempDir::close`. Keep the exit, child cleanup, root checks and directory
cleanup in the same failure. An external local harness exercised a wrong
exit, missing marker, stalled child and missing executable against the
actual helper. All four retained the cause and left the test root empty.

From `backend`, run on macOS with disposable config and data overrides
for `CLASH_CHIMERA`, `CLASH_CHIMERA_DEV` and `CHIMERA_E2E` and a private
temporary directory. Keep that directory short enough for the widget
socket. A longer prefix produced `NameTooLong` in the first grouped run.
Under `/private/tmp`, the negative formatting case failed with all
three HOME choices. Prettier 3.10.0 `--file-info` reported `ignored`
and `--write` returned 0 without checking the invalid configuration.
The CLI reads `backend/tauri/.gitignore` including `tmp/` and skips
ignored writes before resolving options (`internal/legacy-cli.mjs`).
Keep the sample beside the real bindings as in the freshness check.
The upstream `specta_export.rs` writes directly to its destinations.
Chimera retains the check that failure leaves the old file intact and
removes the staging directory. Recheck this fixture if the generator
changes. Keep the same formatter, ignore rules and assertions. Run
`cargo test --offline --locked -p chimera --lib specta_export::tests`
with a fresh temporary root below `/private/tmp` on macOS.

```sh
cargo test --offline --locked -p chimera --lib -- ipc::system::os:: host_paths:: config::profile::profiles:: core::migration::runner:: client::tests:: widget::tests::a_real_channel_ failed_formatting_keeps_the_ --nocapture
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics
```

Repeat both with `--all-features` before any argument separator.
The focused runs passed 76 and 80 tests. Six separate executions of
the five isolation, switch, transaction and migration cases passed 30
checks with no files left. The twelve-package library runs passed
2338 and 2343 tests respectively, with five ignored in each run.
`pnpm test:backend` in `.github/workflows/ci.yaml` selects the workspace
with all features when that job runs. This local selection does not
cover the whole workspace, remote CI, native GUI, Windows or Linux.
