# Native dialogs, clipboard and notifications

L2, based on clean local `ref@beddab47874580f81b70664d37dd92d0a626d428`.
Use the existing shared RPC owner to dispatch native operations over desktop
IPC. Preserve the caller's plugin access, compatibility command, Chimera
branding and both interfaces. No remote access, agent tool, stored format,
authorization rule, distribution or CI change. Revert the unit with the
generated catalog, bindings, dependency edge and UI adapters to roll back.

## Reference mapping

- Map `tauri/src/unified_rpc{.rs,/native.rs}` to the same files, using
  `chimera_rpc` and `chimera_rpc_protocol`. The same registry backs native
  inventory, clients and listeners. Installation precedes listener startup.
  The mobile path still constructs its registry lazily. Keep HTTP and local
  callers out of the native inventory. Defer the reference icon task tracker
  and shutdown fields until the icon endpoints move from their current owner.
- Use `tauri/src/ipc/system/os.rs` for the three dialog types, asking,
  messages, file and folder selection, clipboard read/write and notification.
  Five functions match the pinned implementation after branding. The file
  picker keeps an identical body with private visibility to avoid a macro
  collision with the typed compatibility entry point. That entry point
  forwards through the same registry. Folder picking uses the desktop-only
  builder and returns an error on mobile. Use the existing IPC string error
  representation. Keep the old command shape until all typed callers migrate.
- Bind each native method to its original Tauri command scope. Tauri 2.12.5
  resolves webview, window and origin. Dialog 2.8.4 maps ask to message,
  clipboard-manager 2.5.0 uses read_text and write_text, notification 2.8.0
  uses notify. Unmapped operations in this inventory are denied. The UI
  still requests notification permission and falls back to its existing
  in-app notice. Keep the legacy profile reader's plugin picker because
  its subsequent file read needs the scope granted by the plugin.
- The full desktop declaration root still contains unmigrated commands.
  The additive exporter includes explicit native RPC declarations alongside
  shared ones and retains the full export guard. It adds only the folder row.
  Drop the migration filter when the full root can regenerate the catalog.
  The Tauri crate directly uses the already locked inventory dependency.
- Adapt the positional signatures in `ref/frontend/rpc/src/rpc-bindings.ts`
  to `frontend/interface/src/ipc/rpc-transport/native.ts`. Use the current
  transport and generated types. The native adapter checks the bridge before
  constructing any transport. Browser clipboard and file selection stay in
  the browser. The browser uses the upstream confirmation fallback while
  the full feedback provider is pending. Keep legacy message labels until
  the shared feedback and candidate-detail UI can take them over.
- Port the reference file picker, clipboard utilities and tray file/byte
  selection. Align the image crate's png, jpeg, bmp and ico features with
  the displayed filters. Retain branded presets. Both settings surfaces
  share the folder selection and existing `setCustomAppDir` call. Cancel
  causes no configuration write.

## Bounded checks

Run the explicit catalog and Specta generators. Check
`migrated_native_rows_match_existing_catalog`,
`native_dialogs_and_clipboard_are_desktop_only` and
`specta_export::tests::typescript_bindings_are_fresh`. The registry test uses
an isolated client and synthetic callers. Check the existing tray PNG
selection/reset fixture in a temporary root. Run
`pnpm lint:frontend-boundaries` and the Chimera TypeScript project.
The initial settings adapter crossed the legacy UI boundary. Both surfaces
now call the shared operation. Use the generated types for custom buttons.

With the existing Vitest browser project, filter profile lifecycle, remote
access and Core Agent skill card cases to confirmation refusal and failure,
token approval, address copy, prompt copy and retry. Stub the new UI
adapters at the previous plugin boundaries. These seven Chromium cases
check control behavior and preserve the existing assertions. The other
35 cases in those files are outside this selection. The independent review
also caught a provider detail fixture still listening for plugin calls.
Four focused provider copy and health-check cases now observe the actual
`call_rpc` method and payload at mock IPC, with 32 unrelated cases filtered
out. These checks do not exercise native OS effects, physical clipboard
contents, plugins, notification
delivery, folder migration, real authentication, every image format,
mobile or the desktop platform matrix. No system permission or network
change is needed.
