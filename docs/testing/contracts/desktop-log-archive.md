# Log archive delivery

## Goal and boundaries

L2 at `ref@beddab47874580f81b70664d37dd92d0a626d428`. The declared HTTP
download used to return `unsupported` after admission. A desktop export used
the full environment report and returned a local path. Use the reference
archive-only pipeline for both and leave environment reporting independent.

- Map `nyanpasu-rpc/src/commands/archive.rs` to `chimera-rpc` in full, including
  `home`, `write_core` and `logs_archive`. Add the matching resource declaration
  in `commands/logs/app.rs`. Keep the exact existing catalog row. In
  `http/routes.rs`, retain the separate sensitive-response check after route
  admission and client nonce validation. Stream the ZIP under the existing
  audit phases. Response preparation cannot confirm delivery.
- Map `nyanpasu-core/src/client/logs.rs::export_core_logs` to the shared
  `ChimeraClient`. Forward through the existing `CoreLogReader` so the live
  observer owns export and its error projection. Retain old and rotating
  filename support, size and age bounds, redaction and archive retention.
  An opaque URL can still reveal information. Keep the download sensitive.
- Desktop `ipc/system/os.rs::collect_logs` uses the same shared client through
  the shell wrapper. Specta now returns unit instead of a host path. Main help,
  debug tools and the Legacy action use the native save dialog. A successful
  command schedules the dialog. The upstream callback logs copy errors and
  accepts cancellation. No caller claims a file has been saved.
- Map the upstream platform browser adapter to `interface/src/ipc/rpc-transport/runtime.ts`.
  The current browser uses a separate log page, so its download control lives
  there until the shared header is available. Both read and write permissions
  on logs are required. No principal, role, grant, agent tool or service changes.

## Focused checks

Run in `backend/` with test-owned temporary roots

```sh
cargo test --offline --locked -p chimera --lib -- --ignored --exact specta_export::tests::update_typescript_bindings
cargo test --offline --locked -p chimera --lib -- client::tests::log_archive_requires_sensitive_access_and_streams_redacted_app_and_core_logs specta_export::tests::typescript_bindings_are_fresh
cargo test --offline --locked -p chimera-rpc-macro --lib -- resource_table::shared_resource_rows_match_existing_catalog
```

The in-process route test uses the reference registry ZIP assertions, an
isolated recording client, a real temporary Redb store and synthetic records.
It checks the log root before writing. A Viewer must receive 403 before any
archive is created. An Admin request must prepare an attachment within 10 s.
The test reads the streamed ZIP and checks both log bodies for redaction, a
preserved record and the report entry. The prior handler would fail the 200
assertion. Authentication is injected as an Axum extension. No live server,
real credentials, personal logs, desktop clicks, native save, restart or
cross-platform run. Shutdown requests stop the client and the test awaits its
tasks. The isolated launcher reported no remaining temporary entries.

The route, binding freshness and catalog checks passed on macOS, as did
`pnpm lint:frontend-boundaries`. Cargo resolved existing locked packages
offline. No external package version changed. Roll back this unit with
bindings and lockfile while retaining logs and previous exports. Changes to
permission policy, host settings or L3 areas require separate approval.
