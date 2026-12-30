# Desktop startup reporters and script storage

L2. Base 840de79a, read-only ref beddab47874580f81b70664d37dd92d0a626d428,
runtime 9267c866. Follow the desktop launch through pending migrations,
configuration defaults and opening the script database in setup. Preserve
existing data, failure details, main and legacy UI, agent APIs and E2E roots.
No script language bindings, changes to script permissions, IPC schema,
migration revisions, host services, CI or release settings.

## Mapping and acceptance

- tauri/src/utils/init/mod.rs starts migrate --result-file before defaults.
  cmds/migrate.rs takes only the startup subset. Keep migration_child.rs for
  existing callers, private result validation, bounded diagnostics and checked
  backup manifests. The config and data roots are inherited from the primary
  after relocation. Environment checks prevent accidental mismatch and do
  not authenticate a process. Do not enable force, version selection or manual
  migrations via this entry. Keep non-truncating safe log handling and atomic
  no-replace profile creation, including the legacy default documents, until
  their readers can consume typed config alone.
- startup_failure.rs owns Report::input, show, show_with and run_child.
  cmds/startup_failed.rs uses the independent Slint window. Preserve the
  1 MiB limits on both sides, stage-specific native fallback and verified
  backups. Mobile keeps native presentation. Keep the original reporter
  flags until older launchers are retired.
- cmds/panic_dialog.rs consumes the shared PanicDetails after bounded JSON
  decoding. Start diagnosis only after decoding succeeds. Keep the report
  visible when paths are unavailable. utils/collect.rs shares diagnose with
  the existing local report command. The desktop facade uses synchronous
  get_app_config and the current application.yaml reader uses plain YAML.
  Switch to ApplicationFormat with the stamped application migration.
  A crash can now create a local archive under logs/diagnostics. No automatic
  upload. Keep the existing manual report API and the sole Chimera issue
  template. The manual report-issue stream is outside this pass.
- nyanpasu-config and nyanpasu-core src/script_storage.rs map to the same
  files in chimera-config and chimera-core. Use the existing core redb_ext
  import. setup.rs opens script-storage.redb with the resolved data path,
  reports its exact path on failure and passes the owner to the current
  tauri/src/client/mod.rs facade. Script extension factories, revision
  notifications and management UI are still pending. No new script access
  is enabled by opening the store. Move ownership with the shared client
  when the desktop facade converges.

## Focused verification

Run from backend with temporary config, data and temporary directories.

```sh
cargo test --locked --offline -p chimera-config -p chimera-core -p chimera --lib -- script_storage::tests cmds::startup_failed::tests cmds::panic_dialog::tests startup_reporter::tests utils::init::tests migration_child::process_tests::real_child startup_failure::tests::jobs_and_user occupied_application_storage occupied_script_storage
```

Fixture subprocesses exercise argument parsing, database ownership, migration
success, failure and abnormal exit. Reporter callbacks exercise the payload
and localization without showing windows. No live crash, user data, desktop
E2E, archive collection or Windows/Linux execution. Revert the patch to return
to the previous startup and native dialogs. Leave script-storage.redb and
any preserved evidence intact. No schema downgrade or deletion is required.
