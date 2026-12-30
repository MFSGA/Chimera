# Shared storage relocation and backups

L2 on e54ff2a1 against local ref beddab47874580f81b70664d37dd92d0a626d428.
Map backend/nyanpasu-{migration,core} to backend/chimera-{migration,core}.
Keep the desktop setup resolver as the source for client/storage.rs.

- migration/src/backup/mod.rs adds 15 writer functions. Re-export the existing
  contracts::storage::StorageSnapshot so the live redb owner satisfies the
  upstream interface without a second adapter or database. The desktop
  writer remains active for verified manifests and active partial protection.
- migration/src/relocation adds 76 functions for preflight, intent, planning,
  copy, verification, location commit, retry and cleanup. Map the temporary
  write probe, fixture app name and derived environment variable to Chimera.
- core/src/client/storage.rs adds eight functions. Only check_storage_relocation
  differs after branding. The required service actor can publish Unknown
  while its raw fallback still says NotInstalled. Require the matching
  NotInstalled phase before accepting that value for relocation.

This is a library port. No UI, RPC, agent or startup activation. Do not rely
on the desktop to consume scheduled moves yet. The upstream child handoff in
tauri/src/lib.rs precedes migrations and setup. Integrating it requires coordinating
single-instance ownership, re-resolving paths and checking recovery with a real
restart. Keep the upstream writer separate from active desktop backups until
partial cleanup and inventory verification have one compatible policy.

Run in backend with temporary config, data and temp roots.

```sh
cargo test --offline --locked -p chimera-migration -p chimera-core --lib -- live_snapshot_copies_committed_values relocation:: backup::tests shared_facade_owns_real_handles
cargo check --locked --offline -p chimera-migration --features specta
```

Check interruption and retry, missing space, links, locked originals, secret
exclusion, snapshot integrity and refusal to schedule without service state.
The environment fixture must expect CLASH_CHIMERA_DATA_DIR for clash-chimera.
These are fixture checks, not production relocation, desktop or Windows tests.
Revert this commit including the lockfile for rollback. No live data conversion.
