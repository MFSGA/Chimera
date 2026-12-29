# Desktop CLI, archive and tray actions

## Scope and reference

L2 on `d170a93e`, pinned clean `ref` at `beddab47874580f81b70664d37dd92d0a626d428`, unchanged runtime `9267c866`. Replace the hand-written dispatch for CLI and tray clipboard actions, and register native log saving. No installer, installation policy, PATH, updater, proxy, DNS, user permissions, browser RPC or workflow changes.

- Map `ref/backend/tauri/src/ipc/system/os.rs` to the same source. `collect_logs` uses the managed shared client and paths. The upstream dialog callback still handles cancellation and copies the temporary archive. Returning from this command confirms only that the save dialog was requested. The dialog may yet be cancelled or the copy may fail.
- `install_cli`, `get_cli_integration` and `install_agent_skill` call the existing `adapters/cli_install.rs` with the managed path resolver. Keep `set_cli_user_path` as Chimera's Windows extension in the same inventory. Keep sensitive query metadata, native audit, explicit UI controls and disabled retries. `IpcError::unknown` maps the message to the current desktop error type until the structured error types converge.
- `copy_clash_env` uses the same effective port and formatting as the native tray. A failed write still rejects the WebView command. The native tray helper logs write errors and returns unit. Retain the WebView result contract until both paths propagate write errors.
- All six typed entry points in `unified_rpc/compat.rs` forward the original Tauri caller to the same inventory. Keep these adapters until the final direct consumers migrate. Private command visibility avoids exporting two Tauri macros of the same name. Log save and clipboard writes check their original plugin scopes. CLI actions keep their existing desktop-only capability.
- Map `ref/frontend/rpc/src/rpc-bindings.ts` to `frontend/interface/src/ipc/rpc-transport/native.ts`. Main and Legacy save logs through one action. Keep existing tray and CLI integration UI and refresh behavior. No native action falls back to HTTP.

## Evidence and rollback

On macOS with isolated application roots, `cargo test --offline --locked -p chimera-rpc-macro --lib -- migrated_native_rows_match_existing_catalog` passed. The following four targeted checks in the desktop crate passed.

```sh
cargo test --offline --locked -p chimera --lib -- specta_export::tests::typescript_bindings_are_fresh migrated_native_commands_are_desktop_only cli_integration_is_desktop_only_and_core_skill_paths_are_sensitive each_shell_gets_the_proxy_on_the_given_port
```

`pnpm lint:frontend-boundaries` and `pnpm typecheck:chimera` passed. This covers inventory, transport and viewer rejection, shell formatting and generated contracts. No actual CLI or skill installation, clipboard write, live file dialog, Windows PATH edit, remote CI or desktop E2E was exercised. Revert the change as one unit. No stored data migration is involved.
