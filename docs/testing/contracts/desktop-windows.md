# Desktop window presentation and geometry

L2 on `codex/backend-entry-restart-02cbbfbf` against clean local
`ref@beddab47874580f81b70664d37dd92d0a626d428`. Keep runtime `9267c866`.
Use the same Tauri paths and map `nyanpasu-core` to `chimera-core`.

- Copy `window/table.rs` and the manager, hooks, builder, engine and
  supported kinds. Use `window/mod.rs` and the typed configuration close
  policy. A presentation attempt joins in-flight builds. Failed builds,
  early close and failed show report errors to the waiting caller.
  `ipc/system/window.rs` waits during explicit Main and Legacy switches
  before `use-ui-switch.ts` commits and closes the old window. The tray
  still opens the configured interface. Keep caller-derived readiness,
  native quit and restart authorization, E2E DevTools exclusions, the
  guarded geometry command and existing labels. No new IPC registration.
- `client/facade.rs` forwards the three geometry operations to SessionState.
  Main and Legacy retain the same main key, the old mirror and last
  normal bounds. If both are visible during a switch, queue only the
  selected one. The session actor inherits the previous normal bounds
  for maximized windows. Save the other UI only if the preferred one
  is absent. Profile
  and CSS windows use the separate editor key. Keep Legacy's global CSS
  window, item validation, and existing profile and CSS routes. Keep
  one editable window per UID. Adding a numeric suffix could overwrite
  the label of another UID like `a-1`. Revisit with revision-aware drafts
  and globally distinct labels. Tray
  menus have no geometry key. Use the Tauri traffic light position
  API for macOS instead of the custom delegate. Keep the Dock visible
  while the other interface is wanted.
- Match `window/engine.rs::collect_webview_info` and read Wry from the
  lockfile as in `build.rs`. The existing locked toml 1 dependency now
  also feeds this build script. Wry 0.57.0 matched the compiled value.
  Keep environment values out of support archives. No upstream branding
  assets. The first-run gate, candidate and DNS editors need their
  matching owners and routes before they can be wired here.
- Roll back the manager, facade, command registration, build metadata
  and generated binding together. Existing files need no migration.

Ran from `backend/` on macOS with isolated application roots.

```sh
cargo test --offline --locked -p chimera -p chimera-core --lib -- window::table::tests:: window::kinds:: window::tests:: window::close_tests:: client::session_state::tests::maximized_and_fullscreen client::session_state::tests::queued_and_acknowledged client::session_state::tests::shutdown_barrier
cargo test --offline --locked -p chimera --lib -- window::kinds::tests::a_profile_editor_reopens
cargo test --offline --locked -p chimera --lib -- --ignored --exact specta_export::tests::update_typescript_bindings
cargo test --offline --locked -p chimera --lib -- specta_export::tests::typescript_bindings_are_fresh
```

The first build needed the matching Dock helper. With it in place, 30
desktop and three session checks passed. After wiring the presentation
commands the binding check detected only the imported editor type
comment. Regenerated using Specta and confirmed the check passes. These
are state-machine and persistence checks. An additional editor check during
review passed for opening `a`, `a-1` and `a` again. The final shutdown
selection is checked by source review and compilation. Native presentation, live
switching, window buttons and other platforms were not exercised.
