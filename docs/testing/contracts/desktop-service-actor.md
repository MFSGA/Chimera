# Shared desktop service management

L2 on 086d7933. Pinned ref beddab47874580f81b70664d37dd92d0a626d428,
bundled runtime 9267c866. Map nyanpasu-{contracts,os,core,rpc} to the
corresponding chimera crates and keep the tauri paths. The only service
binary name substitution is chimera-service. Existing service CLI option
names, consent, session shutdown guards and transport permissions stay intact.

The spawn_core_actors span in setup calls start_runtime_owners. Desktop
composition requires ServiceClient even if the daemon is not installed.
The shared RuntimeReconcilerClient retains the actor and its watch. Both
service_status and subscribe_service_events read it. Main, Legacy and agent
keep their existing status projections and RPC redaction. The manager-only
fixture is compiled only for tests.

The 50 changed functions with matching reference paths and symbols include
29 matching after branding and 21 adapted. Do not count the additional
desktop adapters or the test helpers as direct ports.

- ServiceActor handles Installable, ExternallyManaged and Absent. Keep the
  native restart message under the same management check. Drain outstanding
  helpers on shutdown. Keep status process cancellation on drop.
- Classify against the bundled 1.13.0 daemon. The upstream 2.0.3 minimum
  would reject this whole service line. Revisit when the bundled IPC changes.
- Six service operations use the shared client and reconciler. Keep the
  existing mailbox, transition lease, ready timeout, error type and desktop
  health monitor until Core and Service transitions share the upstream owner.
  Keep the injected endpoint factory for the existing owner directory checks.
  The complete upstream runtime reconciler has not been transplanted.
- Unknown phase can retain the initial NotInstalled value. Only a matching
  NotInstalled phase and status allow relocation checks to proceed without
  a service blocker. Revisit when the status type distinguishes unknown.
  The library does not activate startup relocation or delete user data.

Run in backend with isolated temp, data and config roots.

```sh
cargo test --locked --offline -p chimera-core -p chimera-rpc -p chimera-os -p chimera --lib -- desktop_service_commands_share_the_lifecycle_mailbox an_installed_service_blocks_every_form shared_facade_owns_real_handles service::compat::tests native_restart_preserves refused_service_command_keeps absent_host externally_managed_host production_service_status_uses production_ref_facade_fences refused_service_command_never_spawns upstream_owner_uses_injected snapshot_retries_observations factory_builds_a_service_host_endpoint probe_service_reads_through_lifecycle_mailbox legacy_health_watcher_stops_only service_status_tracks_ready session_end_probe_publishes
```

The desktop fixture calls install, start, restart, update, stop and uninstall
through the shared client, checks one lease per command and records the
ordered calls at a fake service port. Other fixtures cover refusal before OS mutation, actor status and event reads,
external supervision, native restart, mailbox probing and relocation refusal.
No actual service installation, elevation, TUN, live relocation, desktop
E2E or Windows validation. Revert the change as a unit for rollback.
