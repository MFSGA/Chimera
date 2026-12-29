# Explicit core start and stop across boots

L2 on the backend alignment branch, pinned to clean
`ref@beddab47874580f81b70664d37dd92d0a626d428`. The user can explicitly stop
the core and have it stay stopped on the next app launch. An explicit start
restores the running preference. Normal shutdown, saving preferences and a
retry do not write the start/stop choice. Old configurations still run by
default. No new screen, schema rewrite, shell authority, CLI syntax, host
changes, CI or releases.

## Mapping

- Map the reference config's `CoreRunIntent`, serialized
  `core_run_intent`, default and settings view to the matching files in
  `chimera-config/src/application`. Keep the local optional patch annotation
  for Specta. The field does not affect the runtime build identity.
  Preferences and system requests reject it. The desktop general patch and
  the shared mutation facade also reject attempts to write it.
- Port `nyanpasu-core/src/client/core_run_intent.rs` and
  `reconciler/ports.rs::CoreRunIntentStore` into `chimera-core` with the
  existing serialized application owner (`patch_typed` and anyhow errors).
  Skip redundant writes. Use that same owner in production and fixtures.
- The reference `reconciler/mod.rs` seeds `RunIntent`. Here the matching
  owner lives in `client/reconciler/{composition,client,actor,actor_state}`.
  The equivalent of the reference plan's stopped branch is in
  `startup_executor`. Keep Local and Service ownership checks and retirement,
  skip receipt reuse and application for stopped intent, and report Inactive
  only after observing Stopped. The normal source dispatcher already holds
  automatic reconciliation while stopped. The compatibility inline apply in
  `source_transaction` must also keep the committed source without a restart.
- As in `reconciler/workflow.rs` and `plan.rs`, daemon maintenance
  still confirms readiness or shutdown, but does not require a running
  core when stopped. A blocked startup can re-check ownership. The
  worker receives the mailbox's current run choice on every dispatch.
  An installed binary that owes a restart resumes the live session only.
  Remove the per-round snapshot when the worker and planner share the
  reference workflow object.
- The reference `workflow::execute` saves explicit start/stop on a successful
  round. Chimera observes the result after joining the worker. `Round`
  writes only confirmed start/stop evidence before the mailbox response.
  Failed persistence returns an error and leaves the actual operation's
  result observable. As in ref, a failed write can leave the current session
  and the next boot with different intent. The administrative client checks
  the matching operation ID in the existing bounded round history. A missing
  observation or unresolved result is an error. Revisit this adapter when
  command replies carry the upstream typed reports.
- Adopt `commands/system/core.rs::{restart_sidecar,stop_core}` with local
  result types. The first now links the existing System Write catalog entry
  for desktop, HTTP and local. The latter requires System Write on desktop
  and local only. Keep existing authentication, admission, capability checks,
  audit and app lifecycle cleanup. Generate the stop row using
  `CHIMERA_RPC_COMMAND=stop_core` and `export_new_shared_rpc_command`, and
  desktop bindings using `specta_export::tests::update_typescript_bindings`.
  Desktop and tray restarts use the explicit request. Main, Legacy and
  agent-driven configuration refreshes retain the automatic path on the
  same reconciler. Keep Chimera Client, Service and the legacy UI.

## Focused acceptance

Run the following Rust library filters with the locked workspace and
temporary config, data and temporary-file roots. Use no installed settings,
live core or Service. The persistence fixture creates a fresh application
actor and reconciler on each boot with one temporary `application.yaml`,
a no-op legacy mirror, fake endpoints, a matching runtime receipt and
refused elevation. It checks both live state and a separate file read after
shutdown. The first port still rebuilt once when switching the test core
during boot two. The guard on the compatibility apply preserves the saved
choice and keeps the rebuild count at zero until explicit start.

- `chimera-config` checks the missing-field default and the complete request
  partition and refusal lists. `chimera-core` checks runtime identity and
  explicit-only resume.
- `chimera-rpc-macro`, `chimera-rpc-protocol` and `chimera-rpc` check table
  freshness, target sets and actual handler admission. The registry's
  `linked` check only proves a handler exists. Require HTTP to return
  unsupported from `neutral_handler` while desktop and local resolve.
- `chimera` runs `stop_core_intent_persists_across_restarts_and_resumes_only_on_explicit_start`,
  `stop_returning_ok_without_stopped_proof_remains_waiting`, the existing
  success and failure UI notification cases, the desktop patch guard and
  generated binding freshness. Temporary fixtures are dropped after use.
  No native desktop restart, installed proxy, privileged actions, live
  transports or platform matrix are claimed.

Independent review identified three missed lifecycle paths. The focused
fixtures exercise all four daemon transitions, an initially unreadable
owner followed by recovery, delayed recovery after stop, and an installed
binary with a restart owed. The first binary check expected a second apply.
The fixture deliberately reports a Service owner while policy prefers Local,
so the correct evidence of a resumed session is the typed `HandBackToLocal`
handoff requirement. A skipped reconcile would incorrectly return success.
The saved preference must remain `Stopped`.

Revert the unit with both generated files to roll back. Older builds ignore
the new key and resume their default startup policy. Stop the app before a
downgrade and account for possible auto-start. L3 changes and any replacement
of the lifecycle architecture need separate approval.
