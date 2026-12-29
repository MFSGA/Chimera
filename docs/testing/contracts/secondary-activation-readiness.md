# Desktop activation and restart

## Scope and reference

This L2 change covers the desktop process entry, restart relay, single-instance
ownership and Main/Legacy wakeups. It does not change settings, RPC permissions,
the agent, installation policy, system proxy, TUN or storage layout. The maintainer
requested the code alignment and separately approved one L3 lessons entry.

The initial comparison used Chimera `8bc0c514`. The task branch includes the
version bump at `a29ce103`. The read-only submodule remains at `beddab478`.
The comparison checkout at `02cbbfbf` has the same instance and shutdown
implementations. Runtime pins stay unchanged.

| Reference under `backend/`                               | Chimera and retained behavior                                                                                                                                                                                                                                                                                                                                                 |
| -------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `nyanpasu-single-instance/src/instance.rs` and its tests | `chimera-single-instance` uses the same wire version, shutdown and yield replies. Package and test namespace names map to Chimera. Existing RPC endpoints stay separate.                                                                                                                                                                                                      |
| `tauri/src/desktop/instance.rs`, `host_paths.rs`         | Same `acquire`, `serve`, `wait_for_release`, release and development namespaces. The canonical config root and OS user identify the owner. The E2E harness keeps its two required roots and skips desktop ownership.                                                                                                                                                          |
| `tauri/src/utils/exit.rs`, `cmds/mod.rs`                 | `ExitBoundary`, `spawn_relauncher` and `Commands::Launch` preserve the original argument vector without logging it. The relay tries to acquire for five seconds, drops its temporary claim and starts the next process. The new GUI negotiates again even after a timeout. Tauri resolves the executable, including AppImage.                                                 |
| `tauri/src/main.rs`, `lib.rs`, `startup_failure.rs`      | `main` calls `run` after the Linux dev-only WebKit workaround. `cmds::run_if_asked` keeps the two reporter protocols, widget variant, migration roots and Windows helper ahead of the panic hook and discovery. Revisit each adapter with its producer and packaged binary. See the [storage contract](desktop-startup-storage.md) for directory retries and migration order. |
| `tauri/src/desktop/deep_link.rs`                         | `from_args` accepts only a single Chimera URL. Initial arguments, later peer messages and macOS `Opened` each have one delivery path. Keep package registration, per-entry frontend claims and the configured Main or Legacy window. A queued URL overrides silent startup without being consumed by the window decision.                                                     |

Production refuses to run migrations without verified instance ownership.
Creating the config root must not remove an obstructing file. Keep this
difference until setup can run without writes when ownership is unknown.
The app holds the claim independently of the accept task. Shutdown updates
the acknowledgement state synchronously before notifying the async receiver.
Failed external cleanup must leave the listener available. Recheck these
differences when the reference changes its listener and cleanup ownership.

## Falsifiable checks

Run from `backend/` with the pinned Rust compiler.

- `cargo test --locked -p chimera-single-instance -p chimera --lib` runs both
  libraries. The existing bindings writer is ignored. The freshness assertion
  runs separately. The addressable filters include `desktop::instance::`,
  `cmds::tests`, `utils::exit::tests` and `startup_window_config_tests`.
- `cargo test --locked -p chimera --lib --features e2e -- host_paths:: desktop:: cmds:: utils::exit:: deep_link migration_child:: startup_window_config`
  checks the E2E feature build and its library tests. The driver does not run.
- `cargo build --locked -p chimera --bin chimera` then
  `python3 ../scripts/ci/verify-migration-binary.py target/debug/chimera`
  validates the real migration-only entry with disposable roots. Adjust the
  binary path for an alternate Cargo target directory.

The process fixture runs an independent test executable with a private namespace
and temporary root. Pipe bytes coordinate readiness and release. The URL and
acknowledgements cross the production endpoint. The owner must receive one
synthetic URL. During shutdown another launch must report the old PID and
refuse delivery even before the watch task runs. A zero-budget claim must
leave that owner intact and an unrelated root available. After release the
relay can claim, drop and let the next process own the root. The parent bounds
the exchange and cleanup separately at 15 seconds and reaps its own child.
A failed handshake reports the child status and captured diagnostics.

A second fixture aborts the accept task and checks that a peer cannot claim
the directory until the application owner drops. A two-worker readiness
test races a sender against startup and uses a following URL to detect
missing or duplicate wakeups. Plain early requests coalesce while all links
stay ordered. A failed updater cleanup leaves the gate and receiver open.
The restart argument round trip includes spaces, flags, a URL and an empty
argument list.

## Remaining desktop acceptance

Use isolated runners with no existing installed app or user data. Do not run
the old plugin-based binary beside the new build for the same configuration.
The two mechanisms do not share an instance endpoint.

1. For Main and Legacy, start normally and silently, launch again during setup
   and after readiness, then deliver a synthetic URL. Confirm one usable
   configured window and one frontend claim for each request.
2. Click the tray restart action twice in separate runs. Record process identity,
   old owner release, new owner count, window interaction and absence of repeated
   argument prefixes. Verify the old core has stopped before a replacement runs.
3. Cover startup failure, exit during another launch, independent directories,
   Windows foreground and elevation handoff, macOS early Opened, and Linux
   AppImage. Redact all URLs and arguments from shared evidence.
4. For rollback, stop the new build completely, revert this slice together
   and start the previous version. No data conversion is required.
