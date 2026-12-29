# Desktop tray and preferences

L2 on `codex/backend-entry-restart-02cbbfbf`. Copy the tray path from the
clean local `ref@beddab47874580f81b70664d37dd92d0a626d428`. Keep the runtime
at `9267c866`. Map nyanpasu crates and locale keys to Chimera.

- `application/{mod,preferences,settings_view,system_settings}.rs` adds
  `tray_left_click_action` as a presentation preference. Older files use
  `open_menu` on macOS and `open_app` elsewhere. A system patch must refuse
  it. Core `client/effects/{mod,plan}.rs` projects a committed `TrayView`
  before the first effect and changes the left action with a part refresh.
  The current facade supplies the two snapshots. Ports do not enter the view.
- `setup.rs` seeds `TrayState` and the window controllers before forwarding.
  `core/tray/mod.rs` uses the reference request, drain, build, publication,
  live target and click routing. Release opens the configured Main or Legacy
  UI, the WebView menu, or lets the system display the native menu.
  Keep Linux native mode and in-place menu updates with Tauri 2.12.5,
  Windows E2E identification, the additional Premium mode, the local
  `ipc::open_core_dir` path and the post-action refresh until the desktop
  effect ports converge. `restart_core` calls the existing reconciler under
  its reference name `reconcile_core`. No new command, grant, agent-facing
  mutation, network change or duplicated settings owner.
- `lib.rs` handles scale changes on both primary UIs. Keep the existing
  request to repaint the live tray after updating the cache. Tauri owns
  the decoded image and does not reread files when they change. Revisit
  when the upstream scale handler updates the icon too. Copy `TrayIconSize`,
  Windows taskbar DPI queries and the image filter from `utils/help.rs`.
  Keep Chimera artwork and user icons in `core/tray/icon.rs`, including
  validation, cache errors and existing monitor discovery. The upstream
  light/dark cat resources and their watcher are branding-specific.
  `rpc-protocol/src/values.rs` adds the Linux transparent proxy state.
  Extend the existing icon URL parser and keep the widget's TUN fallback.
- The shared settings hook, generated bindings, tray selectors and five
  message catalogs expose the action and status text. Linux native panels
  decide the click even with an imported WebView preference. Only the Linux
  tray editor gains a fourth slot. The widget keeps its three states.
  Retain the inline branded editor and existing route, loading and error UI.
- Roll back this unit together, including bindings. Existing settings and
  image paths are unchanged. No migration, live edits or CI changes.

Isolated macOS checks, from `backend/` with temporary application roots,
a dedicated target, December 24 nightly rustc and November 23 nightly Cargo.

```sh
cargo test --offline --locked -p chimera --lib -- --ignored --exact specta_export::tests::update_typescript_bindings
cargo test --offline --locked -p chimera -p chimera-config -p chimera-core -p chimera-rpc-protocol --lib -- specta_export::tests::typescript_bindings_are_fresh core::tray::tests:: core::tray::icon::tests:: tray_image_tests::each_platform_sizes_the_tray_icon_for_its_slot tray_icon_upload_obeys_presentation_capability_and_writes_valid_png every_config_field_has_exactly_one_request_type every_other_class_field_refuses_the_whole_patch_whatever_its_value client::effects::plan::tests::every_group_field_triggers_its_effect_on_its_own icon_url_parser_matches_frontend_fixtures
```

Specta regenerated the TypeScript contract. The first focused build needed
the preference count in the system refusal fixture raised to 35. All 18
selected assertions then passed, including binding freshness, click routing,
sizing policy, cache updates, upload permission and field classification.
The last restart helper move and private method rename receive compile and
source review. `pnpm typecheck:chimera` generated messages and identified
two three-state image props. After using the generated type, the same
`pnpm exec tsc -p frontend/chimera/tsconfig.json --noEmit` passed.
These checks do not exercise a live tray, taskbar, real windows, Service,
core restart, desktop E2E or a Windows or Linux build.
