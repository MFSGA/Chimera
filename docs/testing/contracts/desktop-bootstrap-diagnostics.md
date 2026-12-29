# Desktop bootstrap diagnostics

This L2 change follows [startup storage](desktop-startup-storage.md) on
Chimera `ce536e87` (remote master at `a29ce103`). The clean local baseline is
`beddab47874580f81b70664d37dd92d0a626d428`. The supplemental checkout
`02cbbfbfd1b995e76f612bb573e851d298059b29` and runtime `9267c866` stay
read-only. Paths are relative to `backend/tauri/`.

## Expected behavior

- Before building Tauri, `src/lib.rs::run` reports an unresolved install directory
  with the available path. A broken fixed WebView2 installation gets the
  matching portable or installed repair instructions. These paths use
  `src/startup_failure.rs::{show_one_shot,one_shot_message}` and stop before
  the client, Service, agent or either window can be started. Keep the
  synchronous failure record even at Silent and drain before returning.
- `src/bundle.rs::{resolve,compiled_metadata,is_portable,fixed_runtime_dir}`
  follow the pinned implementation. Installed packages may still use a working
  system WebView2. Fixed runtime updater keys, URLs and the handled setup error
  remain compatible with Chimera until its published feeds change. No change
  to the updater, signing, CI, packaging, stored profiles or host settings.
- `src/cmds/startup_failed.rs::{show,read_and_show,text}` consumes the report
  through EOF. The parent supplies its language using `startup-failed --language`.
  The standalone command defaults to the system language and the original
  internal flag still accepts no arguments. Both precede path discovery.
  Six `locales/*.json` files carry the reference startup messages.
  The shared catalog differs only by the product name. The parent supplies
  the product version and commit from `BUILD_INFO` for both constructors.
- Additional Chimera labels cover unlocated client failures and verified
  backups. A directory alone must not be described as a specific file.
  A backup is advertised only after the original manifest check. Generic
  `BuildManager` errors are still internal failures. The reference
  `CoreRuntimeDirectory` recovery suggests removal and is intentionally
  unused until the manager can identify a safe, dedicated runtime path.
- The native dialog still consumes the startup stage, revision diagnostics,
  verified backup root when present, and the existing bounded JSON report.
  Keep those fields and a 1 MiB limit until the shared reporter covers both.
  Do not infer that a backup exists. RFD does not implement the reference
  crash reporter's folder or clipboard controls. Mobile uses in-process text.
  No changes to shared UI or agent commands.

## Evidence and rollback

On macOS with Rust nightly 2026-12-24 and Cargo nightly 2026-11-23, run
the following in `backend/`. These are compiled library and temporary
directory tests. The source of truth for localized text is the pinned
catalog, for file effects the test's isolated directory. A raw localization
key, swapped recovery message, wrong language, accepted oversized report,
unverified backup path or unflushed startup failure must fail a check.

```sh
cargo test --offline --locked -p chimera --lib -- startup_failure:: startup_reporter:: cmds:: bundle:: setup::tests:: utils::init::logging:: migration_child::
```

The focused run passed 65 tests, including isolated child processes.
No real Windows installation, native
dialog, desktop E2E, mobile execution, service operation or network change
is covered. Revert this change together with its catalogs and command
adapter to restore the previous presentation. No data rollback is required.
