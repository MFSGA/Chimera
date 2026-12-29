# Startup job owner and profile synchronization

## Task and scope

L2, based on Chimera `c4912a0c` and the clean pinned
`ref@beddab47874580f81b70664d37dd92d0a626d428`. The three jobs and sync
source files below are also identical in the separate read-only reference
at `02cbbfbfd1b995e76f612bb573e851d298059b29`. Keep the installed runtime
at `9267c866` and all existing data formats. Start and recover one journal
from the desktop composition root. Serve the same committed profile and
job records to the desktop and RPC. Keep public summaries independent
of the full status query and its extra history read. Preserve the
sensitive read gates and the current Main, Legacy and agent boundaries.
No host proxy, TUN, service, credential, updater, signing or CI changes.
No webview, command, scope, new actor or persistent field is required.

## Source map and convergence

- `nyanpasu-core/src/client/jobs.rs` maps into `chimera-core`. The parts
  previously in the desktop, facade and summary modules now live here.
  `capture`, `start`, `start_service`, `open_store`, `wait`,
  `Error::unusable_journal` and both run projections match the pinned
  signatures and bodies after product substitutions. Keep
  `chimera::profile_sync` on both the producer and capture side.
  `tauri/src/client/mod.rs` re-exports this module for setup, logging and
  existing test fixtures. The earlier core type paths are re-exports.
  The recovery tests moved with the implementation.
- The live `ProfilesClient` holds the job handle in this version.
  `profile_sync_target`, `profile_sync_key`, `profile_sync_status_of` and
  the five reads run on that client. `ChimeraClient` delegates to it.
  Keep this difference until profile-client composition matches ref.
  The full status still includes `source` for interface compatibility and
  `latest_run_sequence` for `frontend/interface/src/ipc/use-profile-sync.ts`.
  Preserve both until consumers and their history invalidation converge.
  The safe status view explicitly excludes both. A missing test facade
  dependency is reported as unavailable. Full reads retain `ProfilesError`.
- `state/profiles/jobs.rs` awaits the shared owner. Its typed HTTP failure
  now uses the upstream `subscription_http_status` and numerical status
  for future full history records. Existing records remain readable.
  Public summaries only expose the outcome kind. Keep the local generic
  fetch, busy and RPC cases until the actor's error types converge.
  Registration still uses local commit receipts and time values.
- All five functions under `nyanpasu-rpc/src/commands/profile/sync.rs`
  match after branding. Preserve the local HTTP-only registration and
  the separate Tauri command adapters until shared registration converges.
  `ProfileSyncReadError` comes from core `client/error.rs`. Public RPC
  maps the four safe reasons to the existing protocol variants.
  Full-visibility clients receive the corresponding typed
  `IpcErrorKind::ProfileSyncRead`. Desktop
  errors keep their string shape and use the fixed messages. Specta
  regeneration changes comments only. The two UI entry points still
  consume the same generated API.
- `ref/backend/nyanpasu-runtime` at `d87da5e0` supplies
  `crates/nyanpasu-utils/src/redb_ext.rs`. The local runtime lacks that
  module. Keep it in core until a compatible runtime supplies it.
  The lockfile resolves redb 4.4.0 for desktop, jobs and core. Set the
  core manifest minimum accordingly for `CursorError`. Keep the current
  journal version and lockfile. A wrapped storage failure retains its
  classification. Permission failure, unordered keys and a held file
  cannot authorize rebuilding the journal. The local direct storage
  failure assertion remains alongside the cursor cases.

## Test contract

Use temporary directories, an isolated profile actor and mutation
coordinator, a real jobs owner with redb and an injected fetcher returning
HTTP 503 exactly once. Disable automatic refresh in the fixture. Perform
a manual sync and wait for the real job to settle. Read the full record
and its admitted sequence through the application facade and compare
with the production RPC registry in memory. A viewer receives the same
run ID, outcome and history limit without URL, status code, owner text
or extensions. It must be refused full logs, history and status. A writer
receives the same full history. A missing profile, a local file and a bad
cursor each produce their own safe reason. A separate projection test
covers availability and checks a wrapped private cause. Previously typed
HTTP responses collapsed to the generic download category and summary
calls returned a full-query error type.

No repeated mutations or sleeps. The inherited settle helper yields for
at most five seconds. Drop the clients, cancel the owner, close the
tracker and wait for completion before temporary data goes away. A
separate reopen test checks ten retained runs. Recovery cases inspect
the original files, evidence count, link targets and rebuilt contents.
The locked Tokio 1.53.3, tokio-util 0.7.19 tracker and redb 4.4.0 error
sources were checked locally. Record only sanitized assertion failures.
A second private redb
fixture inserts an index entry without its run. The full status exposes
the missing record error, the history summary reports unavailable, and
the status summary still succeeds through the scheduler. This uses the
actual jobs storage and no replacement service.
The in-memory transport uses test principals and has no real HTTP
session. No cold desktop restart, external subscription, real daemon,
native UI or network behavior is claimed. Desktop WebDriver rules are
out of scope for these actor, storage and transport tests.

## Checks

From `backend`, use the repository's nightly 2026-12-24 rustc and
rustdoc with available nightly 2026-11-23 Cargo and rustfmt, an
isolated target and dev debug info disabled.

```sh
cargo test --offline --locked -p chimera-jobs --tests
cargo test --offline --locked -p chimera --lib specta_export::tests::update_typescript_bindings -- --exact --ignored
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol --lib
cargo test --offline --locked -p chimera -p chimera-rpc -p chimera-core -p chimera-owner-support -p chimera-single-instance -p chimera-jobs -p chimera-persistence -p chimera-rpc-protocol --lib --all-features
```

The job integrations passed 45 tests and the explicit binding writer
passed once. The library runs include the recovery and redb tests as
well as the operator and viewer registry calls above. The normal
library runs ignore the binding writer, dictionary writer, two
measurements and a subprocess-only fixture.

From the workspace root, run these in order to avoid sharing a
partially regenerated language module.

```sh
pnpm exec vitest run frontend/chimera/tests/profile-sync-history.test.ts frontend/chimera/tests/dashboard-widget-operations.test.ts frontend/chimera/tests/profile-content-summary.test.ts
pnpm typecheck
pnpm lint:frontend-boundaries
pnpm exec prettier --check frontend/interface/src/ipc/bindings.ts
pnpm test:frontend
git diff --check
```

All 18 focused and all 916 frontend tests passed. Type checking,
generated interface formatting and boundary checks passed. Real
desktop E2E, live service operations, platform installers and remote
CI are outside this evidence. Roll back this commit as one unit,
after reverting any dependent setup changes. No data restore,
tag move or lockfile update is needed.

Before the review corrections, 2,168 default library tests passed and five were ignored.
In the first all-features run after cursor support, three existing
external mirror tests in the desktop package timed out waiting for
`updated_at` at five seconds (924 passed, one ignored, later packages
did not run). No UI was involved. The same binary with
`client::profiles::tests::external_ --test-threads=4 --nocapture`
then passed four tests on each of eight runs. The unchanged
all-features command passed 2,180 tests with five ignored on rerun.
This does not establish the original timeout cause or a fix. Assess
the external producer path separately. In particular, ref compares
managed and external copies on startup independently of live events.

Independent review found a missing structured reason for full readers.
The new Operator assertion for a missing profile returned no domain
error before the correction. Afterward both roles returned the expected
typed errors for all three fixture requests. The separate orphan index
test also passed. The refreshed default run passed 2,169 and the
all-features run passed 2,181, each with five ignored. These results
include the revised tests and do not explain the earlier timeouts.
