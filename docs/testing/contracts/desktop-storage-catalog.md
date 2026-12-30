# Desktop storage catalog

L2 on 881060ba, pinned ref beddab47874580f81b70664d37dd92d0a626d428.
Follow tauri/src/setup.rs through ClientSetupArgs.paths to ChimeraClient.
Map backend/nyanpasu-{paths,migration,core} to backend/chimera-{paths,migration,core}.
The existing six manifest constructors are excluded from the new function count.

- paths/src/layout.rs adds 11 functions for resolved lookups and enumeration.
  Keep both legacy filenames classified until both legacy readers retire.
  logical.rs adds 12 portable path operations and usage.rs adds 15 measurement
  operations. Enumeration does not schedule sync or move files.
- migration/src/backup/store.rs adds 18 catalog operations plus two helpers
  in backup/mod.rs. The store models upstream retention. Its pruned_next
  prediction must not be shown as the desktop retention decision.
- core/src/client/storage.rs adds six functions using the injected resolver
  and the existing core list, including Chimera Client. No new RPC, agent,
  startup scan, automatic deletion or permission change.

This is partial. Keep desktop creation, verification and pruning in
tauri/src/core/backup.rs. It validates roots and manifests and preserves
potentially active partial directories. The upstream catalog prunes partials
and uses name prefixes. Before exposing mutations or retention previews,
unify those checks and test redirected roots, active writers and unrelated
directories. Relocation requires a separate startup and service migration.

Run in backend with isolated temp, config and data directories.

```sh
cargo test --offline --locked -p chimera-paths -p chimera-migration -p chimera-core --lib -- layout::tests logical::tests usage::tests backup::store::tests shared_facade_owns_real_handles
```

Expect portable name rejection, collision handling, nested roots counted once,
backup selection and temporary fixture deletion only. The client fixture
checks resolved paths, empty catalog, binary bytes and final progress.
No live data, desktop UI, agent, network or cross-platform validation.
Revert this commit with its lockfile to remove the new Rust APIs.
