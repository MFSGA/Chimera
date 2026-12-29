# Profile downloads during desktop shutdown

## Scope and rollback

L2, based on `4fecd594`. Keep the download task under its pending
entry and, for a sync, under the existing Jobs run. Both manual
operations must remain available while producers are held. A failed
download must return a classified error, leave committed data alone
and allow retry. Abort and await both kinds of downloads at shutdown.
The activation, UI, agent and RPC contracts, source selection, file
formats, service and host settings stay unchanged. Revert the client
tests and actor together. Revert a dependent fatal panic hook first.

## Reference and exceptions

Use `ref@beddab47874580f81b70664d37dd92d0a626d428` and leave
`backend/chimera-runtime@9267c866` unchanged.

- `backend/nyanpasu-core/src/state/profiles/actor.rs` maps to
  `backend/chimera-core/src/state/profiles/actor.rs`. Follow
  `SyncRemote`, `RefreshRemote`, `ImportRemote`, `spawn_download`,
  both settlement messages and `post_stop`. The actor owns the handle.
  The sync job also accounts for its child through `JobContext::spawn`
  until it finishes. The job waits for the actor reply before closing
  its child scope. Ref's typed `RefreshAttemptToken` is internal.
  `nth` is visible under test support because the fixture is in Tauri.
- The client here uses the Jobs owner for application refreshes. Only
  the test adapter in ref calls `RefreshRemote` directly. Keep the
  Chimera port's typed subscription and content causes and legacy error
  text until all implementations return typed errors. Keep the existing
  common import definition and the check for stale content before a
  file write. The upstream structure of `post_stop` is exact. The full
  actor and `spawn_download` still differ.
- With the former import task, catching an unwind alone let the
  fatal callback run before returning `ImportFailed`. A refresh also
  invoked that callback and failed to settle within five seconds.
  The unguarded ref fetch would have no completion on unwind either.
  Only the polls of the fetch and validation future use
  `chimera_panics::catch_recoverable_future`. Recheck this boundary
  if upstream adopts recoverable downloads. Normal errors, ownership,
  cancellation and settlement keep separate paths.

## Regression checks

- `import_fetch_panic_returns_import_failed_and_clears_pending` and
  `refresh_fetch_panic_settles_the_job_and_allows_retry` exercise
  temporary profiles and an injected fetcher. The latter uses a
  temporary Jobs database. The first call yields, then panics. Check
  the exact error, empty import or unchanged revision and timestamp,
  a committed second operation and two calls. Only the isolated child
  installs the real recording hook. Require zero fatal callbacks and a
  completion marker as well as success, so a stale test name cannot
  pass. Each child has a 20 second limit and is killed on cancellation.
- Map ref's `client/profiles.rs` P2, P3 and P5 to
  `backend/tauri/src/client/profiles.rs`. A held producer gate still
  permits manual work. Park both download kinds, signal cancellation
  and enqueue a completion before yielding. Require both futures to
  drop, both callers to receive `ShuttingDown`, the tracker to drain,
  and YAML and source records to remain unchanged. Check a foreign
  token against the same profile, URL and fingerprint. The actor must
  reject a second attempt as `RefreshInProgress`. Jobs must also
  report `Busy`. The first port tried to observe the actor rejection
  through Jobs. Testing each layer separately preserves both checks.
  Release the original fetch and check its own result. Bounded calls
  allow ten seconds. The fixtures use the local timestamp type,
  temporary directories, the existing mock file and materialization
  ports and no real subscriptions.
- No GUI, stored user file, real HTTP, host network change or native
  process crash is exercised. The tests cover shared application and
  owner behavior. The corresponding Rust library tests are registered
  for CI when its job filters select them. Raw logs stay local.

## Verification

Run from `backend`. For the ten repetitions, select the five tests
with `fetch_panic_ held_producers_admit the_shutdown_aborts_pending
refresh_completion_must_carry --nocapture` on the same desktop test
binary. Each run must execute all five tests with no uncaught panic.

```sh
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics -- client::profiles:: state::profiles:: client::jobs:: adapters::main_thread:: desktop::main_thread:: adapters::hotkey:: --nocapture
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance --lib -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol -p chimera-profile-io -p chimera-paths -p chimera-runtime-values -p chimera-panics --all-features
cargo test --offline --locked -p chimera-jobs --tests
```
