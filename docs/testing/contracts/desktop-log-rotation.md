# Desktop log size, retention and reload

L2 on `codex/backend-entry-restart-02cbbfbf`. Use clean local
`ref@beddab47874580f81b70664d37dd92d0a626d428` with runtime `9267c866`.
Map nyanpasu package names, target names, translation keys and log prefix
to Chimera. Keep `chimera_lib` as a logging target.

- Copy `utils/init/logging.rs` with `flexi_logger` 0.32.1 as locked by
  ref. Keep startup errors synchronous and flush on explicit shutdown.
  As in ref, if all senders disappear without Finish, keep the worker
  guard alive on the parked reload thread for late process logs. Keep the early migrated level while
  the typed preferences load. Pass the reload sender through `run`, `setup`
  and `build_application_effects` into `TracingLoggerRefresher`. The
  existing effect adapter forwards the shared plan's `LogRotation` until
  the remaining desktop presentation ports move. Reload acceptance means
  queueing. Writer errors can still occur on the logger thread.
- Retain startup diagnostics without pruning until the first configured
  rotation. In pinned `flexi_logger` 0.32.1 the first write initializes
  the writer and runs `state/list_and_cleanup.rs`. Applying the temporary
  default of seven could remove history before a saved value of 14 arrived.
  Open the lazy file with an empty write before swapping sinks to retain
  the old writer on failure. Recheck these two guards when ref changes
  initialization or the writer library.
- `bridge/verge.rs` applies the legacy fields to the current typed
  snapshot on live writes, reserving the defaults for migration.
  `client/application.rs` keeps its own transaction and rollback.
  Revisit this adapter when the legacy route uses typed patches directly.
- Map `application/{mod,preferences,settings_view,system_settings}.rs`
  and `client/effects/{ports,plan}.rs`. Preserve `max_log_files`, add
  `max_log_file_size` in MiB with a missing-field default of 10 and
  regenerate Specta. The writer rotates at a day or the size threshold.
  The existing runtime reader accepts both old and new filenames.
  `chimera-diagnose/src/archive.rs` keeps both with the existing redaction,
  age and byte limits. The writer's retention applies to the new series.
  Do not migrate or delete old files.
- The main logs settings use ref's count and size rows, presets, numeric
  input and toast. Handle save failures at the settings boundary since
  the shared input does not await async commits. Regenerate the slot list
  for the new row and the two tray controls. Carry their field, overlay and motion dependencies.
  Keep the E2E section markers, existing input defaults and menu surface
  for other controls. Leave Core storage sliders, Legacy routes, agent
  access, native grants, JS dependencies and network settings unchanged.
  Revisit the partial menu and input imports with those controls' own
  migrations. Roll back this change as a unit, including lock and bindings.
  A previous writer will resume its own daily format.

Commands used temporary roots on macOS, December 24 nightly rustc with
November 23 nightly Cargo, from `backend/` for Rust and root for pnpm.

```sh
cargo tree --offline -p chimera --depth 1
cargo test --offline --locked -p chimera --lib -- --ignored --exact specta_export::tests::update_typescript_bindings
cargo test --offline --locked -p chimera -p chimera-config -p chimera-core -p chimera-diagnose --lib -- specta_export::tests::typescript_bindings_are_fresh utils::init::logging::tests:: application::tests::max_log_file_size_defaults_for_existing_configurations application::system_settings::tests::every_config_field_has_exactly_one_request_type client::effects::plan::tests::log_level_change_produces_logger_effect client::effects::plan::tests::every_group_field_triggers_its_effect_on_its_own archive::tests::redacts_logs_filters_names_and_retains_five_archives
cargo test --offline --locked -p chimera --lib -- utils::init::logging::tests:: bridge::verge::tests::legacy_language_patch_preserves_typed_log_limits
pnpm generate:data-slots
pnpm typecheck:chimera
pnpm exec tsc --noEmit -p frontend/chimera/tsconfig.json
pnpm exec vitest run --project browser frontend/chimera/tests/log-limits.browser.test.tsx
```

The six locked additions match ref package versions. Twelve Rust checks
passed, including real rotation in a temporary directory, viewer order,
legacy and rotated archive redaction, shutdown flush and binding freshness.
The first UI compile required the matching input end adornment. The
subsequent TypeScript check and the Chromium case passed. After review
seven focused Rust checks passed, including retention of ten seeded files,
reload failure followed by recovery and a legacy language patch preserving
the typed size. The new browser check initially timed out looking for
partial error text. The failure screenshot at 15 seconds showed the saved
10 MiB value after the toast interval. Both Chromium cases passed with
the full message checked on the visible alert. They use a fixture hook.
It does not establish on-disk UI persistence or a live desktop session.
The browser run emitted a PostCSS source warning. No full suite, remote
CI, cross-platform build or host setting change is part of this check.
