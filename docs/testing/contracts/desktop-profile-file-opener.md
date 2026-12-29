# Desktop profile files and editor preference

## Scope and acceptance

L2 on `codex/backend-entry-restart-02cbbfbf` following local clean
`ref@beddab47874580f81b70664d37dd92d0a626d428`. Preserve installed profiles, Main,
Legacy, the built-in editor, the service and the agent. No new remote grants,
migration, host changes or workflow changes. A change to the authorization model
or an L3 change requires a separate decision.

- Map `nyanpasu-config/src/application` to `chimera-config/src/application`.
  The tagged `ProfileFileOpener` defaults to the system association for old
  configurations. Keep the local program out of the public settings view and
  both generic patch classes, including mixed patches. Full sensitive config
  continues to use its existing scope.
- Copy `tauri/src/utils/help.rs` opener, validation, preset lookup, executable
  check and reveal functions with the application crate prefix mapped.
  In `ipc/system/os.rs`, both `view_profile` and `open_profile` resolve the UID
  through the client and preserve Chimera's structured missing-file error.
  Reveal selects the file. Open uses the saved choice and propagates errors
  without launching a substitute editor. The native file chooser returns an
  optional path. Only the dedicated desktop setter validates and applies the
  opener through the existing config transaction.
- Retain the desktop mutation receipt and local IPC error conversions. Exporting
  the alternative shared receipt exposed two incompatible Specta definitions of
  `Degradation`. Revisit when the remaining desktop receipts converge. Keep
  this setting out of HTTP, socket and agent mutation registration.
- Map `frontend/nyanpasu` to `frontend/chimera` for profile detail and interface
  settings. Main uses separate reveal, external open and built-in edit actions.
  Legacy's Open File uses the same open command. Both use generated bindings
  through `frontend/interface/src/ipc`. Use the existing Tauri-only application
  entry, platform detection and task feedback until the platform hooks converge.

## Focused evidence and limits

From `backend/` with isolated temporary roots, run

```sh
cargo test --offline --locked -p chimera-config -p chimera --lib -- application::tests::profile_file_opener_defaults_for_older_configs application::settings_view::tests::editor_path_is_not_in_the_public_settings_view every_other_class_field_refuses_the_whole_patch_whatever_its_value application::system_settings::tests::every_config_field_has_exactly_one_request_type utils::help::profile_opener_tests:: ipc::tests::missing_profile_view_reports_profile_identity_and_path ipc::tests::generic_settings_patch_rejects_the_desktop_file_opener ipc::system::os::tests::profile_editor_command_is_unavailable_over_http_and_local specta_export::tests::typescript_bindings_are_fresh
cargo test --offline --locked -p chimera --lib -- --ignored --exact specta_export::tests::update_typescript_bindings
```

Eleven checks passed on macOS. These cover old config deserialization, public
projection, field classification, patch refusal, desktop registration boundaries,
missing profiles, invalid executables and generated types. The native chooser
was added after that run and the generator ran again. The editor tests use
temporary files, missing paths and the test binary as a validation input only.
An unintended fallback or acceptance of a relative program fails the assertions.
The transport fixture observes method rejection without a real network.
The launcher observed no residual temporary entries. No polling or retries.

`pnpm lint:frontend-boundaries` and `pnpm typecheck:chimera` passed with the
final bindings and Legacy caller. Source and type checks do not demonstrate
native dialogs, desktop clicks, real editor launch, restart persistence or
Windows and Linux behavior. No full-suite rerun or live host changes.

Revert this unit with its generated bindings and data slots to roll back.
Leave user profiles, any saved choice and installed applications untouched.
