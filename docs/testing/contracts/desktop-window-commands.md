# Desktop window commands and presentation

## Scope

L2. On `codex/backend-entry-restart-02cbbfbf`, copy the native window path from the clean local `ref` at `beddab47874580f81b70664d37dd92d0a626d428`. The pinned Chimera runtime remains `9267c866`. No installation, crash injection, candidate inspection, new notice window, HTTP exposure, desktop launch, workflow or release changes.

- `ref/backend/nyanpasu-rpc/src/commands/system/window.rs` maps to `backend/chimera-rpc/src/commands/system/window.rs`. The Tauri sources use the same relative files under `backend/tauri/src`. Reuse the native inventory for editor creation, debug tray, user entry, readiness, geometry and lifecycle. The extra `create_legacy_window` row uses the same desktop-only window permission as Main.
- `desktop/first_run.rs` carries `request_entry` and `complete_handoff` through `WindowPresentation`. Preserve the selected UI, early deep links, silent start and the hotkey toggle. The tray opens the user's selection. A deliberate Main or Legacy switch requests that specific destination before saving the new selection and closing the source. These two entry points remain supported. Chimera has no notice to dismiss. Keep the explicit geometry label check and the E2E mount signal.
- `ref/frontend/rpc/src/rpc-bindings.ts` maps to `frontend/interface/src/ipc/rpc-transport/native.ts` for these desktop calls. Main, Legacy, editor launchers and tray use the same handlers. The developer window controls in Settings now call the upstream test editor and persistent tray actions. Preserve local routing and presentation.
- The typed Specta commands used by existing callers and the E2E harness forward through `unified_rpc/compat.rs`. Remove each adapter after its last direct caller migrates. Only Tauri supplies the webview identity. Keep plugin scope checks for plugin operations. These window operations use the existing native window manager and lifecycle. No new browser, agent or local RPC authority.

## Acceptance and evidence

On macOS, use the isolated Cargo test runner with temporary app data and `--offline --locked`. Run the permission generator for `create_legacy_window` and both catalog comparison tests in `chimera-rpc-macro`. Both comparisons passed. In `chimera --lib`, run the following filters.

- `migrated_native_commands_are_desktop_only` checks registration and transport boundaries, including the new window commands.
- `only_an_unrequested_startup_may_stay_silent`, `concurrent_open_waiters_receive_the_same_build_error` and `a_show_failure_resolves_waiters_and_retry_gets_its_own_result` check selection and handoff failures. All four focused checks passed.
- `specta_export::tests::typescript_bindings_are_fresh` initially found the missing documentation on the forwarded readiness command. Preserve its attribute in the forwarding macro, regenerate with `specta_export::tests::update_typescript_bindings` and rerun freshness. It passed with no generated binding change.

`pnpm lint:frontend-boundaries` and `pnpm typecheck:chimera` passed. The isolated checks do not exercise real OS windows, menus, relaunch, other hosts or desktop E2E. Revert this change as one unit to restore the previous registration and callers. No data conversion is required.
