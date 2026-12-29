# Desktop system command routing

L2 against local clean `ref@beddab47874580f81b70664d37dd92d0a626d428`.
Keep the desktop declarations in `tauri/src/ipc/system/os.rs` and the bundled
CLI adapter in `tauri/src/adapters/cli_install.rs` as in the reference.
`nyanpasu-cli` maps to `chimera-cli`. The adapter moves intact, including
the reference Unix fixtures. `install_cli`, `install_agent_skill`, `sidecar`
and the two functions in `utils/proxy_env.rs` match after branding.

- Preserve `call_native_cli` and `native_shell_action` until the native
  dispatcher converges. CLI status, installation, agent skill installation,
  Windows user PATH and proxy copy keep their existing window, capability,
  permission and audit checks. Do not grant these operations to other
  transports. Windows needs `CliPathState::UserPath`, `set_cli_user_path`
  and the existing no-console command builder while the installer and PATH
  behavior differ. AppImage status remains read-only.
- Move the desktop `collect_logs` declaration with the other OS commands.
  Keep its archive path result for the existing Main and Legacy actions
  until archive collection and the save dialog move together. No change to
  the CLI, agent, remote services, host PATH, dependencies or grants.

From `backend/` in isolated temporary roots

```sh
cargo test --offline --locked -p chimera --lib -- adapters::cli_install::tests:: utils::proxy_env::tests:: cli_integration_is_desktop_only_and_core_skill_paths_are_sensitive specta_export::tests::typescript_bindings_are_fresh
```

Nine macOS checks passed. They exercise synthetic CLI responses, refusal and
missing-executable handling, desktop registration, sensitive access, shell text
and binding freshness. No temporary entries remained. No installed CLI, real
clipboard, logs, graphical windows, Windows or Linux runtime exercised.
Revert this unit to restore the prior module layout and registrations.
Any change to privileges or the authorization model needs separate approval.
