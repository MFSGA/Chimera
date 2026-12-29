# Core log storage and diagnostic timestamps

## Port boundary

L2 from clean `ref@beddab47874580f81b70664d37dd92d0a626d428`. Copy
`nyanpasu-core/src/logs/{redb,tests}.rs` to `chimera-core`, including
`format_received_at`, `export_logs` and the age cutoff. Use the already
locked Jiff version and preserve the RFC 3339 UTC representation. The config
owner, redb format, RPC, stream, Legacy, agent and Service stay shared and
unchanged. No migration, host changes, new grants, CI or release actions.

Map the reference main settings log route, three selectors and
`CoreLogStorageConfig` from `nyanpasu` to `chimera`. Keep the desktop
breadcrumb and test hook. This route is desktop only. The separate browser
app does not mount it. Use the shared interface for the reference query
and RPC imports and the local lock hook. In `useTypedConfig` return the
invalidation promise as in the ref query owner, for this owner's single
query key. Keep existing disabled states, one lock across whole-object
updates and visible save errors until the common UI handles them.
Neither the wider input bounds nor preset choices change the backend schema.
Recheck these differences when the router, hooks and error handling converge.

The log selectors depend on the reference UI's closed-state option labels.
Copy the shared Select and menu surface from `ref/frontend/ui/src` with
the utility package mapping. `collectSelectItemLabels`, `registerLabels`
and `SelectValue` retain the current text while the portal is unmounted.
Keep the existing callers and public props. The Chromium case checks the
trained compression label before opening the list and after Escape. This
does not exercise every other consumer of the common popup.

## Evidence and limits

- Isolated macOS Rust library fixtures cover plain, fractional and pre-epoch
  times, the three-day diagnostic cutoff and a budget change with existing
  records. Use temporary store data only. Run `cargo test --offline --locked -p chimera-core --lib -- archive_timestamp_retains_legacy_rfc3339_shape diagnostic_export_stops_at_the_three_day_boundary reconfiguring_mid_session_keeps_records_decodable_and_applies_the_new_budget` from the isolated backend environment.
- `pnpm --filter=chimera-ui test:log-settings` runs the browser cases. The
  reference test uses real inputs, preset menus, keyboard commits, hint and
  invalid state. The setting hook fixture starts with 16/64 and trained
  compression. Move both old helper expectations to user actions. Setting
  48 raises 64 to 96. After saving 128, reducing to 16 retains 128. Compare
  the entire ordered write list and visible values. Reject 89 after 45
  without a second write. Keep the application size failure and revert cases.
  No actual IPC, disk write or restart is inferred from this fixture.
- Desktop coverage follows [settings navigation](settings-navigation.md)
  in `settings-main-layout.e2e.ts` (settings and hermetic). Open the actual
  log route, find exactly the two named Chinese storage inputs, check enabled
  values and the two-shard minimum, click the first preset toggle, read the visible 16 MiB
  preset and close by Escape. Use the existing window setup and restoration,
  WebDriverIO 9.32.0 element commands and embedded synthetic keyboard and pointer actions per
  [upstream evidence](../upstream-evidence.md). No setting edits, IPC for
  acceptance, timed sleeps, retry clicks or increased timeouts. Existing
  bounded element waits and failure captures apply. Desktop execution is
  separate from type checking and the browser fixture.

- The shared selectors also appear in the two settings overview routes.
  The registered app log case (settings) checks the legacy view of the same
  application owner. The runtime case (runtime) reads the isolated core's
  `/configs` via the existing bounded helper. Load each route as setup,
  check the initial live label, open the combobox and click a different
  option. Compare visible label and the independent value before refreshing.
  Check both again after refresh and read the visible checked Radix option
  (react-select 2.4.1). Escape closes the menu. Restore via the same controls
  and repeat the observations under `withCleanup`. Keep the first failure
  capture before cleanup and aggregate errors. Poll reads only, using the
  15-second condition bounds and the existing core request deadline. The
  clash layout case still checks direct group children and a visible trigger.
  These cases do not prove disk persistence, a restart or OS-level input.

Use `pnpm generate:data-slots` and format the generated catalog. Revert the
unit with its lock edge, tests, localized hints and generated slots to roll
back. No stored data changes are needed. Architecture and L3 work require
separate approval.
