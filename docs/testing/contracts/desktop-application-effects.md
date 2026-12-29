# Application effects from committed settings

L2. Local ref `beddab47874580f81b70664d37dd92d0a626d428`, clean,
Chimera runtime `9267c866`. Keep the product package mapping in the
existing setup path. No credential, privilege, network permission, CI
or persistent format changes. Revert this change as one unit, including
the generated bindings.

## Runtime path

- Main and Legacy changes and agent writes still use the existing clients,
  shared transactions and typed owners. The Clash owner publishes a
  committed snapshot to the desktop effects actor. Map the upstream
  `nyanpasu-core/client/effects/{plan,actor,executor,ports,status}` to
  `chimera-core`. Project `overrides.log_level()` separately from storage.
  The desktop no longer refreshes the stream again in each mutation
  wrapper. The Checked path publishes at the source. The legacy raw
  and running overrides use a different conditional replacement. They
  publish the latest committed slice after applying inline, including
  deferred outcomes, without replaying an older snapshot. The mobile build, without the desktop actor, keeps its refresh.
  Add the `CoreLogLevel` label in configuration diagnostics and the ref
  unsupported codes for unavailable proxy and auto-launch capabilities.
- In `setup::build_application_effects`, compose the shared
  `ApplicationEffectExecutor` with `desktop/effects` and
  `adapters/ui_effects` at ref's paths. Preserve proxy ownership and
  the same instance for transaction preflight. The adapter introduced
  during log rotation is now wired directly. Remove the displaced
  `client/effects/{adapters,executor,widget}.rs` copies. Preserve their
  checks through the new ports. A failed full tray request is retried as
  full even when the next request only repaints. Keep legacy tray refresh
  entry points for their explicit proxy-list updates.
- Keep the existing runtime wrapper's ordered statuses, stream-owned
  storage and Chimera Service host fence until those owners converge.
  Preserve static owner codes at the health boundary while the remaining
  owners return strings. The shutdown hook awaits hotkey release. Keep
  the cancellation path in the widget listener, the widget command-line
  entry and public error and timeout exports. Recheck with later ref
  changes to the shutdown and widget entry paths.

## Evidence

Ran on macOS using temporary data roots in `backend/`, offline locked Cargo,
December 24 nightly rustc and November 23 nightly Cargo.

```sh
cargo test --offline --locked -p chimera-core --lib -- client::effects::plan::tests::core_log_level_change_produces_only_its_effect client::effects::plan::tests::full_plan_contains_every_kind_with_full_tray client::effects::executor::tests::absent_system_proxy_reports_unsupported_for_proxy_and_auto_launch_effects
cargo test --offline --locked -p chimera --lib -- --ignored --exact specta_export::tests::update_typescript_bindings
cargo test --offline --locked -p chimera --lib -- specta_export::tests::typescript_bindings_are_fresh desktop::effects:: adapters::ui_effects::tests::
cargo test --offline --locked -p chimera --lib -- --exact client::clash_config::running_override_publishes_the_committed_log_level
```

The three Core checks passed. Fixed a fixture path conversion before binding
generation succeeded. A subsequent adjustment centralized conversion of
typed codes at the status boundary. All 22 desktop checks then passed,
including binding freshness, previous adapter cases, failure recovery,
dispatch order, shutdown release and the host fence. Independent review
identified that inline writes bypass source publication. A focused case
after the correction passed in an isolated subprocess. It changes the
running override through the desktop client, checks the committed value
and requires a newer healthy log-level revision at the effects actor.
Review replaced a mailbox-only barrier with a bounded wait for actual
owner completion. Its no-op port does not establish a live WebSocket
change. The fixtures use
fake OS, shortcut and Core endpoints, and temporary log storage. No live
desktop UI, external network, real proxy, platform matrix or CI is claimed.

With product identifiers mapped, all 15 functions in the concrete adapter
file and all seven upstream presentation functions matched in signature and
body. The presentation implementation additionally releases shortcuts.
The surrounding Core execution and startup integration remain partial.
