# Shared client settings and updates

L2, based on 0ff25155 and local ref beddab47874580f81b70664d37dd92d0a626d428.
Follow desktop setup into backend/{nyanpasu,chimera}-core/src/client/mod.rs
and backend/{nyanpasu,chimera}-rpc/src/commands/settings/{app,clash}.rs.
The client owns both settings projections. RPC exposure and sensitive config
permissions stay unchanged. Keep synchronous full reads until synchronous
consumers migrate. Keep explicit unavailable errors until every composition
provides the updater, metadata and changelog transport. The profile operations
helper moved with its parent and still needs separate alignment.

The isolated client fixture compares both serialized settings views against
the existing typed conversions and checks missing updater handling. Check stale
downloads and RPC redaction separately. Run from backend with temporary data
and config directories.

```sh
cargo test --offline --locked -p chimera-core -p chimera-rpc --lib -- sensitive_values_require_full_visibility_on_the_called_resource shared_facade_owns_real_handles_and_weak_reference_does_not_extend_lifetime changing_channel_during_download_cancels_stale_result_then_checks_new_settings
```

These unit checks do not exercise UI, agent, real updates or network access.
No schema, permission, release or host changes. Revert this commit as a unit
to restore the former module layout and RPC conversions.
