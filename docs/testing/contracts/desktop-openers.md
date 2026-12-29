# Desktop file, profile and directory openers

## Scope and reference

L2, based on `9f8e9cab` and the clean local `ref` at `beddab47874580f81b70664d37dd92d0a626d428`. The runtime stays at `9267c866`. Match the native opener inventory and call path. Preserve Chimera branding and both UI entry points, the typed IPC contract, permissions, validation and saved preferences. No browser or agent grants, migration, backup, update policy, CI or host changes.

- Copy `open_app_config_dir`, `open_app_data_dir`, `open_logs_dir`, `open_that` and `open_web_url` from `ref/backend/tauri/src/ipc/system/os.rs`. Move `open_core_dir` to the matching `ipc/system/core.rs`. Native tray and direct typed commands call the same implementations. The web UI link uses the upstream URL command with the existing formatted URL.
- Reuse the managed shared `chimera_core::client::ChimeraClient` for `view_profile`, `open_profile` and `set_profile_file_opener`. Resolve by UID, preserve the tested local missing-file diagnostic and the synchronous config read. The setter validates the program before the shared transaction. Only the desktop inventory admits it. HTTP and local RPC reject the known method as unsupported. Keep the generic patch rejection.
- The legacy typed setter converts the full receipt in Rust before serialization. The shared receipt is output-only and its degradation type differs from the desktop Specta type. Remove the adapter when the receipt types converge. Do not create a second settings transaction.
- Map `ref/frontend/rpc/src/rpc-bindings.ts` and `ref/frontend/query/src/query-bindings.ts` to the native transport and query descriptors under `frontend/interface/src/ipc`. Use the same named UID input for reveal and open. Main, Legacy and the tray use the new native directory methods. Existing typed IPC names remain available to other callers. Keep the shared path buttons' promise rejection handling for log collection.

## Checks and limits

On macOS, with temporary application data and `cargo test --offline --locked`, export `open_profile` and `set_profile_file_opener` with the existing additive generator. The `chimera-rpc-macro` check `migrated_native_rows_match_existing_catalog` passed. A first compile exposed the output-only receipt. The typed projection and the local IPC error conversion resolved the build errors.

```sh
cargo test --offline --locked -p chimera --lib -- specta_export::tests::typescript_bindings_are_fresh migrated_native_commands_are_desktop_only profile_editor_command_is_unavailable_over_http_and_local missing_profile_view_reports_profile_identity_and_path generic_settings_patch_rejects_the_desktop_file_opener
pnpm lint:frontend-boundaries
pnpm typecheck:chimera
```

Run Cargo from `backend` with isolated paths and pnpm from the workspace root. Five focused tests and both frontend checks passed. The checks cover generated signatures, registration, rejection and missing files. No OS file manager, editor, URL, live settings change or desktop E2E was exercised. Revert this unit to restore the previous handlers and UI adapters, leaving stored preferences intact.
