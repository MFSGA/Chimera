# Desktop icon protocol and file commands

## Scope

L2, task branch after `cbf56b19`. Compare clean `ref@beddab47874580f81b70664d37dd92d0a626d428` directly with the application. The runtime remains `9267c866`.

- Copy the Tauri `unified_rpc/icons.rs` path through `lib.rs` and `unified_rpc/native.rs`. Use the existing application's `TaskTracker`, shutdown token and RPC dependencies. Acquire admission before spawning. The runtime webview label identifies the caller. `dispatch_audited` records the fixed name `icon_fetch` and transport `TauriProtocol`. The shared parser and icon ports still own the reads.
- Keep Chimera's `trusted_page` check even for requests without Origin, public error visibility and kind-only image responses. A missing optional host implementation follows ref's 501. Shutdown still gives 503. The mobile adapter keeps both lazy entry points on one managed registry. Revisit these differences when trust, error disclosure and mobile setup match.
- Map `ipc/system/icons.rs` to the same path. Only real native inventory entries can link `set_tray_icon` and `set_widget_icon`. Preserve the presentation capability, System write check, shutdown check and the current display scale. The native declarations are module-private to coexist with the public Tauri compatibility macros. All six typed names in `unified_rpc/compat.rs` reference the shared audited entry point. Retire those wrappers only once all typed clients migrate. Local file paths never travel over HTTP. The byte and is-set commands retain their shared registry metadata.
- Port `frontend/query/src/ipc/use-icon.ts` to `frontend/interface/src/ipc/use-icon.ts` and `components/ui/image.tsx` to Chimera. Use the active RPC provider for tray, widget and cached URLs in main and tray menus. Keep legacy URL exports, client/service support, E2E and agent APIs. No permission, listener, workflow, persisted format or system setting changes.

## Checks and rollback

With isolated application roots and a dedicated Cargo target, from `backend`:

```sh
cargo test --offline --locked -p chimera --lib -- specta_export::tests::typescript_bindings_are_fresh unified_rpc::icons::tests native_icon_commands_require_linkage_presentation_and_write_permission migrated_native_commands_are_desktop_only shared_rpc_icon_reads_use_the_injected_host_paths tray_icon_upload_obeys_presentation_capability_and_writes_valid_png widget_icon_upload_obeys_presentation_capability_and_keeps_tray_separate
cargo test --offline --locked -p chimera-rpc-macro --lib -- migrated_native_rows_match_existing_catalog
```

The initial build identified duplicated public command macros. With private native declarations, all ten selected library checks including binding freshness and the existing permission table check passed. The ref protocol case uses the local recording client with a recording sink and no host port. It checks duplicate modes, a refused file URL, unavailable widget icons and the two URI forms. Only two valid requests reach admission. Audit must name the correct transport, owner and method and omit the URL sentinel. Origin restrictions, headers, tracker closure, inventory, role denial and file separation are independently exercised.

`pnpm exec vitest run --project unit frontend/interface/tests/rpc-transport.test.ts -t 'icon paths|desktop transport retains'` passed both selected tests, seven filtered out. `pnpm lint:frontend-boundaries` and `pnpm typecheck:chimera` passed. These checks do not launch the app, send network traffic to fetch an icon, exercise a real file dialog, verify OS-specific status items, or provide Windows, Linux, mobile or desktop E2E coverage. Revert this change together to restore the old adapter and dispatch. No data rollback required.
