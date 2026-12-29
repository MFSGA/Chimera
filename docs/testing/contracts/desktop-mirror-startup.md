# External profile mirrors at startup

## Scope and implementation

L2 for the shared profile owner and persistence, with separate maintainer
approval for only this incident note in `LESSONS.md`. Base `94acc13b`,
clean local reference `beddab47874580f81b70664d37dd92d0a626d428`, installed
runtime `9267c866`. Keep product identity, all data formats, user source
files, client and service compatibility, both interfaces, E2E and agent
entry points. No change to network state, privilege, updater, signing,
publication, worktree history or CI. No new application command.

The desktop creates `ProfilesClient` in `tauri/src/client/mod.rs`.
`chimera-core/src/client/app_lifecycle.rs` releases the producers after
startup reconciliation. Keep the acknowledged actor call described in
`DIFF-PROFILE-06`. The actor is the single owner of queued changes.

- Port `nyanpasu-core/src/state/profiles/actor.rs` into the corresponding
  Chimera path. `catch_up_mirrors` and `mirror_is_current` match the pinned
  function signatures and bodies. After job catch-up, the producer gate
  compares each external mirror with its stored copy. Enqueue the same
  `ExternalFileChanged` on missing, different or unreadable content.
  Equal copies and symlink bindings need no startup copy. Releasing the
  gate again cannot run the scan twice. The pinned desktop explicitly
  allows external profiles. Chimera has only this desktop composition
  and no shared non-desktop permission switch. Retain any future host
  restriction if new compositions are added.
- The existing mutation transaction validates the latest external bytes,
  checks the definition, stages the managed file and commits the revision
  before reporting success. `blocking`, `read_external` and `fingerprint`
  retain the local error and serde types. Preserve cancellation and
  propagate panics from blocking reads. Use the typed validation error's
  display text for a specific reason without formatting raw source input.
  Keep file and transaction failures sanitized until both sides use the
  same error types. The source ledger and generated IPC types are unchanged.
- Port the relevant `profile_integration_tests/profiles.rs` and
  `client/test_support/profiles.rs` cases at the current Tauri test
  boundary. It owns the local file-service adapter. Move them with that
  adapter once core-only fixture creation is possible. `round_trip`
  sends a manual refresh for an unknown ID with a reply directly to
  the actor. A client-side rejection is insufficient to order the
  messages. Two replies fence the initial scan and any self-cast it
  queues. Keep the existing five-second wait budget.
- `state/profiles/scheduler.rs` already uses the same 500 ms debouncer
  and path selection as ref. The four live tests now start producers
  before adding a binding, as in ref, with no startup receipt. Each
  makes one actual filesystem edit and waits for a committed external
  source result instead of cloning the whole snapshot in a yield loop.
  The live action is never a synthetic notification. A separate test
  casts while held, checks the unchanged document and copy, then
  exercises the released gate.

## Review corrections and remaining limits

- The first candidate retained ref's `!events.is_empty()` for every
  notification batch. With the locked `notify` 8.2.0 and
  `notify-debouncer-full` 0.7.0 types, the callback predicate returned
  true for a single `Access(Open(Any))`. The Linux inotify implementation
  requests `OPEN` and the debouncer passes it on. An application read can
  therefore schedule another read and transaction. The filter in
  `scheduler.rs` ignores opens, reads and read or execute closes. Preserve
  write closes, modifications, creates, removals, mixed batches and the
  rescan flag. Recheck the exception when ref filters these events or a
  backend change removes them. This test feeds typed events into the
  production predicate, without running a Linux kernel watcher.
- With the initial port, a controlled file read held in the actor left
  the startup reply empty. The desktop waits for the producer gate
  before opening the first window, whereas ref sends a cast. Acknowledge
  after reconciling watchers and scheduled jobs, before comparing mirrors
  in the same mailbox. The test checks the real reply port while the
  read is still held, releases it and waits for an actor reply. This
  keeps the scan out of the registration wait. Slow mounts can still
  delay watcher installation, subsequent actor work or shutdown.
- The original `chimera-profile-io/src/fs_service.rs` followed a symlink
  to `/dev/null` without reporting `InvalidInput`. Keep file links usable
  but check that managed and external paths resolve to regular files
  before opening them. A pre-existing FIFO can otherwise wait for a
  writer. Keep the existing typed I/O errors and missing-path handling.
  This check does not make metadata and open atomic. Revisit it when
  ref has a file type policy for automatic startup reads.
- Symlink mode checks the original bytes and absence of a managed
  entry on both sides of the edit. The selected mirror passes the
  expected staged bytes and selection to a test `RuntimeGate` and
  reports the committed snapshot version and an operation ID.
  This verifies the shared mutation gate. No core process is launched.

## Evidence and acceptance

At the base, adding the seven ref cases produced four passes and three
failures. There was no receipt for a missing managed copy or missing
external source, and the rejected invalid document lacked the specific
reason. The case with a pre-start edit passed. An additional test
changed **only** the managed copy. After the actor had handled startup,
the old implementation left the stale bytes on disk. With the fix all
eight passed. These observations concern startup only. The earlier
live watcher timeouts and the subsequent successful retries are recorded
in the [job owner contract](desktop-jobs.md). Their cause remains open.

The three-open test reuses real temporary config, data, jobs and profile
files. Cancel and drain both actors before the offline edit. Check the
old revision on reopen, a single new revision for the changed target,
and unchanged bytes, timestamp presence and revision after the next
open. Startup rejection of malformed YAML leaves both files and the
stored profile document byte-identical. A forced promotion refusal
distinguishes a valid staged file from invalid content. All fixtures
use test-owned directories and injected subscription fetchers. A
committed receipt, selected profile, timestamp and on-disk content
are checked where applicable. A missing receipt reports only a test
ID, sequence, revision and health. No subscription or file body belongs
in the diagnostic. Tokio 1.53.3 watch receivers, ractor 0.16.5 calls,
notify 8.2.0 and notify-debouncer-full 0.7.0 were checked in their
locked sources. No fixed sleep or enlarged timeout is required.

These checks are backend actor, disk and macOS file-event tests. They
do not cover process or webview launch, cross-platform notifications,
agent interaction or network changes. A healthy retry is insufficient
to prove that the earlier timeouts will never recur. Revert this commit
to roll back. No persisted schema conversion or source file restoration
is involved.

## Commands and results

Use the same isolated build settings as in the job owner contract.

```sh
cd backend
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -- client::profiles::tests::mirror_ client::profiles::tests::unreadable_mirror client::profiles::tests::external_ client::profiles::tests::invalid_external client::profiles::tests::scheduler_catches_up --test-threads=4
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol --all-features
cargo test --offline --locked -p chimera --lib client::profiles::tests::
```

Before review the focused run passed 15 tests. The default run passed 2,179 tests,
and all features passed 2,191. Five were ignored in each library run
as listed in the job owner contract. From `backend/tauri` the resulting
all-features desktop test executable was also run ten times with
`--exact --test-threads=4 --nocapture` and these four filters under
`client::profiles::tests::`. All 40 invocations passed.

- `external_mirror_change_syncs_copy_and_bumps_updated_at`
- `external_symlink_change_bumps_updated_at_without_copy`
- `external_background_commit_does_not_bypass_the_mutation_participant`
- `external_watcher_smoke_mirror_real_file_event`

The standalone desktop profile suite passed all 116 tests at that point.

The revised candidate includes the `chimera-profile-io` library. On the
first candidate three of the six new or reinforced checks failed. Pure
opens scheduled a change, a held file port left the acknowledgment
channel empty, and a device link
failed the expected `InvalidInput` check. The
mixed batch and the two strengthened live cases passed on that tree.
After the corrections, the following passed.

```sh
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io --no-fail-fast -- state::profiles::scheduler::tests:: fs_service::tests:: client::profiles::tests::mirror_ client::profiles::tests::unreadable_mirror client::profiles::tests::external_ client::profiles::tests::invalid_external client::profiles::tests::scheduler_catches_up --test-threads=4
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io --all-features
cargo test --offline --locked -p chimera --lib client::profiles::tests::
```

There were 56 focused checks, 2,235 default library tests and 2,247
with all features. The same five were ignored in both configurations.
The revised all-features executable passed all four live cases in ten
more consecutive rounds. The standalone Profiles suite passed 117
tests after the corrections.
