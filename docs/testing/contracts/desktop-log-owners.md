# Shared application, service and frontend log owners

## Scope

L2 direct port from clean `ref@beddab47874580f81b70664d37dd92d0a626d428`.
Keep one application client, the current stream reader, the Service transport,
RPC grants and UI shapes. No persisted migration, service installation, new
account privileges, remote listener or release changes.

- Map `nyanpasu-core/src/client/logs.rs` to `chimera-core` with
  `NyanpasuClient` → `ChimeraClient` and the product crate and log prefixes.
  All 17 non-test functions match after branding. `LoggingSetup` contains the
  existing store, file source, clock, service and frontend ports. The test
  constructor accepts an injected core store to avoid a second database.
- Move the reference setup block into `tauri/src/setup.rs`. The existing
  composition and facade files hold the corresponding client fields. The
  runtime starts streams, application log service and its tracked stop
  before the effects actor. Failure to open core storage keeps the existing
  unavailable-store fallback. The app log actor can no longer fail silently.
  Continue using the existing shared local IPC client's cloned handle.
  As in the reference, verify Service log protocol support when listing files.
  Opening a session then uses the owned Service request directly.
- Main, Legacy, shared RPC and local disconnect now call the same log session
  methods. `commands/logs/app.rs` keeps local RPC attribute syntax and
  `anyhow::Result<()>` for the frontend acknowledgement. Keep the shell's
  generated desktop wrappers until native registration converges.
- `frontend_events.rs` retains route query removal and extra field redaction.
  Desktop reports go to the same injected sink. Browser reporting starts
  after discovery confirms `report_frontend_events` and log write permission.
  Use the existing session-owned transport. Dispose the old reporter on gate
  cleanup, exclude queued work from earlier sessions and check the principal
  marker before delivery. Keep these adapters while browser composition
  remains separate. The agent uses existing grants. No new agent tool.

## Focused verification

From `backend/` with isolated roots

```sh
cargo test --offline --locked -p chimera -p chimera-core -p chimera-rpc-macro --lib -- client::tests::shared_rpc_log_sessions_keep_transport_owner_and_summary_privacy client::tests::log_archive_requires_sensitive_access_and_streams_redacted_app_and_core_logs client::logs::tests:: client::frontend_events::tests::report_writes_each_event_and_one_dropped_record_for_the_owner resource_table::shared_resource_rows_match_existing_catalog specta_export::tests::typescript_bindings_are_fresh
cargo test --offline --locked -p chimera --lib -- --ignored --exact specta_export::tests::update_typescript_bindings
cargo test --offline --locked -p chimera -p chimera-core -p chimera-rpc-macro --lib -- client::logs::tests:: client::frontend_events::tests::report_writes_each_event_and_one_dropped_record_for_the_owner resource_table::shared_resource_rows_match_existing_catalog specta_export::tests::typescript_bindings_are_fresh
cargo test --offline --locked -p chimera --lib -- --exact client::tests::frontend_reports_require_log_write_and_a_valid_batch
```

First run passed session ownership, summary privacy and ZIP delivery, then
stopped on the stale binding check. Regeneration changed the client name in
the `QueryLogSummary` doc comment only. The five remaining checks passed
including freshness, resource rows, summary projection and the frontend
sink. A separate registry fixture uses an injected HTTP caller and the
reference's synthetic event. It verifies Operator refusal, Admin success
and rejection of malformed input. It stops the client and awaits its tasks.
The independent review identified the existing exact RPC list as another
consumer of the new link. It now requires the reporter by name and exactly
124 handlers. The focused inventory check also passed

```sh
cargo test --offline --locked -p chimera-rpc --lib -- --exact registry::tests::linked_declarations_match_the_resource_table_and_unlinked_commands_stay_known
```

No residual temporary entries were observed.

`pnpm exec vitest run frontend/chimera/tests/browser-rpc-session.test.ts frontend/chimera/tests/error-reporting-reporter.test.ts` passed 18 tests.
`pnpm lint:frontend-boundaries` passed. These validate local components,
sessions and batching. They do not exercise a live browser login or report,
installed service, native UI, other operating systems or a production
startup failure. No broad rerun. Roll back this unit including its binding
comment without changing user logs. Stop for approval before any change to
the authorization model, ownership boundary, host settings or L3 areas.
