# Installed core versions and update decisions

## Scope and source

L2, from `4e94a3f6`. The clean local reference is `beddab47874580f81b70664d37dd92d0a626d428`, with the existing Chimera runtime at `9267c866`. Share the installed version read, align comparison and progress handling in both UIs and avoid scanning every installed binary for a single dashboard card. Preserve the supported core set, Chimera Client, Service, E2E slots, existing UI controls, actor interlocks and typed IPC. No changes to downloads, installation policy, network, release channels, signing or CI.

- Map `ref/backend/nyanpasu-core/src/client/mod.rs` to the existing `backend/chimera-core/src/client/{host_adapters,facade}.rs` and the Tauri construction boundary. Copy the reader injection in `setup.rs`, shared `get_core_version` and typed `ReadCoreVersion` failure. `utils/collect.rs` uses the same client and upstream `add_core`. The native read moves to `ipc/system/core.rs`. The typed desktop response keeps the historic stable prefix for ClashRS and Chimera Client exactly once. The diagnostic report retains the raw token. Revisit the prefix when all direct consumers accept raw versions.
- Map `ref/frontend/query/src/ipc/{core-version,use-clash-cores}.ts` to `frontend/interface/src/ipc`. Copy the SemVer comparison and tests with the extra Chimera Client Alpha channel. Pin the same `semver` and its types with pnpm. Prevent unsupported or unknown versions from presenting an ordinary update. A failed local read plus a valid remote version may offer a manual reinstall. Keep the existing query key prefix and native-only transport. The dashboard uses `useClashCoreVersion` and settings retain the full list.
- Map the reference `core-manager/_modules/core-manager-card.tsx` version display and `frontend/ui/src/skeleton.tsx` into the existing Main route. Keep all five application catalogs and the Legacy card. Use the selected core panel for its own action. Preserve the existing desktop controls and command path until the updater itself moves to the native inventory. Remote surfaces get no new calls.
- The shared `components/activity/bridges/core-download.ts` carries the sequential wait and final invalidation from upstream `run`. Both presentations retain their own task UI and share the upstream progress calculation. It returns zero for an absent sample or an unknown total and shows the current operation phase in Legacy. The current updater reports typed failure objects. Propagate both operation and downloader failures. The workspace does not yet mount the upstream global download activity provider. Revisit this adapter with the activity center migration.

## Evidence and rollback

The filtered pnpm install reused the two upstream versions, with lifecycle scripts disabled. From `backend` on macOS with isolated paths, run

```sh
cargo test --offline --locked -p chimera-core -p chimera -p chimera-rpc-macro --lib -- shared_facade_owns_real_handles_and_weak_reference_does_not_extend_lifetime migrated_native_commands_are_desktop_only migrated_native_rows_match_existing_catalog alpha_version_matches_its_manifest_without_a_false_update_badge specta_export::tests::typescript_bindings_are_fresh
```

All five passed, including mock reader success and typed failure. The prefix case passed again with an already-prefixed input. From the root, `pnpm exec vitest run --project unit frontend/interface/tests/core-version.test.ts` passed all four upstream groups with the local channel assertions. `pnpm lint:frontend-boundaries` and `pnpm typecheck:chimera` passed. These checks do not establish real binary launches, desktop interactions, Service behavior or a successful download, replacement or restart. No such action was run. Revert the unit including the dependency and lockfile additions. No stored configuration format changes.
