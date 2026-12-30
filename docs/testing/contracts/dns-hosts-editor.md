# DNS and Hosts YAML editor

## Scope and compatibility

L2, based on `54344090` and clean local `ref@beddab47874580f81b70664d37dd92d0a626d428`. The Chimera runtime stays at `9267c866`. Open the saved DNS and Hosts document from desktop settings without opening a second editing session or silently dismissing a pending page draft.

- In `backend/tauri/src/window/kinds.rs`, port `EditorWindowType::DnsHosts`, the type and label strings, `EditorWindow::for_type` and `dns_hosts`. The existing native command takes `('dns-hosts', null)`. Repeated opens address `editor-dns-hosts` at `/editor/dns-hosts`. Preserve Chimera's title, one session per profile, existing CSS and profile labels and the legacy no-UID CSS editor. Only the generated editor type union grows.
- Map `frontend/nyanpasu/src` to `frontend/chimera/src` for `pages/(editor)/editor/dns-hosts/index.tsx`, `hooks/use-dns-settings.ts`, `utils/dns-yaml.ts` and the DNS settings `_modules/dns-yaml-entry.tsx`. Use the desktop capability provider, Tauri window and platform helpers and the existing `useClashSettings` query until the platform and query packages converge. Require settings read access, honor write restrictions for edits and shortcuts, and allow retry after a failed read.
- The desktop entry asks users to save or discard page edits first. Apply writes both tables with one existing `patch_clash_config` mutation. Save also requests close after success. The original modal applies edits only to the page draft. Keep its selectors and separate label while the single-page form and E2E flow use it. Both paths preserve Chimera's typed-key precedence over extra fields and existing nullable field checks. Revisit when ref adopts the same config constraints.
- Retain Legacy, agent, Client and Service entry points. No new permissions, persisted formats, system DNS changes or migrations. The route, binding and data-slot generators include the new editor. Slot regeneration also picks up the existing tray and read-only controls.

## Cross-window exception

With a synthetic settings query, run the unmodified state and save blocks in ref's DNS window and page provider with the ref YAML helpers, a React root and a recording mutation. Start on `router.test` at `192.0.2.1`, edit the page to `192.0.2.3`, then rerender with an external save of `192.0.2.2`. Ref reset the edited page to the new save and the untouched editor submitted the old address on Apply.

Use `useDnsEdits` in both views and in the retained modal, whose baseline is the page draft. A clean view follows the query. An edited one retains the draft and checks its base against the observed DNS and Hosts before submitting. Ask before overwriting a newer snapshot, including when changing a control source sends both tables. A clean editor does not submit on Apply or Save. Recheck the difference when ref handles edits in multiple windows. This protects changes delivered by the settings query. The patch API does not offer a conditional write against concurrent commits.

## Focused evidence

Run the Rust selection from `backend` with isolated config, data and temporary paths. Run the frontend selection from the repository root, separately from type generation.

```sh
cargo test --offline --locked -p chimera --lib -- specta_export::tests::typescript_bindings_are_fresh the_dns_hosts_editor_needs_no_item_and_is_opened_once retained_editor_urls_and_labels_are_unchanged window_kinds_choose_geometry_memory
pnpm exec vitest run frontend/chimera/tests/dns-yaml.test.ts frontend/chimera/tests/dns-edits.browser.test.tsx
pnpm lint:frontend-boundaries
```

All four Rust checks passed on macOS. They check the singleton declaration, matching labels, URL, existing window contracts and binding freshness. Five YAML cases passed with in-memory fixtures covering unknown DNS keys, round trip, rejected list and mapping shapes, and a collision with a typed key. Two Chromium hook cases passed with synthetic query updates and a recording confirmation dialog. They cover following a new saved document, retaining both kinds of draft, refusing and accepting an overwrite, and keeping YAML formatting on acceptance. Frontend boundaries passed. These tests belong to the workspace and frontend suites invoked by CI when their respective jobs are selected.

These checks do not exercise a native webview, cross-window updates, disk persistence, live DNS, Windows or Linux. Revert this change as one unit to remove the entry and route. Keep saved user settings.
