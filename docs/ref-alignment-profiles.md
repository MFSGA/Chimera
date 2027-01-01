# Profile alignment record

## DIFF-PROFILE-01: typed Profile client and runtime migration

- Reference commit: `5331747c06a5f42eeabb3e225a1e77a83f480549`; `/Users/adam/Desktop/int/Chimera/ref` was clean when checked.
- Reference paths and symbols:
  - `frontend/interface/src/ipc/use-profile.ts`: `ProfileItem_Serialize`, `ProfileId`, `getRemoteSource`, `isRemoteItem`, `scopedTransformsOf`, and `useProfile` operations.
  - `backend/tauri/src/client/mod.rs`: `NyanpasuClient::{get_profiles, add_profile, create_profile, import_profile, refresh_profile, delete_profile, reorder_profile, patch_profile_metadata, patch_remote_profile_options, replace_profile_definition, activate_profile, set_global_transforms, set_profile_valid_fields, get_profile_materialized_path, read_profile_file, save_profile_file}`.
  - `backend/tauri/src/client/application_workflow/{mod.rs,mutation.rs,participant.rs,workflow.rs,tcc.rs}`: `ApplicationWorkflowClient`, `ApplicationMutationParticipant<T>`, `DomainChange`, `MutationDomain`, `MutationRequest`, `TryAck`, and the tracked Try/decision/Confirm-or-Cancel lifecycle; `backend/tauri/src/state/mutation.rs`: startup `MutationCoordinator`.
  - `backend/tauri/src/client/profiles.rs` and `backend/tauri/src/state/profiles/{actor.rs,ports.rs,scheduler.rs}`: `ProfilesClient`, `ProfilesActor`, file/materialization ports, and remote refresh scheduling.
  - `backend/tauri/src/enhance/runtime_builder.rs`: `RuntimeBuilder` over typed `Profiles`.
  - `backend/tauri/src/enhance/script/js.rs`: `JSRunner` and `utils::wrap_script_if_not_esm`, which accepts ESM default exports and the reference's `function main(config)` script form.
- Chimera paths and symbols:
  - `frontend/interface/src/ipc/use-profile.ts`, `profile-bindings.ts`, and `query-options.ts`: same Profile helper names, `queries`/`mutations` options, operation names, query key, mutation keys, and invoke error semantics, adapted to Chimera's generated `commands` binding.
  - `backend/tauri/src/client/mod.rs`: corresponding `ChimeraClient` methods, in the same facade module as ref and with matching method names; IPC commands call these methods directly.
  - `backend/tauri/src/client/application_workflow/{mod.rs,mutation.rs,participant.rs,workflow.rs,tcc.rs}`: corresponding transaction/workflow names and Profile-only `MutationDomain`; the ref-shaped `ApplicationWorkflowActor` owns the lifecycle queue and holds Profile mutations through the source decision and runtime confirmation or compensation. `ApplicationMutationParticipant<Profiles>` hands work to that actor and waits for settlement on commit/rollback. `backend/tauri/src/state/mutation.rs` connects the Profile participant to it.
  - `backend/tauri/src/client/profiles.rs` and `backend/tauri/src/state/profiles/{actor.rs,ports.rs,scheduler.rs}`: typed actor client and domain operations.
  - `backend/tauri/src/client/application_workflow/inputs.rs`, `backend/tauri/src/client/core_lifecycle/workflow.rs`, `backend/tauri/src/core/actor_v2/local_runtime.rs`, and `backend/tauri/src/enhance/runtime_builder.rs`: `RuntimeInputs` captures the active Profile source files and staged overlay once; target identity, check, prepare, and deferred retry use that same snapshot through the CoreFacade adapter.
  - `backend/tauri/src/enhance/script/js.rs`: matching `JSRunner` and `utils::wrap_script_if_not_esm` symbols; the wrapper uses the same OXC AST strategy and dependency version, while QuickJS remains Chimera's execution-engine adapter.
- Category: temporary migration, with legacy UI, E2E, and agent kept as supported extension points.
- Difference and reason: Chimera retains its `CoreLifecycleClient` and `CoreFacade` boundary for local and Chimera Service execution. Profile mutations enter the same serialized `ApplicationWorkflowActor` queue as core lifecycle commands and hold its active slot through the authoritative source decision, runtime confirmation, or compensation. `MutationRequest` carries an additional completion channel so the source participant can wait for Confirm/Cancel, including after its prepare waiter times out. Profile operations use ref's `OperationId` identity. A typed, known-not-admitted `QueueFull` result may be deferred for `Save` commands and schedules a rebuild after source commit; other runtime failures fail the Profile transaction closed. Rollback restores the exact confirmed runtime receipt; if the observed runtime already matches that baseline, it skips a redundant restore. A candidate's UI/runtime product remains held until the source decision commits, and `replaced` follows the core's `Started`/`Restarted`/`Switched` result as in ref. A stopped core still builds and checks a Profile candidate but is never started by the save. The internal `RecoveryContext` now records the source decision, mutation stage, baseline, and target receipt; the next mutation can recover the baseline after Abort or reapply the committed target after Confirm failed. These paths are covered with isolated workflow and candidate-file tests. The Profile path now carries ref-shaped `RuntimePrepareOutcome`, `MutationReceipt`, `MutationConclusion`, and `CheckRecord` through Try and source settlement; `MutationCoordinator` projects that internal receipt to Chimera's existing public `RuntimeCommitStatus` and degradation contract. Successful checks preserve `Passed` versus `Skipped`, and the policy's typed `disposition` now gates known-not-admitted QueueFull deferral. Typed `RuntimeCheckOutcome`/`RuntimeCheckUnavailable` cross the core facade and lifecycle adapter, preserving rejected, skipped, and unserviceable check evidence; candidate-staging failures are classified transient, matching ref. Chimera adds `CheckRecord::Rejected` to correct ref's current rejection branch, which otherwise leaves the record `NotOwed`. QueueFull and retryable check failures retain a stable `RuntimeInputs::target_key`, ref-shaped `DeferredTarget`, and bounded 1/5/30-second retry budget. The key covers the complete current Profile file closure; target digest, check, prepare, and scheduled retry consume one captured app/clash/Profile/content snapshot. Unserviceable dependency checks wait and retry without spending the automatic apply budget; a user-stopped core is not started by retry. Deterministic failures block retry and uncertain outcomes enter recovery. An unresolved source-resource abort remains fail-closed until the source transaction is recovered. Application/clash writers have not joined this participant; those remain convergence work, not permanent product exceptions. Chimera's generated IPC file exposes direct `commands` but does not generate ref's `queries`/`mutations` descriptors, so `profile-bindings.ts` exports the corresponding typed Profile descriptors without editing generated output. Its `RemoteProfileImportMode::Direct` and global-transform mutations remain explicit Chimera extensions. In the transform path, `JSRunner` now uses ref's OXC `FunctionVisitor`/`wrap_script_if_not_esm` strategy and accepts both supported script forms; it keeps QuickJS for execution and enforces Chimera's memory budget through a capped allocator because `Runtime::set_memory_limit` is a no-op with a custom allocator. Parsing the original, untrimmed source also avoids the span offset error that would result from inserting into a source with leading whitespace. These engine and memory-isolation choices are Chimera runtime adapters, not a change to Profile's public transform contract.
- Shared entry points: main UI and legacy UI call `useProfile`; IPC calls the `ChimeraClient` Profile methods; agent diagnostics reads the same typed Profile snapshot. The legacy presentation remains supported. The `RemoteProfileImportMode::Direct` option remains a Chimera IPC/import extension and maps to remote fetch options at the command boundary.
- Data and runtime: startup runs the Profile schema migration before constructing `ProfilesClient`. The production runtime builder requires typed Profiles and staged file content; production callers no longer initialize or read the old `Config::profiles()` store. The former test-only legacy profile adapter has been removed; client tests use the typed `ProfilesClient` actor. Migration recovery/backup behavior remains owned by `core/migration/modules/profiles.rs`.
- Verification: the corresponding `ref/backend/tauri/src/client/profiles.rs` client regression suite is ported, changing only `nyanpasu_*` package namespaces and the YAML value type (`serde_yaml_ng`). This follow-up restores three `ProfilesActor` reference regressions, adds a `RuntimeBuilder` transform golden test, ports the reference `JSRunner` wrapper cases with leading-whitespace span coverage, and adds source-transaction/TCC integration tests against a deterministic Profile runtime port. Earlier focused results: Profile client 66/66, Profile TCC 6/6 (commit, source abort/restore, safe deferral, failed restore, queue-full classification, and prepare timeout), `MutationCoordinator` recovery-receipt test 1/1, actor 3/3, RuntimeBuilder 6/6, and JS runner 15/15 (including the memory cap). In this continuation, `cargo check --manifest-path backend/Cargo.toml -p chimera --tests` passed; Profile TCC passed 11/11; frozen `RuntimeInputs` passed 3/3 (input digest and file capture/overlay/error evidence); core lifecycle actor passed 20/20; local runtime passed 5/5; core facade passed 5/5; typed check failure mapping passed 3/3; retry budget passed 1/1; and `git diff --check` passed. `cargo fmt --manifest-path backend/Cargo.toml --all` completed with stable-rustfmt warnings for nightly-only options. Earlier backend `cargo fmt --check`, `git diff --check`, and `cargo clippy --all-targets` passed; Clippy emits existing workspace warnings. Frontend typecheck/boundary lint, registered E2E harness unit suite (17/17), and `pnpm e2e:tauri:build` results are from the previous pass. The JS checks ran under Node 24.19.0 and pnpm 11.19.0, with nested packages using Node 22.23.3; the workspace declares Node 24.21.0 and pnpm 12.3.4, so pnpm emitted engine warnings. Desktop suites were not run: this Mac currently has a Nyanpasu `mihomo` process using the host runtime, and the harness documentation says isolated files do not isolate host networking; run them on a dedicated runner or VM. The Windows-only legacy onboarding spec was also not exercised on macOS. `pnpm prepare:check` previously could not run because Deno is unavailable. The fake runtime tests verify orchestration and compensation, not a live core/service runtime. No live Chimera core, Chimera Service, network subscription, upgrade/restart, or legacy desktop flow was exercised in this pass.
- Convergence condition: recover unsettled source resources explicitly; then migrate application and clash writers onto the shared participant/TCC contract and exercise host-backed runtime paths while preserving the legacy UI.

## DIFF-PROFILE-02: reject failed transform candidates

- Reference commit: `def0dbf2716ff972255be47924401b60db7d482c`; local `ref/` was clean.
- Reference paths and symbols: `backend/nyanpasu-config/src/runtime/executor/{artifact.rs,mod.rs}` (`RuntimeArtifact::transform_failures`, `TransformFailure`, `LogSink::failed_profile`); `backend/tauri/src/enhance/runtime_builder.rs` (`RuntimeBuilder::validate_transforms`, `RuntimeBuildError::TransformsFailed`); `backend/tauri/src/client/application_workflow/adapters.rs` (`FsRuntimeBuildAdapter::build` strict candidate validation).
- Chimera paths and symbols: corresponding `backend/chimera-config/src/runtime/executor/{artifact.rs,mod.rs}`; `backend/tauri/src/enhance/runtime_builder.rs` and `config/core.rs`; `backend/tauri/src/core/actor_v2/local_runtime.rs::publish_transform_failure`; `backend/tauri/src/client/mod.rs` failure diagnostic invalidation; main and profile editor catch handlers.
- Category: shared behavior alignment with a Chimera UI diagnostics adapter.
- Difference and reason: the executor remains lenient and passes config through after a transform failure, matching ref. Candidate validation rejects the artifact before the TCC can commit the candidate. Chimera preserves the rejected attempt's anchored logs, maps the first failed Profile transform into its existing `RuntimeTransformFailure` shape, and refreshes diagnostics after the transaction rejects. The main transform-chain editor uses a nonblocking in-app notice when a new scoped/global failure diagnostic identifies the rejected candidate; the detailed row remains available with the draft. Unrelated errors retain the reference-style native error dialog. This adapts the UI boundary because Chimera's strict candidate rejection is an extension absent from ref and the existing diagnostic row already carries the actionable error. The strictness flag follows ref's adapter contract; current local Profile candidate call sites request strict validation. A Profile-less legacy runtime build does not enter this candidate path.
- Shared entry points and affected data/runtime: Profile mutations from the main chain editor and profile editor continue through the shared `ChimeraClient` and Profile transaction. Legacy UI operations retain the same backend contract; no separate runtime or file mutation path was added. Failed candidates must leave the persisted Profile definition/file and applied runtime revision unchanged.
- Verification: executor tests cover failure metadata and overlay failure; a RuntimeBuilder test executes a real failing JavaScript transform and checks anchored rejection diagnostics. Desktop UI cases and exact CI results are recorded in [the transform candidate test contract](testing/contracts/profile-transform-candidate-rejection.md). Local macOS WebKit did not render the chain editor, so those desktop assertions remain dependent on the Windows Edge PR workflow.
- Convergence condition: keep failure-to-`RuntimeTransformFailure` translation at the runtime/UI boundary while Chimera retains its diagnostics contract. Reassess only if the shared runtime diagnostic API adopts the upstream `RuntimeBuildError` representation; continue testing main and legacy mutation callers against the same TCC.

## DIFF-PROFILE-03: reference-aligned transform-chain editor

- Objective: align the main Profile UI's scoped and global transform-chain editor with the pinned `ref/` implementation while preserving Chimera's candidate-rejection diagnostics and shared Profile mutations.
- Explicit non-goals: add a second Profile/sync implementation; add sync-history UI without its backend read APIs; change persisted Profile or IPC schemas; redesign the legacy UI; add agent-specific mutation logic.
- Acceptance criteria: the Profile detail page exposes a scoped editor for config Profiles; the global transforms have a dedicated route and navigation entry; both flows retain draft, add/remove, reorder, apply/reset, diagnostics, and failed-candidate recovery; mutations continue through `useProfile`; registered E2E assertions describe the inline UI accurately.
- Changed interfaces: frontend route tree gains `/main/profiles/global`; main Profile detail and navigation use the shared editor. `@dnd-kit/collision` is added to `chimera-ui` to match the reference editor dependency. No Rust, generated IPC binding, stored data, or public mutation contract changes.
- Risk: L2, because the editor changes a UI that writes persisted Profile configuration and triggers runtime validation. Rollback: restore the previous modal editor and its entry points, remove the global route and its generated route entry, and revert the dependency, locale, and E2E changes; backend Profile APIs are unchanged.
- Required approval: L2. The maintainer explicitly approved commit/push after review. Merge still depends on the current branch's required CI and desktop E2E checks.
- Reference implementation source read: `ref/` commit `31019da14006b384b3272c72b4088179a9e72c47`. The existing local ref checkout was at `685042aaedaea26a591900be0b494dfe8efd79b0` with a dirty worktree, so the reviewed source was read by commit SHA without changing that checkout. Upstream commit `685042aa` extracts the inline whole-item drag sensors into a shared utility; the transform-chain editor behavior is otherwise unchanged from `1a037228`. The upstream browser test also added a post-commit focus retry, while the separate Profile sync-interval editor changed in `14d916ac` and is handled by the auto-update alignment batch.
- Reference paths and symbols: `frontend/nyanpasu/src/pages/(main)/main/profiles/<type>/detail/_modules/{chian-editor-card.tsx,transform-chain-column.tsx}` (`ChianEditorCard`, `TransformChainEditor`, `TransformChainColumn`, `deriveColumns`, `reconcileCandidates`); `frontend/nyanpasu/src/utils/dnd-sensors.ts` (`WHOLE_ITEM_DRAG_SENSORS`); `.../profiles/global/route.tsx`; `.../profiles/<type>/detail/$uid.tsx`; `.../profiles/<type>/_modules/{profiles-header.tsx,utils.ts}`; `.../profiles/_modules/profiles-navigate.tsx`; `frontend/nyanpasu/tests/transform-chain-editor.browser.test.tsx`.
- Chimera paths and symbols: matching files under `frontend/chimera/src/pages/(main)/main/profiles/`, `frontend/chimera/src/utils/dnd-sensors.ts` (`WHOLE_ITEM_DRAG_SENSORS`), the generated `routeTree.gen.ts`, locale message catalogs, and `tauri-e2e/specs/profile-transform-chain-ui.e2e.ts`. `ChianEditorCard` and `TransformChainEditor` use Chimera's `useProfile`, `replaceDefinition`, and `setGlobalTransforms` operations; `isChainProfile` and `profileTypeOf` preserve the upstream helper names.
- Difference and reason: Chimera retains its existing row-level runtime logs/failure diagnostics, localized native error dialog for unrelated failures, and nonblocking notice for a newly rejected transform candidate. Move-up/down buttons supplement reference drag-and-drop for keyboard accessibility and deterministic desktop automation; the first/last boundary buttons disable when a move would be a no-op. Existing `data-slot` hooks remain as narrow test compatibility selectors. The old modal becomes an inline scoped card, matching the reference presentation. Global editing moves to the reference-shaped `/main/profiles/global` route.
- Shared entry points and retained behavior: the main Profile detail action scrolls to the inline editor; the main sidebar and Profile header navigate to the global editor. No transform-chain UI exists under Chimera's legacy Profile routes, so the legacy presentation is unchanged. The editor continues to call the same shared Profile API used by other application surfaces; no agent-side business path is added.
- Coverage and current limits: the spec remains registered in the `profiles` suite and verifies scoped/global reset discards an unsaved draft without changing the persisted list, persisted order, applied runtime revision, diagnostics, rejection, and repair. The action-card check requests a 1240×360 window and uses actual viewport measurements to ensure the editor center starts outside the visible area, clicks the real action, and waits for the fit-aware scroll target before restoring 1240×720. Failure cases wait for the authoritative runtime diagnostic to advance before checking the matching UI row. Its `afterEach` hook restores the regular size even if the assertion fails. Windows Edge CI must verify these assertions on the updated commit; historical passing runs do not cover the final scroll or diagnostic wait changes.
- Reverification on master-based worktree `codex/profile-transform-chain-final` at base `6b5fba41`: `pnpm prepare:check` passed after initializing the pinned runtime submodule; `pnpm typecheck` passed; `pnpm --filter=chimera-ui build` passed; `pnpm --filter @chimera/tauri-e2e typecheck` passed; `pnpm --filter @chimera/tauri-e2e test:unit` passed 25/25; `pnpm lint:frontend-boundaries`, focused Oxlint, focused Prettier, and `git diff --check` passed. The missing Paraglide output was generated with temporary local copies of the configured message-format 4.5.3 and m-function-matcher 2.3.0 plugins after the default remote plugin loading stalled; `settings.json` was restored, and generated outputs/plugin copies are not part of the diff. Independent review of the final base and merged locale catalogs found no remaining code blockers before the final typecheck correction.
- The production build reported existing large-chunk and ineffective-ripple dynamic-import warnings; it completed successfully. The new transform-chain row's `isLast` prop was initially omitted from `ItemContent` destructuring and was caught by the final full frontend typecheck; it is now destructured and the check passes. Windows Edge CI must still verify the desktop spec on the pushed SHA.
- Separate upstream gap: the same reference Profile detail route also renders `SyncHistoryCard` for remote Profiles. Its implementation depends on `useProfileSyncStatus`, `useProfileSyncRuns`, and `useProfileSyncLogs`, backed by ref IPC commands `get_profile_sync_status`, `get_profile_sync_runs`, and `get_profile_sync_logs`. Chimera currently has no matching frontend hooks or IPC commands, so this related upstream capability remains unimplemented and needs its own backend/application-API migration and verification. It is not represented as completed here.
- Convergence condition: after this editor migration is accepted and the desktop suite passes, decide whether to align sync history as a separate end-to-end backend/API/UI batch; do not port only the reference card without its shared data contract.

## DIFF-PROFILE-05: durable Profile sync history

- Reference commit: `c08aa9d9a17953aa2464cdae61390d5c3f9afbc7`; local `ref/` was clean.
- Reference paths and symbols: `backend/tauri/src/state/profiles/{jobs.rs,error.rs}` (`sync_error`, `ProfilesError`, `SubscriptionFetchError`); `backend/tauri/src/client/{jobs.rs,profiles.rs}`; `frontend/nyanpasu/src/pages/(main)/main/profiles/$type/detail/_modules/sync-history-card.tsx`; RPC DTOs in `frontend/rpc/src/rpc-bindings.ts`.
- Chimera paths and symbols: `backend/chimera-jobs/`; `backend/tauri/src/state/profiles/{jobs.rs,actor.rs}`; `backend/tauri/src/client/{jobs.rs,profiles.rs}`; `backend/tauri/src/utils/exit.rs`; generated `frontend/interface/src/ipc/bindings.ts`; shared `frontend/interface/src/ipc/use-profile-sync.ts`; main UI `sync-history-card.tsx`; E2E `tauri-e2e/specs/profile-auto-update.e2e.ts`.
- Category: shared behavior alignment, with the durable job journal and history UI as product capability and E2E as a supported extension.
- Difference and reason: Profile sync admission, scheduling, retained run/log pages, status, and coordinated shutdown follow ref's Jobs owner and ProfilesActor integration. Chimera's Profile actor still represents several refresh failures as `ProfilesError::RefreshFailed { message }`, while ref exposes typed variants. `state/profiles/jobs.rs::sync_error` therefore maps those legacy messages to safe job error codes using string predicates. This is a temporary compatibility adapter: public messages remain generic and tests verify the known categories without exposing subscription URLs or response details.
- Shared entry points: manual refresh through the main and legacy UIs and scheduled refresh use the same `ProfilesClient`/`ProfilesActor` and durable Jobs store. Both UIs read the same generated status, run, and log commands; the shared hook invalidates history when manual mutations settle, the schedule deadline advances, or the retained latest admission sequence changes. Shutdown, updater installation, and Windows exit readiness wait for registered Jobs/Profile task owners before cleanup completes.
- Verification: reference path/symbol review used the pinned commit above; `cargo test ... client::profiles::tests::` passed 72/72, exit-gate tests 4/4, job error mapping tests 2/2, Specta binding freshness 1/1, frontend history utility tests 5/5, interface and E2E TypeScript checks, Rust formatting, `git diff --check`, and `deno run -A scripts/check.ts` passed. Targeted Prettier initially found one formatting issue in the new card, which was fixed; desktop E2E and an updater-install-failure/restart process test were not run in this local pass. See [the test contract](testing/contracts/profile-sync-history.md) for the verification boundary and cleanup details.
- Convergence condition: replace the string-predicate mapping when the shared refresh path exposes typed error variants corresponding to ref's `SubscriptionFetchError` and `ProfilesError`; preserve the current safe public messages and tests. Recheck this adapter whenever refresh errors change, and remove the string mapping only after callers and serialized outcomes use the typed variants end to end.

## DIFF-PROFILE-06: hold background Profile producers through core startup

- Objective: prevent scheduled subscription refresh, external-file watchers, and materialization-journal polling from running before core startup reconciliation has completed.
- Explicit non-goals: change Profile persistence or IPC DTOs; delay manual Profile operations; change startup's existing error reporting; create a separate sync owner for the main UI, legacy UI, or agent.
- Reference implementation: `ref` commit `31019da14006b384b3272c72b4088179a9e72c47`. Read `backend/tauri/src/state/profiles/actor.rs` (`ProducerGate`, `pre_start`, `reconcile_committed`, `start_producers`, and guarded producer messages), `backend/tauri/src/client/profiles.rs` (`ProfilesClient::start_producers`), and `backend/tauri/src/utils/resolve.rs` (`startup_reconcile` followed by `start_background_sources`). The source was read directly from that commit object; the checked-out reference worktree was left untouched.
- Chimera mapping: the same actor paths live in `backend/tauri/src/state/profiles/actor.rs`; `ProfilesClient::start_producers` is in `backend/tauri/src/client/profiles.rs`; `ChimeraClient::init_core` awaits `CoreLifecycleClient::startup_reconcile`, which returns a terminal-operation wrapper, and then awaits producer registration. `backend/tauri/src/utils/resolve.rs::resolve_setup` awaits `init_core`. The main subscription card reads scheduler `next_run_at` through `useProfileSyncStatus`, matching the ref's `SubscriptionCard` rather than deriving a deadline from `updated_at + update_interval`.
- Changed interfaces: `ChimeraClient::init_core` becomes async and is awaited by setup; the internal typed client adds an async `start_producers` actor call that returns after the actor completes its best-effort registration attempt for scheduled jobs and external watchers. No public IPC, generated binding, persisted-data, or agent tool contract changes. Main and legacy UI operations continue to use the same Profile client; the agent continues to use the shared application API.
- Difference and reason: startup releases producers after a terminal lifecycle response, including a completed reconciliation whose inner result is an error, matching ref's behavior after its startup workflow returns. The release call waits for the actor to finish registering background producers; a fire-and-forget cast allowed the app or tests to advance time/change an external file before the scheduler or watcher was actually ready. Manual refresh/import remain available while held. Scheduled refresh messages, external-file events, and journal reconciliation messages are ignored until release. This closes the previous race where `post_start` began background work while `resolve_setup` only queued startup reconciliation. If the lifecycle client fails before returning a terminal reply, startup logs that Profile background producers remain held; the app must restart after the lifecycle actor recovers. This preserves the gate when the operation outcome is unknown instead of launching background work against a possibly unreconciled core.
- Risk and rollback: L2, because this changes core startup ordering and Profile scheduling/runtime coordination. Roll back the producer-gate changes in the Profiles actor/client and restore the previous `init_core` startup enqueue; this also restores the former immediate post-start producer behavior.
- Required approval: L2. The maintainer explicitly approved submitting and pushing the Profile-sync batch after independent review. Merge remains gated by current required checks and review.
- Verification: `cargo +nightly test --manifest-path backend/Cargo.toml --locked -p chimera startup_reconcile -- --nocapture` passed 2/2; `cargo +nightly test --manifest-path backend/Cargo.toml --locked -p chimera client::profiles::tests:: -- --test-threads=4` passed 72/72 after changing producer startup to await actor registration. The suite covers scheduled startup/catch-up and held external-file events, and now completes reliably without racing the asynchronous release message. `cargo clippy --manifest-path ./backend/Cargo.toml --all-targets --all-features`, package-scoped rustfmt, and `git diff --check` passed; Clippy reports existing warnings. Desktop startup/UI E2E has not yet run for this follow-up.
- Convergence condition: keep producer startup tied to the terminal reply from `CoreLifecycleClient::startup_reconcile`. If `resolve_setup` becomes asynchronous, move the await there without changing the gate semantics; retain a startup-ordering regression in the Profile actor suite.

## 2026-12-30 — Desktop Boa integration (partial, L2)

Baseline `ref@beddab47874580f81b70664d37dd92d0a626d428`. The maintainer approved the Boa migration and module loader/cache. Scope is desktop transform execution. No persisted profile schema change, new RPC, Lua replacement, service change or release switch.

- `backend/boa_utils` maps directly to the same path. Preserve `nyan:` imports and `nyanpasu.defineTransform.v1` as script protocol identifiers. The pinned include_url_macro embeds the four upstream JS packages at build time. A fresh Boa build may need network access even if Cargo has cached crates.
- `nyanpasu-config/src/script_transform.rs` and `nyanpasu-scripts/src/{js,js_manifest,js_storage}.rs` map to the corresponding Chimera crates. Existing Oxc 0.152 returns a string directly. Keep serde_yaml at the existing runner boundary. The executor's additive `run_with_context` lets legacy runners retain `run`. Pass read-only transform and target IDs for scoped, composition and global transforms. Builtins have no transform ID. Persisted option overrides, storage revision invalidation and manifest UI are pending.
- `tauri/src/setup.rs` and `adapters/script_extensions` use the existing Tauri runtime, scripts directory, HTTP loader, 30-day cache and shared storage port. The local Core facade also builds snapshots in Chimera. Pass the same factory to both consumers so a startup build and a reconciler rebuild select the same engine.
- With `script-javascript`, use Boa 0.22 and the upstream strict sandbox settings. The unmodified bounded executor discards native async jobs. The fixture import failed with “the script didn't finish”. Process native jobs under the same count and deadline and cancel pending HTTP work when the import is dropped. Recheck against upstream before removing these changes.
- QuickJS remains the default in `quickjs.rs`. Its allocator enforces 32 MiB and its interrupt handler checks a 750 ms budget. In-process Boa does not enforce the same memory ceiling. Keep the desktop feature opt-in pending equivalent isolation, module permissions and packaging review. The optional host loader can access files beneath the scripts root and initiate HTTP requests. No automatic fallback after a Boa error. Roll back by building without the feature. No storage deletion is needed.

Verification contract: use temporary directories and injected loopback/fixture sources. The adapter must execute an imported async transform, return the expected mode and forward the console entry. The host must preserve factory identity. A stalled request must close on cancellation. Cache checks cover expiry, corruption, concurrent publication and loading. These checks do not exercise live subscriptions, either desktop UI or agent interactions.

Local macOS arm64 results with pinned nightly, Cargo offline/locked and dev debug symbols disabled. Default desktop check and Boa desktop test-target check passed. Targeted commands from `backend/` passed.

- `cargo test -p chimera-scripts --features boa --lib -- js::test:: boa_adapter` (25)
- `cargo test -p chimera --features script-javascript --lib -- adapters::script_extensions::http::tests:: local_runtime_preserves_the_reconciler_script_factory` (8)
- `cargo test -p chimera-config --lib script_transform::tests` (4)

### 2026-12-30 — Desktop Boa default and shared configuration builds

This L2 change supersedes the opt-in desktop stage above. Baseline `beddab47874580f81b70664d37dd92d0a626d428` is unchanged. Map backend nyanpasu crates to chimera crates and keep SDK protocol names. The approved engine switch covers desktop builds. No new UI, agent command, host setting or data migration is required. Roll back the engine, build wiring and generated bindings together and preserve user profiles and storage.

The following 51 production functions were ported or adapted. Counts include changed callers, exclude tests and do not imply identical source.

| Backend mapping                                                        | Functions                                                                                                                                                                                                                                                                                                                                                                                      |
| ---------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| core client/mod.rs → client/profile_operations.rs and profiles.rs (14) | script_storage, require_script_storage, ensure_transform_profile_exists, ensure_target_config_profile_exists, list_script_storage_items, notify_script_storage_changed, set_script_storage_item, delete_script_storage_item, clear_script_storage, read_script_transform_entry, get_script_transform_options, set_script_transform_options, reset_script_transform_options, set_script_options |
| scripts lua/storage.rs and ordered_map.rs (10)                         | from_parts, require_session, to_lua_err, require_lua_key, parse_lua_options, json_to_yaml, lua_value_to_strict_json, convert_lua_table, register, entries                                                                                                                                                                                                                                      |
| scripts lua/console.rs and lua/mod.rs (11)                             | emit, add, register_lua, missing_timer, elapsed, label_of, format_args, write_value, write_table, is_identifier, run_script                                                                                                                                                                                                                                                                    |
| config runtime/executor and core client/reconciler (7)                 | apply_transform, ScriptStorageRevisionReader::{from_storage, read}, with_script_storage_revision on ProfileContentReader, capture_inputs, capture_committed_inputs, target_key                                                                                                                                                                                                                 |
| core client and tauri setup (4)                                        | RuntimeBuildPort::extract_script_manifest, RuntimeBuildService::extract_script_manifest, setup, try_new → try_new_with_args                                                                                                                                                                                                                                                                    |
| scripts adapter.rs and js.rs (5)                                       | run_with_context, extract_manifest, run_sandboxed_js_stdio_with, run_in_subprocess, process_honey_with_context                                                                                                                                                                                                                                                                                 |

Staged edits freeze the source and enter the same RuntimeBuildService snapshot build as the reconciler. Attach the revision reader at the shared content reader so candidate checks and committed captures agree. Until the upstream storage event mailbox exists here, a changed revision requests reconciliation through the existing retry path. Option writes use the existing actor with a version check after asynchronous validation and mark the touched profile for reconciliation. The named Specta type only describes the JSON wire shape.

The desktop executable also hosts the child. Cold loading took 2.775 s, so allow 10 s for readiness before the 750 ms execution deadline. GUI mappings make the server virtual address limit unsuitable. The child bounds live Rust allocations at 32 MiB, which does not bound total RSS. Revisit both differences with a dedicated helper. Scoped storage is read-only during execution. Keep restricted Lua globals and bounded logs. QuickJS remains available for builds without the desktop feature and unhosted runners until those callers migrate. Desktop execution errors never trigger an engine retry.

Local macOS acceptance checks passed with locked offline Cargo:

- `cargo test -p chimera-scripts --lib --features boa -- define_transform_tests storage_tests boa_adapter lua::console lua_runner_captures_logs lua_runner_bounds_retained_logs` (22)
- `cargo test -p chimera-config --lib transform_definition_variants_match_the_flat_wire_contract` and `cargo test -p chimera-core --lib target_identity_covers_all_runtime_inputs_but_not_gui_settings` (one each)
- `cargo test -p chimera --test script_process` (one, also passed with explicit script-javascript before switching defaults)
- `cargo test -p chimera --lib update_typescript_bindings -- --ignored` regenerated bindings. `cargo test -p chimera --lib -- typescript_bindings_are_fresh local_runtime_preserves_the_reconciler_build_service` passed both checks.

The child fixture uses an isolated host. Desktop UI flows, agent execution, Windows and Linux remain unverified.

### Backend configuration and source notifications after dde7e23d

L2. Baseline `ref` at `beddab47874580f81b70664d37dd92d0a626d428`. The objective is to treat a storage write as a source commit, check final artifacts under an explicitly supplied host policy and bring over the pure configuration document layer. The desktop default remains unrestricted. No transport, accounts, automatic sync, UI controls, agent tools, host settings or persisted migrations are enabled. Roll back this batch as a unit, including the two Cargo.lock dependency edges and the public RPC error kind.

Production function inventory for the seven new files under `nyanpasu-config/src` → `chimera-config/src` (59 bodies excluding tests and existing integration points):

| Path                | Functions | Purpose                                                             |
| ------------------- | --------: | ------------------------------------------------------------------- |
| sync/canonical.rs   |        10 | Canonical bytes and object identifiers                              |
| sync/document.rs    |        23 | Project, upgrade and apply application, Clash and profile documents |
| sync/merge.rs       |        10 | Three-way merge, conflict choices and ordering                      |
| sync/scope.rs       |         1 | Field ownership lookup                                              |
| sync/mod.rs         |         0 | Public exports                                                      |
| runtime/outbound.rs |         5 | URL and address policy                                              |
| runtime/policy.rs   |        10 | Rendered document validation                                        |

- Map NyanpasuAppConfig to ChimeraAppConfig. Keep the local window and tray behavior device-specific. Treat four unsupported theme and latency keys and unavailable default-meta keys as unknown to preserve newer remote values. The local model lacks first_run, so exercise device retention with service mode. Remove those differences when the corresponding fields arrive. Until IPv6 becomes manageable locally, project the boolean as a managed value and reject modes the local type cannot express.
- Profiles::external_profiles_in_graph follows local ProfileId members directly until composition metadata arrives. RuntimeBuildService and RuntimeBuilder share the policy for staged and committed builds. Preserve the local RuntimeBuildError return contract until candidate artifact retention is ported. The RPC projection exposes only PolicyViolation. Policy tests use the existing serde_yaml_ng dependency.
- The shared profile operations now await the existing ReconcileSource command, which dispatches SourceCommitted, instead of forcing a Retry. The local command reply covers the requested operation. The revision is diagnostic only. This does not establish ref's explicit seen.script_storage watermark or its closed-watcher behavior. Revisit with the reconciler status port. No separate legacy or agent path was introduced.

On macOS from backend, with CARGO_PROFILE_DEV_DEBUG=0:

- `cargo test --offline --locked -p chimera-config -p chimera-profile-transform -p chimera-core --lib -- sync:: runtime::policy:: runtime::outbound:: openwrt_final external_profiles_in_graph runtime_build::tests:: capture_content_ queued_reconcile_rechecks` passed 38 + 1 + 5.
- `cargo test --locked --offline -p chimera-config --no-default-features --features nesting --lib -- sync::scope:: sync::merge::` passed 16, including non-meta preservation. Disabling nesting as well fails the existing Patch derives.
- `cargo check --offline --locked -p chimera --tests` passed with warnings. No desktop, live sync, agent or cross-platform execution. The storage command was compile-checked, without a revision settlement integration test.

### Script storage settlement and failed build inspection

L2 on `codex/ref-script-storage-reconcile`, continuing the worktree above. Pinned read-only baseline `beddab47874580f81b70664d37dd92d0a626d428`, runtime `9267c866d3a02ea9e5942941a866b861b55db5ac`. This supersedes the earlier diagnostic-only revision and error-only build notes. Preserve the current desktop, legacy and agent entry points. No new remote permissions, UI controls, publication, core launch or persistent configuration migration. Roll back these related executor, contract, actor and desktop changes together, retaining the prior policy work. Anonymous archives require no conversion.

The following inventory counts 54 production function bodies ported or adapted from the corresponding backend paths. It excludes tests, trait declarations, duplicate platform implementations and other caller edits.

| Reference path → local equivalent                                                                                      | Functions                                                                                                                                                                                    | Count |
| ---------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----: |
| nyanpasu-runtime-values/src/candidate.rs → chimera-contracts/src/candidate.rs, re-exported from chimera-runtime-values | parse, as_str, fmt, try_from, from, definition                                                                                                                                               |     6 |
| nyanpasu-config/src/runtime/snapshot.rs → chimera-config                                                               | LimitedWriter write and flush, write_candidate_archive, read_candidate_archive, decode_body                                                                                                  |     5 |
| config runtime/executor/{mod,scoped,compose}.rs                                                                        | Halted at, into_failure and From, execute, run, build_scoped_file, run_composition                                                                                                           |     7 |
| profile-transform runtime_builder.rs and core client/runtime_build.rs                                                  | BuildFailure from and complete, build_with_policy, build_snapshot                                                                                                                            |     4 |
| core client/reconciler/ports.rs                                                                                        | RuntimeBuildFailure from and of_build                                                                                                                                                        |     2 |
| core client/candidate_inspection/mod.rs                                                                                | profile, of_snapshot, at, from_source, of_build, of_artifact                                                                                                                                 |     6 |
| core client/candidate_inspection/store.rs                                                                              | TempCandidateFiles new/create, Index publish/hold/trim/find, CandidateStore new/evict/evictions/subscribe_evictions/save/keep/write/inspect/hold/holds/close/release, ensure_anonymous, read |    20 |
| core client/runtime_inspection.rs                                                                                      | inspect_candidate_runtime, inspect_candidate_node                                                                                                                                            |     2 |
| core client/reconciler/mod.rs → facade.rs and status.rs                                                                | script_storage_committed, script_storage_settled                                                                                                                                             |     2 |

Shared crate names use Chimera branding. CandidateSnapshotId lives with RuntimeError to avoid a contracts ↔ runtime-values dependency cycle. The shared RPC privacy projection does not expose the internal ID. No frontend binding or new IPC method was introduced.

The local lifecycle command carries ScriptStorageCommitted through the existing serialized worker. Admission advances the monotonic source revision before dispatch. A completed round publishes the revision captured at dispatch. A stopped owner acknowledges the revision without starting a worker. Waiting ends on an idle status at or above the requested revision or a closed watcher. The direct test adapter can lack a watcher. Independent review identified a false supersession if only the dispatched copy carried the revision. The fix records it on the actor and the reviewer rechecked admission, failure IDs and shutdown.

The executor keeps Chimera's current composition members, contextual script runner, core-specific mmdb filtering and finalization. Port the upstream prefix and duplicate-name policy when the composition schema moves. The runtime path retains complete artifacts through strict validation and serialization, and valid prefixes after halts. Standalone helpers without session ownership still return the underlying build error. The promoted graph is verified against the final config before publication.

RuntimeBuildService owns the session store shared by the client and staged builds. A failed save leaves the original error intact. The store limits recent plus held entries to eight, encoded output to 16 MiB and decoded input to 64 MiB. The viewer consumes the decoded graph using existing redacted node and parent projections, avoiding a second graph copy. The desktop closes admission and releases files during shutdown. This batch connects Built failures. Prechecked and AppliedUnpublished evidence, status-driven pinning and eviction updates, and UI/agent exposure remain outside this implementation. Revisit ownership when those status routes are ported.

macOS verification from backend with CARGO_PROFILE_DEV_DEBUG=0:

- `cargo test --locked --offline -p chimera-core -p chimera-config -p chimera-profile-transform -p chimera-contracts --lib -- candidate_inspection:: candidate_archive_ candidate::tests:: script_storage_supersedes script_storage_waits runtime_build::tests:: artifact_snapshot:: missing_builtin_engine missing_transform_engine missing_selected_content openwrt_final runtime_inspection::tests::` passed 35 tests (26 core, 6 config, 2 contracts, 1 profile-transform). Includes an unpublished policy failure read back by its own ID, anonymous files, archive limits, invalidation, partial graphs, source supersession and watcher closure.
- `cargo check --offline --locked -p chimera --tests -p chimera-core -p chimera-config -p chimera-contracts -p chimera-profile-transform -p chimera-rpc-protocol` passed with warnings. Scoped formatting and diff whitespace checks passed. No WebDriver, host network, real desktop, binding regeneration, Linux or Windows runs.

### Candidate checks, publication and inspection on codex/ref-script-storage-reconcile

L2. Baseline ref beddab47874580f81b70664d37dd92d0a626d428, clean. Keep diagnostics attached to the attempted build without resubmitting Core, persisting uncommitted changes, or exposing private snapshots outside desktop reads. No UI redesign, migration, network changes, signing, branch updates or release. A remote exposure or change of ownership would need separate review. Roll back this batch together with the two generated permission rows and IPC bindings, retaining the prior anonymous store and build-failure work.

Production mapping, counting a method separately per implementing type. This is a conservative inventory of 54 changed implementations, including adaptations. It excludes fixtures, declaration-only traits, generated code and incidental constructor changes. Paths start at backend. Map nyanpasu to chimera for product crates and client names.

- 6. nyanpasu-runtime-values/src/runtime_error.rs → chimera-contracts/src/runtime_error.rs. RuntimeError::{candidate_slot, candidate_snapshot_id, with_candidate_snapshot_id, carries_candidate_snapshot_id, new, core_failure}. Wire shapes also reflected in chimera-rpc-protocol. Public error projection excludes private candidate details.
- 8. nyanpasu-core/src/client/reconciler/check.rs → chimera-core equivalent. Prechecked::keep, CandidateCheck::{prechecked, validate, check_with_receipt_effect, checked_receipt, check, check_pass_with_receipt, check_pass}. Check success defers archival until source failure.
- 10. Ref source mutation ports → chimera-core/src/state/mutation/ports.rs and state/{application,clash_config}.rs. CheckPass::{new, keep, keep_for}, RuntimeGate::{check_pass, check_pass_with_receipt}, CheckedReceipt::{check, failed}, both commit_native methods and ProfilesError's CommitFailure::with_candidate_snapshot_id. Preserve request-specific abort before awaiting archive writes so a failed write cannot leave its proposal eligible.
- 6. Ref profiles error and source actor → state/profiles/actor.rs. ProfilesError::{candidate_slot, candidate_snapshot_id, with_candidate_snapshot_id, carries_candidate_snapshot_id}, ProfilesActor::{persist_candidate, commit_with_resources}. Existing file-first recovery, CAS and cleanup diagnostics remain authoritative.
- 12. Ref reconciler/{apply,workflow}.rs → client/reconciler/apply.rs. naming, prepare_candidate, submit_prepared, CandidateContext::maintenance_candidate, CandidateAttempts::{matches_pending, observe_pending, maintenance_candidate, reportable_candidates, hold_reportable, name_attempt, name_wait, keep_attempt}. The store belongs to the injected runtime builder. Chimera's LocalRuntimeHost owns accepted receipts and repair. At round completion check the pending receipt identity around archival, reuse waits by target and demote released pins. This preserves the current desktop repair path without inventing a second Core owner. Revisit when the workflow owns the same attempts and pending product as ref. Paths bypassing prepared submission, including separate Profile TCC validation, do not have full parity.
- 8. Ref client/configuration_status.rs → client/{configuration_status,mod}.rs. runtime_convergence, held, filter_candidates, configuration_status, observe_configuration_status, configuration_status_snapshot, subscribe_candidate_evictions, filter_configuration_candidates. Desktop also uses these filters. Hide prior runtime diagnostics during active rounds, keep messages when an ID expires, refresh on eviction. Current source/refused-change history differs from ref and is not fully ported.
- 4. Ref nyanpasu-rpc/src/commands/profile/runtime.rs → chimera-rpc counterpart and tauri/src/ipc.rs, inspect_candidate_runtime and inspect_candidate_node in each. Desktop wrappers call shared RPC under the calling window. Remove wrappers when the desktop transport has completed migration. Both are sensitive Desktop Profile Read only. No new HTTP, agent or legacy business path. Existing desktop status fixture updated. No new user-facing inspection UI.

Verification on macOS from backend with CARGO_PROFILE_DEV_DEBUG=0, warnings remain.

- cargo check --offline --locked --tests -p chimera -p chimera-core -p chimera-contracts -p chimera-rpc -p chimera-rpc-protocol
- cargo test --offline --locked -p chimera-core -p chimera-contracts -p chimera-rpc -p chimera-rpc-protocol --lib -- candidate_inspection reconciler::check:: reconciler::status:: runtime_error:: configuration_observation:: sensitive_commands_are_pinned linked_declarations_match rejected_build_names configuration_status:: state::mutation::ports:: (62 passed).
- cargo test --offline --locked -p chimera --lib typescript_bindings_are_fresh (1 passed). Regenerated via update_typescript_bindings -- --ignored. Full export_rpc_resource_table refused existing unmigrated native commands. Used CHIMERA_RPC_COMMAND for each new name with cargo test --offline --locked -p chimera-rpc-macro --lib export_new_shared_rpc_command -- --ignored. Registry and permissions verified separately.
- From root pnpm exec vitest run frontend/interface/tests/configuration-status.test.ts (2 passed). Independent review identified missing status projection, corrected and re-reviewed. No live Core rejection, desktop E2E, actual publication I/O failure, Windows/Linux or remote CI verification.

### Profile checks, background receipts and recovery on codex/ref-script-storage-reconcile

L2. Read-only ref beddab47874580f81b70664d37dd92d0a626d428, runtime 9267c866d3a02ea9e5942941a866b861b55db5ac. Continue the preceding candidate batch. A refused write should identify its retained build, a deferred materialization should remain visible until clean reconciliation, and a retry must not submit another Core product. No new sync engine, storage format, UI routes, access grants or host changes. Roll back this batch's Rust and generated interface changes together while preserving the earlier candidate implementation. New sync ownership, permissions or persisted migration require separate review.

Inventory of 58 changed production implementations including local adaptations. Excludes tests, generated files, trait declarations, initialization-only changes and fixtures. Paths in both trees start at backend. Map nyanpasu crates to chimera, NyanpasuAppConfig to ChimeraAppConfig and NyanpasuClient to ChimeraClient.

- 6. core/src/client/refused_changes.rs copied from ref. RefusedChangesSnapshot::entries, RefusedChanges::{new, snapshot, subscribe, committed, refused}. Keep the latest refusal per origin in memory, ordered by source version and refusal sequence.
- 5. state/mutation/ports.rs, TraySetting::{of, changed_application, changed_clash} and OwnerOutcomes::{committed, failed}.
- 6. client/hotkey/mod.rs, action_origin, dispatch_hotkey_action, set_clash_mode, set_system_proxy, set_transparent_proxy, set_tun_mode. Preserve the additional Script mode. Scope attribution to the awaited mutation through existing desktop ports, then pass explicitly to the source mailbox. A spawned task cannot inherit that scope. Replace this bridge when all host mutation signatures accept attribution. Only settings actually changed clear a tray refusal.
- 6. client/{application,clash_config}.rs and state/{application,clash_config}.rs commit_native (four implementations), state/mutation/mod.rs MutationCoordinator::{committed, refused}. Shared coordinator owns the record and serializes numbering. Unlike ref, admission runs before the mailbox. Failures report at the attempted version when returned to the native client, so equal-version concurrency follows completion order. A caller cancelled before that return may miss a row. Move reporting fully inside owners when admission moves.
- 7. state/profiles/actor.rs committed_receipt, settle, sync_mirror, conclude_refresh, commit_with_resources, commit_file_first and handle. Keep prechecked evidence on deferred materialization and distinguish durable source success from file completion.
- 6. state/profiles/sources.rs complete_deferred, client/configuration_status.rs filter_candidates and observe_configuration_status, client/mod.rs subscribe_refused_changes and filter_configuration_candidates, tauri/src/client/configuration_status.rs start_configuration_status_observer. ConfigurationStatus adds refused_changes, source failures may name a candidate, committed rows may carry DeferredCompletion. Anonymous files can expire independently of rows. Regenerate frontend/interface/src/ipc/bindings.ts through Specta.
- 9. client/reconciler/check.rs prechecked, validate, prepare_profile_tcc_candidate, validate_stopped_profile_tcc, keep_profile_failure, validate_prepared_profile, prepare_deferred_committed_candidate, checked_receipt and check_pass. Preserve Chimera's running Try/Confirm/Cancel and stopped read-only check boundaries.
- 4. core_lifecycle/state.rs prepare_profile_runtime, reconciler/check_record.rs from_preparation, legacy_check.rs runtime_error and plan.rs runtime_apply_error preserve IDs without dropping existing typed retry evidence.
- 4. reconciler/preparation.rs keep, keep_from, prepare_source_candidate and prepare_inputs_with_policy apply ref's per-profile evidence identity at the shared build boundary.
- 5. reconciler/apply.rs pending_publication, observe_pending and retry_pending_product, actor.rs handle and status.rs observe_publication_candidate. Sample the pending target and candidate from the same receipt, check whether the retained ID still exists, and recheck the target and uncertainty after asynchronous input reads. The local runtime remains the owner of confirmed product repair.

Remaining differences. The shared core has no equivalent of ref/client/sync.rs applying library sync documents. Sync origins exist on the wire only. No new configuration inspection UI or agent tool. Detailed status also travels on sensitive RPC events, so the new background and deferred messages use fixed descriptions instead of copying nested errors that may include private paths or subscription data. Original transaction diagnostics stay on their own error paths. Public summaries ignore these new details. Independent review identified the sync and UI gaps and the error-chain concern. This is partial alignment.

Executed from backend on macOS with CARGO_PROFILE_DEV_DEBUG=0. Warnings remain.

- cargo check --offline --locked --tests -p chimera -p chimera-core -p chimera-contracts -p chimera-rpc -p chimera-rpc-protocol
- cargo test --offline --locked -p chimera-core --lib -- refused_changes:: state::profiles::sources:: configuration_status:: configuration_observation:: reconciler::check:: runtime_recovery:: candidate_inspection:: hotkey_dispatch (45 passed)
- cargo test --offline --locked -p chimera-core --lib -- shared_facade_owns_real_handles pending_product_status_is_one_projection (2 passed, includes composed hotkey fixture)
- cargo test --offline --locked -p chimera --lib update_typescript_bindings -- --ignored (1 passed)
- Root pnpm --filter @chimera/interface exec tsc --noEmit and pnpm exec vitest run frontend/interface/tests/configuration-status.test.ts (2 passed). Scoped rustfmt and git diff --check. No desktop WebDriver, actual host proxy/TUN, live Core interruption, Windows/Linux or remote CI.

### Shared synchronization and configuration reporting

Baseline `beddab47874580f81b70664d37dd92d0a626d428` (clean local ref), runtime `9267c866d3a02ea9e5942941a866b861b55db5ac`. L3 for the approved local credential adapter and narrowly approved incident notes. Scope is backend parity, checked owner writes and desktop bindings. No remote provisioning, enabling sync, reading personal credentials, UI redesign or changes to host networking. Roll back this batch together including the lockfile, command table and generated bindings. Preserve user data, credentials and vaults.

Map backend nyanpasu-* to chimera-* and Nyanpasu to Chimera. In new sync files, 185 function definitions matched the branded baseline by a textual scan from signature through same-indent closing brace before the test module, excluding declarations, test files, test support and existing runtime-values. This measures copied definitions only.

- core/src/client/sync.rs, core/src/sync, contracts/src/sync, sync-opendal/src and tauri/src/setup.rs connect SyncSetup, OwnerStatePort, scheduling, plan, commit, local state, snapshots and provider adapters. The shared client initializes once after typed owners exist. FileSecretStore uses the local data directory sync/credentials.json, plain JSON with owner restrictions on Unix. The branded vault directory is separate. No cross-product vault migration was attempted.
- core/src/state/mutation and state/profiles plus client/{application,clash_config,profiles}.rs route source attribution, version checks and profile outcomes through existing owners. Retain the current Version, serde_yaml_ng and Redb versions until the corresponding workspace migrations. No on-disk compatibility claim across Redb versions.
- client/reconciler/{workflow,apply,actor}.rs retain distinct reported, pending, attempted and waiting candidates after settlement. CandidateAttempts still holds IDs because the existing actor owns application progress. Move this into RuntimeReconciler when its workflow owns the whole attempt.
- client/configuration_status.rs provides subscribe_configuration_changes to the Tauri observer. Optional handles cover platforms without effects and partial client setups. Shared status remains the source for existing consumers. The RPC settings/sync module and Tauri ipc/sync expose 13 desktop commands plus status events via generated bindings. No new legacy or agent business path.
- Recheck against a future ref before dropping the last-handle shutdown, scheduler notification, scan-version and file guards, configured snapshot paths and live owner recovery. A missing state store must fail writes. Publish actual initial status and restore the previous credential record on settings failure. If rollback also fails, suspend the current session and report it. Separate settings and credential files are not crash-atomic. File restoration precedes owner commits, so a later refusal can leave partial changes. No global rollback guarantee.

Acceptance checks run from backend with CARGO_PROFILE_DEV_DEBUG=0:

- cargo check --offline --locked --tests -p chimera -p chimera-core -p chimera-rpc -p chimera-sync-opendal -p chimera-contracts
- cargo test --offline --locked -p chimera-core --lib -- sync_boundary unavailable_storage replacing_a_schedule_handle sync::tests::a_second_device sync::tests::a_profile_file sync::tests::a_batch sync::tests::the_baseline sync::settings:: sync::state:: sync::plan:: sync::tests::a_stale_version sync::tests::a_refused_apply candidate_inspection:: pending_product_status configuration_status:: (42 passed)
- cargo test --offline --locked -p chimera-rpc -p chimera-rpc-protocol -p chimera-sync-opendal --lib -- linked_declarations_match sensitive_commands_are_pinned secrets::tests:: (5 passed)
- cargo test --offline --locked -p chimera --lib update_typescript_bindings -- --ignored and cargo test --offline --locked -p chimera --lib typescript_bindings_are_fresh (one each)
- Root pnpm --filter @chimera/interface exec tsc --noEmit and pnpm exec vitest run frontend/interface/tests/configuration-status.test.ts (2 passed). No real endpoint, desktop main or legacy WebDriver, live agent, host network, Windows/Linux or CI run.

### Reconciler workflow, publication and source outcomes

L2. Pinned local ref `beddab47874580f81b70664d37dd92d0a626d428`, runtime `9267c866d3a02ea9e5942941a866b861b55db5ac`. Keep reportable evidence attached to its session, retain typed failures through persistence and RPC, and align profile storage and effect ordering. Preserve both UI entry points, the agent and E2E. No activation of a real proxy, migration of user data, engine replacement, CI changes or release. Roll back the batch together with Cargo.lock, preserving pre-existing branch work. Local pre-batch tree `90b764a0ebbc5143d3346880a693996377589ae7` is a working-tree comparison aid only.

The comparison mapped backend nyanpasu-* to chimera-* and Nyanpasu to Chimera. The implementation of runtime-values/src/mutation.rs maps to contracts/src/mutation.rs, re-exported by runtime-values. A text scan compared signatures through matching-indent closing braces in corresponding files after brand substitution, excluding definitions already present in the prior file. It found 116 matching definitions including 52 production and 64 test or test-support functions. This includes visibility and naming changes. It does not measure complete module parity.

- core/src/client/reconciler/workflow.rs and apply.rs now keep RuntimeReconciler candidate state per RuntimeSnapshotStore session. name_attempt, maintenance_candidate and reportable_candidates follow ref. The projection takes the actual settled attempt from RuntimeProgress, allowing a replayable refusal to outlive a wait. The lifecycle still owns the real Core and its accepted product. During evidence capture a receipt can be superseded. Recheck the live receipt and product and retain the live target even when the old evidence must be discarded. Independent review identified that race. No second execution loop was installed. The remaining execute, notification and release paths stay in the existing mailbox, application workflow and lifecycle executor until their command and host transitions can move together.
- state/config_error.rs, state/mutation, state/application.rs and state/clash_config.rs use the shared state-engine Version and typed write, recovery and version-conflict results. Source owners record outcomes through the connected port. Existing desktop callers still need a fallible readiness boundary. Preserve transport failures outside the explicit rejection/unavailable check pair. The sync adapter can distinguish conflicts from storage failures. Review also identified missing RPC context. rpc/src/error.rs projects configuration and effects errors at the existing response boundary, using ref rpc/src/privacy.rs for nested aborts and effects. The full response carries candidate evidence. The public projection omits the ID and versions.
- state/profiles/actor.rs routes document and file commit failures through shared conflict handling. Preserve separate ConflictCleanup and SourceTransaction causes for the legacy UI and file compensation until the actor can use the same resource-aware state engine as ref. profile-io/src/fs_service.rs and tauri/src/{setup,service/profile_file,client/mod}.rs pass the shared resolver without converting through the legacy root. Journal enumeration follows VariantArray. The existing serde_yaml 0.9 implementation is imported under the ref name yaml_serde to preserve journal compatibility. Keep the local regular-file guard for startup scans, which must avoid opening special files.
- client/effects/plan.rs and actor.rs use ref desired state, ordering, routing and typed icon errors. Existing explicit shutdown, hotkey waiters and tracked lifecycle remain. A ref shutdown test expected retry admission after cancellation, whereas an existing Chimera test explicitly requires immediate failure. Assert both that refusal and queued-message suppression independently. The field coverage test includes window_type and tray_menu_close_behavior for the supported legacy UI. Upstream-only first-run, theme variants, latency timeout and colored-icon fields are absent from the local schema. Revisit with their feature ports.

Checks used CARGO_PROFILE_DEV_DEBUG=0 from backend, locked and offline. The focused runs overlap and are not cumulative.

- cargo check --locked --offline --tests -p chimera-profile-io -p chimera-core -p chimera
- cargo test --locked --offline -p chimera-core --lib -- state::mutation::tests state::mutation::impact::tests client::effects::tests client::effects::plan::tests::full_plan client::reconciler::apply::submission_tests candidate_inspection::tests::a_wait client::reconciler::apply::tests::prepared state::profiles::actor::tests::source_write state::profiles::actor::tests::profile_validation sync_boundary (49 passed during integration)
- cargo test --locked --offline -p chimera-rpc -p chimera-profile-io -p chimera-contracts --lib -- configuration_conflict_keeps journal_schema_contains_only_fence_fields private_root_symlink_is_preserved write_atomic_rejects_parent_symlink_escape mutation::tests (6 passed)
- cargo test --locked --offline -p chimera-core --lib -- state::mutation::tests state::mutation::ports::tests client::effects::tests::the_shutdown client::reconciler::apply::submission_tests candidate_inspection::tests::waiting_candidate candidate_inspection::tests::the_reconciler_holds state::profiles::actor::tests::failed_materialization state::profiles::actor::tests::refused_precommit sync_boundary (16 passed)
- cargo test --locked --offline -p chimera-core -p chimera-rpc --lib -- configuration_conflict_keeps client::effects::plan::tests client::reconciler::workflow::tests client::reconciler::apply::submission_tests state::mutation::tests candidate_inspection::tests::waiting_candidate state::profiles::actor::tests::source_write (48 core and one RPC passed)
- No desktop E2E, live host handoff, agent session, Windows/Linux run or remote CI. No claim of a dedicated concurrent receipt-replacement test.

## Desktop composition from run through the shared client

L2, partial. Read-only baseline `ref` at `beddab47874580f81b70664d37dd92d0a626d428`.
The goal was a single async client construction boundary with the same production owners
used by both UIs and the agent. Acceptance required ordered setup, installation of the
candidate gate before mutation admission, scoped cancellation and at least 100 newly
matching production functions. No UI redesign, new remote command, host network change,
release or persisted format change. Changing authorization or replacing the remaining
shared ownership boundaries requires separate review.

- Traced `tauri/src/lib.rs::run` through builder setup. Kept Chimera startup failure reports,
  abort on failed config initialization, legacy routes and the E2E plugin. Continuing with
  failed configuration or dropping those entry points would change established behavior.
- `tauri/src/setup.rs` injects the direct route, node resolver, geography source and sync
  adapters. One block_on constructs the desktop client. The shared
  `nyanpasu-core/src/client/mod.rs` maps to `chimera-core/src/client/mod.rs`.
  The constructor cleans candidate files older than 24 hours before loading typed owners,
  loads profiles, starts observers, installs the gate, connects mutations, creates updater,
  proxies, geography and node probe, prepares traffic and initializes sync. Geography now
  honors geodata_dir independently of recording and uses cache/geodata. Failure to spawn
  the index actor propagates to setup. An absent database can still yield unknown country.
- The desktop wrapper passes a reconciler factory and receives its typed gate back.
  Elevation consent, the legacy Clash mirror and window callbacks still live in Tauri.
  This keeps core free of desktop dependencies. Retire the factory when the shared
  reconciler can consume those ports directly. The host mutation adapter attaches its
  weak reference before the client is published. Traffic recording still starts with
  desktop connection frames. The geo receiver retains the core instance identity for
  lease checks. Node diagnostics read the contained index. Missing test owners report
  unavailable. Existing public RPC maps unknown nodes to proxies unavailable until the
  node contract is exposed. No new public node RPC or UI was added.
- Shared paths retain the ref names under chimera-net, chimera-contracts and chimera-core.
  Node YAML parsing uses the existing serde_yaml_ng dependency. The provider enumeration
  test uses the existing ALL list. The local direct-egress result and consent/version
  checks stay in place to preserve wire shape and reject stale results.
- Roll back this batch together, including the RPC icon caller and new modules, preserving
  the earlier worktree. A code rollback cannot restore expired temporary candidates.
  Independent static review found no blocking issue, including the final lifecycle changes.

### Production function comparison

The starting worktree tree was `3a06c159183b349b0170b37b7c5e050d8bc00327`.
Counted exact signature and body matches absent from the corresponding starting file,
after Nyanpasu to Chimera branding. Excluded tests, test helpers and adapted constructors.
The following 100 matches include the owners reached from setup and their operations.

- `chimera-contracts/src/node_probe.rs` (2) — `of`, `classify`
- `chimera-core/src/clash/node_inspect.rs` (30) — `inspect_node`, `extract_server_endpoint`, `is_group_proxy_type`, `is_builtin_proxy`, `resolve_node_config`, `lookup_in_provider`, `resolve_confined_provider_path`, `normalize_lexical_path`, `find_named_proxy`, `extract_protocol_spec`, `extract_transport_spec`, `extract_security_spec`, `extract_smux_spec`, `extract_extra_fields`, `get_str`, `get_scalar_string`, `value_to_scalar_string`, `get_bool`, `get_u16`, `get_u32`, `get_i64`, `get_string_list`, `get_joined_strings`, `get_header_host`, `render_redacted_yaml`, `redact_yaml_value`, `normalize_key`, `is_sensitive_key`, `strip_url_credentials`, `has_valid_scheme_prefix`
- `chimera-core/src/client/clash_api.rs` (3) — `read_proxies`, `proxy_group_icons`, `proxy_providers`
- `chimera-core/src/client/mod.rs` (1) — `test_stun_server`
- `chimera-core/src/client/node_probe/actor.rs` (10) — `pre_start`, `handle`, `post_stop`, `resolve_via_core_dns`, `collect_dns_response_ips`, `is_fake_ip`, `is_usable_entry_ip`, `filter_usable_ips`, `probe_sort_key`, `now_unix_ms`
- `chimera-core/src/client/node_probe/mod.rs` (4) — `drop`, `snapshot`, `run_probe`, `inspect_proxy_node`
- `chimera-core/src/client/session_state.rs` (3) — `window_geometry`, `main_window_geometry`, `main_window_geometry`
- `chimera-core/src/client/traffic.rs` (1) — `captures_local_traffic`
- `chimera-net/src/direct_egress/doh.rs` (6) — `build_direct_http_client`, `resolve_doh_ips`, `query_doh_endpoint`, `parse_doh_ips`, `read_capped_body`, `fetch`
- `chimera-net/src/direct_egress/mod.rs` (27) — `dns_record_type`, `dns_type_code`, `supports_transport`, `is_fake_ip`, `is_public`, `entry`, `at_port`, `allows_stun`, `allows_lookup`, `with_target_cache`, `default`, `classify_dns_addresses`, `resolve_host`, `resolve_hostname_ips`, `resolve_doh_ips`, `resolve_fallback_doh`, `ask_stun`, `ask_stun_resolved`, `exchange_any`, `probe_stun_phase`, `spawn_next_permitted`, `spawn_stun_target`, `test_family`, `echo`, `unwrap_probe_join`, `probe`, `test_stun_server`
- `chimera-net/src/direct_egress/stun.rs` (2) — `mapped_address`, `decode_address`
- `chimera-net/src/direct_egress/transport.rs` (8) — `is_unroutable_error`, `is_family_routable`, `is_udp_msgsize`, `is_transient_udp_recv_error`, `accept_mapped_address`, `exchange_udp`, `exchange_tcp`, `exchange_tcp_once`
- `chimera-net/src/node_probe.rs` (3) — `is_usable_entry_ip`, `default`, `resolve_doh`

### Focused checks from backend

With CARGO_PROFILE_DEV_DEBUG=0 and CARGO_PROFILE_TEST_DEBUG=0 as applicable.

- `cargo check --locked --offline --tests -p chimera-net -p chimera-contracts -p chimera-core -p chimera` passed with warnings.
- `cargo test --locked --offline -p chimera-core --lib -- client::composition:: client::direct_egress:: clash::node_inspect:: client::node_probe:: stale_cleanup_removes_only_old_candidate_files candidate_directory_preserves_symlink_and_its_target one_stale_candidate_removal_failure_is_skipped` passed 22 on macOS. The held-file test is Windows only and did not run.
- `cargo test --locked --offline -p chimera-net --lib -- a_server_the_permission_no_longer_allows_is_not_asked mid_probe_permission_revocation_stops_fallback_doh_and_retry` passed 2.
- `cargo test --locked --offline -p chimera --lib -- composed_client_shutdown_cancels_setup_owned_siblings actor_owners_follow_ref_spawn_order_and_drain_on_failed_setup` passed 2.
- Changed Rust file formatting and diff whitespace checks passed. These are isolated checks.
  No full desktop launch, UI or agent flow, external probe, Windows/Linux run or remote CI.

## Shared startup owners after 9c815a3f

The maintainer explicitly requested a fast-forward of master from `dde7e23d` to the signed
`9c815a3f` before the next round. No commit replay was needed. The pre-commit checks
passed after updating the observation fixture. This was a manual integration exception
with [CI](https://github.com/MFSGA/Chimera/actions/runs/52944486976) and
[Tauri E2E](https://github.com/MFSGA/Chimera/actions/runs/52944486965) pending.
Those workflows cover only the preceding batch.

This L2 working-tree batch uses the same read-only `beddab47874580f81b70664d37dd92d0a626d428`
reference. Its goal is to construct the startup owners before publishing the shared client.
Acceptance covers separate source admission, shared failure reporting, initial profile recovery,
geography rebinding, optional recording, sync ownership and API cancellation. No changes to
branding, persisted formats, user permissions or UI routes. Roll back this batch together to
the preceding commit, including the removed desktop traffic adapter. No data rollback required.

- Application, Clash and Profiles each receive a pending coordinator. The candidate gate,
  notifications and refused-change history are shared. The existing legacy mirrors and
  conditional writes remain necessary for both UIs and concurrent agent edits.
- The profile content lock now spans initial materialization before spawning the actor.
  The desktop permits external profiles as in ref. Restricted hosts can reject new bindings
  and active external dependencies without discarding existing inactive entries.
- The reconciler holds the Core and Service handles. The desktop still provides lifecycle
  commands and consent. Move that factory only when shared ports replace those desktop
  dependencies. Public RPC names remain unchanged. Core DNS calls and API deadlines use
  the upstream method split. Retain the Chimera socket fallback and instance checks.
- Geo mode observation resumes after revocation. The index still carries the issuing instance
  because the existing traffic normalizer verifies it against each connection feed. The first
  report publishes its index directly. Subsequent instance changes invalidate the old index.
- Traffic and sync now start inside async construction, before the desktop publishes the
  client. Failure to open traffic storage remains nonfatal. Sync owner lifetime is shared
  across clones. Synchronous fixtures without a jobs runtime can omit the owner. No real
  sync provider was configured or contacted.

### Function inventory

Compared changed production signatures and bodies to the corresponding branded reference
files and the starting commit. 57 match ref text and 54 are adaptations or supporting
changes, including call-site changes. The second column excludes already matching functions.
Test-only helpers and removed methods are excluded. This is partial alignment.

| Backend path                                    | New exact matches                                                                                                                                                                                                                                                                                                                                                                                                                            | Adaptations and related changes                                                                                                                                   |
| ----------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `chimera-core/src/actor_v2/api.rs`              | `delay_deadline`, `execute`, `execute_within`, `configs`, `version`, `dns_query`, `flush_dns_cache`, `flush_fake_ip_cache`, `rules`, `rule_providers`, `update_rule_provider`, `update_proxy_provider`, `healthcheck_proxy_provider`, `proxy_snapshot`, `group_list`, `connections`, `close_connection`, `close_all_connections`, `select_proxy`, `clear_proxy_selection`, `proxy_delay`, `group_delay`, `connections_ws`, `logs_ws`, `next` | `check`, `get_configs`, `proxy_providers`, `delete_connections`, `patch_configs`, `metric_stream`, `connect_ws`, `forward_api_stream`, `new`                      |
| `chimera-core/src/client/clash_api.rs`          | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `query_core_dns`, `flush_core_fake_ip_cache`, `flush_core_dns_cache`                                                                                              |
| `chimera-core/src/client/composition.rs`        | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `new_typed_config_clients`                                                                                                                                        |
| `chimera-core/src/client/geo_mode.rs`           | `new`, `start`                                                                                                                                                                                                                                                                                                                                                                                                                               | `follow_core`, `mode`, `current_binding`                                                                                                                          |
| `chimera-core/src/client/mod.rs`                | `pending`                                                                                                                                                                                                                                                                                                                                                                                                                                    | `try_new`, `with_owners`, `core_api`, `ref_facade`, `routed_core_status`, `subscribe_core_events`, `get_transparent_proxy_status`, `refreshed_routed_core_status` |
| `chimera-core/src/client/profiles.rs`           | `version`                                                                                                                                                                                                                                                                                                                                                                                                                                    | `new_with_jobs`, `new_with_jobs_and_policy`                                                                                                                       |
| `chimera-core/src/client/reconciler/mod.rs`     | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `new`, `core_api`, `ref_facade`, `core_status`, `core_events`                                                                                                     |
| `chimera-core/src/client/sync.rs`               | `sync`, `sync_status`, `sync_settings`, `list_sync_conflicts`, `list_sync_devices`, `test_sync_connection`, `configure_sync`, `enable_sync`, `disable_sync`, `sync_now`, `resolve_sync_conflicts`, `restore_sync_snapshot`                                                                                                                                                                                                                   | —                                                                                                                                                                 |
| `chimera-core/src/client/traffic.rs`            | `traffic_summary`, `query_traffic_report`, `query_traffic_usage`, `query_traffic_usage_by_keys`, `query_traffic_closed_connections`, `query_traffic_active_connection_ids`                                                                                                                                                                                                                                                                   | `traffic`                                                                                                                                                         |
| `chimera-core/src/client/traffic_frames.rs`     | `dimensions`                                                                                                                                                                                                                                                                                                                                                                                                                                 | —                                                                                                                                                                 |
| `chimera-core/src/client/traffic_frames/geo.rs` | `is_tcp`, `locate_source`, `destination_ip_basis`, `destination`, `locate_destination`                                                                                                                                                                                                                                                                                                                                                       | —                                                                                                                                                                 |
| `chimera-core/src/proxies/delay.rs`             | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `test_group_delay`, `test_group_node_delay`                                                                                                                       |
| `chimera-core/src/state/mutation/mod.rs`        | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `connect`, `connect_with_outcomes`                                                                                                                                |
| `chimera-core/src/state/profiles/actor.rs`      | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `prepare_candidate`, `reconcile_committed`, `start_producers`, `run_state_write`, `resource_for_definition`, `commit_with_resources`, `pre_start`, `handle`       |
| `chimera-core/src/sync/client.rs`               | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `spawn`, `status`, `settings`, `conflicts`, `call`                                                                                                                |
| `chimera-observers/src/geo/actor.rs`            | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `pre_start`, `handle`, `set_instance_mode`                                                                                                                        |
| `chimera-observers/src/geo/ports.rs`            | `new`                                                                                                                                                                                                                                                                                                                                                                                                                                        | `report`                                                                                                                                                          |
| `chimera-rpc/src/commands/proxy/dns.rs`         | `clash_api_query_dns`, `clash_api_flush_fake_ip_cache`, `clash_api_flush_dns_cache`                                                                                                                                                                                                                                                                                                                                                          | —                                                                                                                                                                 |
| `tauri/src/setup.rs`                            | —                                                                                                                                                                                                                                                                                                                                                                                                                                            | `setup`                                                                                                                                                           |

### Local evidence

From backend with CARGO_PROFILE_DEV_DEBUG=0 and CARGO_PROFILE_TEST_DEBUG=0.

- `cargo check --locked --offline --tests -p chimera-observers -p chimera-contracts -p chimera-core -p chimera` passed with warnings.
- The first combined run passed 23 core tests and failed three of 35 observer tests on first publication. After correction, `cargo test --locked --offline -p chimera-observers --lib -- geo::tests::` passed all seven.
- `cargo test --locked --offline -p chimera-core --lib -- client::geo_mode:: client::traffic_frames::geo:: traffic::tests:: external_profile_policy_preserves client::composition:: client::refused_changes:: shared_facade_owns_real_handles replacing_a_schedule_handle sync_boundary_schedule_observes_disable retired_instance_is_stale authority_failure_is_unavailable a_delay_deadline_outlasts invalidation_cancels_a_partially_received_response_body` passed 29.
- `cargo test --locked --offline -p chimera --lib -- composed_client_shutdown_cancels_setup_owned_siblings actor_owners_follow_ref_spawn_order_and_drain_on_failed_setup lifecycle_service_probe_and_settlement_use_ref_actor_not_facade external_file_events_wait_for_start mirror_edited_while_closed_is_synced_on_start` passed five.
- After moving recovery before actor creation, `cargo test --locked --offline -p chimera --lib -- materialization_reconciles_before_client_startup_returns external_file_events_wait_for_start mirror_edited_while_closed_is_synced_on_start` passed three, including two repeats.
- Independent static review found no blocking issue. No full desktop launch, live host change, main or legacy UI flow, agent session, Windows/Linux run or remote CI for this batch.

### Desktop storage event forwarding (L2)

At ref `beddab47874580f81b70664d37dd92d0a626d428`, map
`nyanpasu-rpc/src/forward.rs` to `chimera-rpc/src/forward.rs` and use
the same `tauri/src/setup.rs` call site. Subscribe to the managed storage
before polling and forward changes and resync through the shared event bus.
The Rust forwarders constructor gains a storage reference. No database,
permission, command or frontend contract changes. No host operations.

Remove the late listener in `utils/resolve.rs` to prevent duplicate updates.
Keep the two native aliases in `adapters/event_delivery.rs` until
`storage-listeners.ts` and `use-store.ts` migrate to typed events. A second
configuration publisher would duplicate the existing desktop observer,
whose effects subscription is optional. Leave its migration separate until
the shared client owns that full subscription. Keep existing log sanitization,
optional core stream handling and initial service publication.

From backend, `cargo test --locked --offline -p chimera-rpc -p chimera --lib -- storage_subscribes_before_the_first_poll adapters::event_delivery::`
passed one RPC and seven desktop adapter tests. They cover pre-poll writes
and isolation of native aliases. Independent static review found no blocker.
Live windows, HTTP delivery, lag recovery and other platforms remain unverified.
Revert this batch together to restore the old listener without changing data.

### Configuration forwarding after client construction (L2)

Use ref beddab47874580f81b70664d37dd92d0a626d428, mapping
`nyanpasu-rpc/src/forward.rs` to `chimera-rpc/src/forward.rs`.
Subscribe before polling, publish full and summary from one snapshot and
use the setup task lifetime. Initial state comes from the status query.
Remove the duplicate desktop publisher. Keep a round-only observer for
legacy proxy invalidation until the legacy view consumes shared state.
Unavailable optional watches stay pending because mobile lacks desktop
effects and partial clients may lack candidates. A mobile snapshot uses
the same empty effects projection as before. No wire or permission changes.

Independent static review found no blocker. From backend,
`cargo test --offline --locked -p chimera -p chimera-core -p chimera-rpc --lib -- configuration_status shared_facade_owns_real_handles adapters::event_delivery::`
passed seven desktop and three core tests. No RPC test matched and live
delivery was not exercised. Revert this commit as a unit to restore desktop publication.

### Window commands and Specta registration (L2)

Same pinned ref. Follow `tauri/src/window/kinds.rs` and
`ipc/system/window.rs` and collect the real commands in
`specta_export.rs`. Remove seven same-name desktop forwarding wrappers
that would collide with public Tauri and Specta macros. Retain a global
CSS editor only for the no-ID legacy route. Keep per-profile singleton
draft protection, the dedicated legacy window and explicit main selection
during UI switching. The tray still follows the selected UI. Record
mounting in WindowManager after readiness so both primary labels keep their
startup signal. Preserve label checks for geometry and the existing typed
quit result. There is no first-run or candidate viewer route in this desktop
checkout, so registering windows pointing to those missing pages is deferred.

From backend, `cargo test --offline --locked -p chimera --lib -- window::kinds:: window::table:: desktop::first_run:: utils::resolve::tests:: specta_export::tests::typescript_bindings_are_fresh`
passed 30 checks including exact generated binding freshness. No real
webview session. Revert the window commit together with its export changes.

#### Correction to window registration

Independent review identified that the list also builds the compatibility
invoke handler. Do not deploy d89f29a0 alone. Seven schema wrappers were
removed, but live direct invokes must still go through the RPC bridge.
Use renamed runtime wrappers with the original Tauri method names and keep
the actual functions for the schema collector. Independent re-review
confirmed the native permission and audit path. The four focused tests
`window_invocations_use_the_audited_bridge`, `transport_only_registers_call_rpc`,
`migrated_native_commands_are_desktop_only` and `typescript_bindings_are_fresh`
passed with `cargo test --offline --locked -p chimera --lib --` followed by
these filters. These inspect registration, not live webview calls.
Roll back the two window commits together.

### Shared RPC command schemas (L2)

Map ref beddab47874580f81b70664d37dd92d0a626d428
`nyanpasu-rpc/src/commands` to `chimera-rpc/src/commands`. Keep
`meta.rs` for the existing one-command module. Match each production
handler name and attach the corresponding Specta declaration. Use the
existing locked TypeScript library for the upstream runtime JSON wrapper
and enable the traffic crate's Specta feature. No command was added to an
HTTP, local or native allowlist.

Compared to 378239e3, all 141 shared handler declarations gained schemas.
129 now use the shared command Result alias, replacing anyhow at the
handler boundary. The other 12 retain direct or log-specific results.
After brand substitution, 103 signatures with bodies match the reference
text excluding attributes (89 previously); 27 signatures or bodies changed
textually, including seven body edits. The remaining changes are primarily
type resolution and generated schema support. Do not count these as new
business implementations.

The local registry applies visibility after execution. The error wrapper
keeps its original cause until that point and the schema describes the
existing RpcError envelope. Copying the entire upstream domain enum would
require porting client errors and generated consumers together. Preserve
the restricted network automation command, legacy storage migration, local
targets and existing generated UI bindings until those customers migrate.
The schema collection check is separate from desktop TypeScript generation.

From backend, `cargo test --locked --offline -p chimera-rpc --lib -- shared_command_schemas_match_the_registry error::tests:: registry::tests::`
passed eight tests, including both directions of the schema/inventory
comparison and full versus public wrapped error projection. No live requests,
network settings or credentials. Revert this batch including its Cargo changes
to restore the old Rust handler signatures.

### Desktop RPC initialization (L2)

Follow the same pinned ref from `tauri/src/lib.rs` into
`setup::setup_unified_rpc(app, owners)`. Resolve the core client,
storage, paths and event bus from managed state. Start the desktop
registry with the root task tracker and shutdown token. The desktop
adapter no longer stores extra path and storage handles for RPC.
Mobile and isolated clients lack this managed state, so they retain
those handles and call the same dependency constructor.

Preserve CHIMERA_VERSION and the desktop host ports. The pinned ref
also wires accent color, which the local shared port does not yet expose.
Keep native registration and the legacy registry handle before listener
reconciliation. This validates duplicates before a listener could serve
requests and keeps typed IPC on the same audited registry. Revisit that
order when there are no remaining direct callers. No new endpoints or
permission changes. Roll back the composition commit as one unit.

Static review found no blocker and prompted the sixth duplicate case.
From backend, `cargo check --locked --offline -p chimera --lib` passed
with warnings. Ran `cargo test --locked --offline -p chimera --lib --`
with the following filters.

- `idle_routes_share_dependencies_without_retaining_the_owner duplicate_installation_never_starts_a_listener shared_rpc_storage_uses_existing_owner_and_namespace migrated_native_commands_are_desktop_only typescript_bindings_are_fresh` passed five.
- `desktop_local_socket_actor_reconciles_enabled_state_and_drains_on_shutdown duplicate_installation_never_starts_a_listener` passed two after adding the occupied DesktopRpc case. These use isolated data, a mock Tauri runtime and a local socket. No full desktop, HTTP server, agent, mobile, cross-platform or remote CI run.

### Native RPC and shared registry after master 1d83762d (L2)

Use ref 14b32ed567f3f9768c01167e67f9758da279625b. Map tauri unified_rpc/native
and nyanpasu-rpc audit and registry directly to their Chimera counterparts.
Share discovery and transport selection, retain original native plugin ACL,
declared command kind validation, sensitive read checks and the extra logs
permission on traffic operations. The desktop does not provide Ubus. No
new remote surface or permissions. Revert the registry commit as a unit.

Static review found no blocker. From backend use
`cargo test --locked --offline -p chimera-rpc -p chimera --lib -- registry::tests:: migrated_native_commands_are_desktop_only native_icon_commands_require_linkage_presentation_and_write_permission`.
Eight desktop and four RPC tests passed before adding the discovery equivalence assertion.
The desktop discovery assertion passed on the targeted rerun.

### Storage operation errors (L2)

Use the 14b32ed567 nyanpasu-core storage implementation including its
operation-specific Snafu sources. Preserve the existing table name and
hotkey key, snapshot destination check, legacy fallback and atomic
revision preconditions in chimera-core. No database format change.
Independent review confirmed the fallback and retry paths. Keep paths
and keys out of public errors. From backend, cargo check --locked --offline
--tests -p chimera-rpc -p chimera-core -p chimera passed, as did all 23
tests selected by cargo test --locked --offline -p chimera-core --lib --
storage::tests::. Revert with the RPC projection that consumes this enum.

### Usage notice model (L2, approved)

ref 14b32ed5 application/first_run and client/first_run → same Chimera modules. Accept only the current revision through the existing configuration mutation owner until the ref client API lands. Generic patches exclude acceptance. No UI activation or migration on read. Offline config/core first_run, preferences and system_settings filters passed (15). Revert with downstream gate to roll back.

### Desktop entry and candidate windows (L2, approved)

ref 14b32ed5 desktop/first_run, window/kinds, settings/first_run, meta and first-run/inspector routes → matching paths. Preserve explicit UI switch, legacy and queued deep links. Until section windows and selected-core status exist, use current main/legacy window owners and omit the optional core badge. Shared InspectViewer uses the existing step detail component and separate snapshot/node reads. No remote acceptance or remote candidate open. Additive permission export preserves unmigrated native rows. Root gate wraps both UIs before custom CSS. Korean covers notice and candidate strings with base fallback elsewhere. E2E setup clicks visible agreement and accept, checks window handoff, then retains the existing selected-window assertions. Offline entry/schema/permission filters passed (10), regenerated bindings, UI and E2E typechecked. Desktop interaction, other platforms and CI unverified. Revert before model rollback.

### Typed command failures and public projections (L2)

ref 14b32ed5 rpc/error.rs, privacy.rs, commands/logs/core.rs and protocol/types → same Chimera modules. Restore domain-specific conversion and public projection before serialization. Preserve the direct domain_error wire shape, bare runtime/profile payloads, retry metadata and chained anyhow sources until both clients and agent migrate together. Use ProfileFailure for the existing profile owner. Revision conflicts and occupied backup destinations expose only their discriminants to public readers. Only discovery and the boolean gate query require no business permission. No policy expansion to remote acceptance. Offline error/privacy/permission filters passed (9), two new native entries checked by migrated_native_commands_are_desktop_only, Specta regeneration stable, frontend boundaries passed. Static review covered public redaction and wire shape. Revert this commit before rolling back desktop entry.

### feat(window): preload desktop boot state before the first page loads

L2, ref 14b32ed5 window/boot, setup, main and window-boot → corresponding desktop paths. Register RPC before resolve_setup and start listeners afterward. Only preload language, theme inputs and notice with discovery, never the larger local network settings. Keep Material theme generation until the Rust theme package and preferences migrate. Preserve live queries, reload fallback and main/legacy readiness checks. Specta regenerated, 2 boot tests and UI types passed. No live browser/desktop/host change. Roll back together. Maintainer-directed master fast-forward fafc5ab2 to 856ff324 preceded this batch with checks pending, no CI success assumed.

### refactor(rpc): apply host transport policy to discovery and delivery

L2, ref 14b32ed5 permission, registry, HTTP routes and local control → same modules. Carry HostTransportPolicy across reconstruction and event delivery. Desktop defaults to AllowAll within resource targets, capabilities and existing sensitive read gates. No Ubus in this host. No listener or permission changes at startup. Six offline permission tests passed. Revert as one batch.

### feat(window): open navigation sections in independent desktop windows

L2, ref 14b32ed5 section_open, session_state, desktop/section_windows, window/kinds, system/window and section-windows-provider → Chimera equivalents. Preserve legacy and agent, use existing event bus and actor. Restore Last windows on main entry. Confirm moving an active page until the draft registry is shared. Dedicated desktop-only event and commands. Offline config, window, permission table and event tests passed after extending the pinned desktop-only event list from three to four. UI typecheck and binding generation passed. No native multi-window run. Revert this batch to roll back, older config ignores new fields.

### fix(window): restore sections on UI switch and expose page preferences

Independent review of 39a1cfda identified the menu portal outside SectionWindowsProvider and an explicit legacy → main path skipping restore. Restore after confirmed presentation and place the provider around the portal. Copy the tray/section-open settings rows and route from ref 14b32ed5. UI typecheck passed. Revert before the section batch.

### feat(core): check selected core compatibility during desktop handoff

L2, scoped to startup guidance and read-only slot queries. ref 14b32ed567f3f9768c01167e67f9758da279625b core-compat.json, contracts/core_compat, os/core_version, client/core_catalog and desktop/first_run map to the corresponding Chimera modules. The pinned runtime lacks CoreIdentity, so release_identity.rs carries that upstream parser until the runtime exports it. Use bundled paths until ManagedCoreStore lands. Check Mihomo and Clash RS stable/alpha only. Both alpha allowlists are empty, so a running build can fail this policy. Never apply Meow thresholds to Chimera Client. Client and Premium retain the existing version probe. Restrict both slot queries to desktop while probes execute local programs. No Service or actor launch enforcement, installation, or remote access changes. Only Main redirects to core management. Legacy keeps its route. First-run status is opportunistic because acceptance hands off without waiting for all slot probes. Revisit with the managed catalog and launch path.
Acceptance checks passed for compatibility, probes and command schemas (6+3+1), generated bindings, chimera-ui typecheck and frontend boundaries. No native desktop or real Service exercise. Roll back by reverting this batch.

### feat(core): resolve verified managed core records before bundled probes

L2. ref 14b32ed5 contracts and os core_install → core_install/managed, paths and CorePrograms → corresponding modules. Keep the existing sidecar installer separate until update artifacts include verified provenance. Managed reads verify slot, file type and digest before returning a path. Missing records in nonempty slots are errors. Unmanaged builds retain desktop executable lookup for Chimera paths and additional slots. No service changes or real installs. Nine isolated managed store tests passed, including corruption and interrupted companion swaps. Revert the commit to return to sidecar-only lookup. Existing managed files are not removed.

### feat(core): verify managed programs at admission and service handoff

L3, approved independent runtime branch codex/managed-core-admission-20261231. Baselines ref 14b32ed5 and ref/backend/nyanpasu-runtime cd9e68ea. Runtime 9267c86 → dcfbbe2, four independent commits, no release or installation. Map core-metadata/identity, manager/spec, capability, instance, kind, service-runtime/core_store, routing/core/ingest, ipc and windows-security/store by product name. Remove the duplicate release parser. Desktop setup shares CorePrograms between runtime preparation and diagnostics. Use the ref path resolver for managed and bundled shared slots, including overrides. Recheck the hash for each guarded execution. Checks, submission, enrollment, abort and readback share the service binding and policy digest.
The distributed manifest/version.json pins Clash RS 0.14.1 and two alpha builds. Both policies therefore admit stable Clash RS below 0.14.2 and the two exact catalog alpha versions. No exemption by path. Meow is not a substitute for Chimera Client. Client and Premium keep their existing sidecar routes. Existing pre-store daemons omit the capability digest. Keep their optional wire fields and guarded bundled fallback until the new service is distributed. Signed archive ingestion exists on the service. Desktop enrollment uses InstallDirectory only. Its older updater does not supply signed manifest and archive pairs, so it cannot claim signed provenance. Do not automatically publish those downloads as verified records.
Evidence: runtime metadata and denied probe (3+1), store and ingress fixtures (22), application policy and guard plus injected resolver (5+2), Specta regeneration. No installed service, real user data, host networking, Windows ACL runtime or new binary release tested. Revert this integration and its submodule pin together. Preserve installed files.

### Core manager installation diagnostics

L2, ref 14b32ed5 query/use-clash-cores and core-manager/_modules/core-version map to the interface hook and main settings card. Both desktop presentations use the same slot summary. For a shared core, only the resolved install path counts as bundled. Data and override paths are external and carry no managed trust. Keep the original update UI until verified catalog variant selection can replace the unsigned desktop download input. No remote catalog, vendor key or distribution channel change in the desktop updater. A mismatched Service copy is rejected when an install-directory transaction cannot prove the same digest. No signed archive is reconstructed from an installed file.

Production count against c7723c48 and runtime 9267c86, using Rust syn to compare changed bodies to the corresponding pinned reference paths and function names, excluding tests and declarations. Counted 41 application and 90 runtime bodies. Of those, 23 and 78 respectively match reference body tokens after brand substitution. These counts include platform branches, not claims of cross-platform execution. Checked generated Specta bindings, six locale catalogs, chimera-ui typecheck and frontend IPC boundaries. Native Windows and privileged enrollment remain untested. Revert this batch together with its generated types to roll back the display change.

### Signed catalog and managed core replacement

Baseline `14b32ed567f3f9768c01167e67f9758da279625b`, runtime `dcfbbe2b`. L3 review covers the trust anchors and service boundary. The goal is to download, verify, validate and commit the four shared slots through the existing reconciler. No service deployment, release, application update channel change or host network mutation is included.

- `backend/nyanpasu-updater` maps to `backend/chimera-updater`. Preserve manifest URLs, upstream public keys, signed bytes and remote mirror identifiers. The prepare helper is available separately. Build scripts still use the product resource channel.
- The client owns UpdaterClient, activity and CoreInstaller. Catalog refresh and installation resolve the same default platform variant. Existing UI commands retain their result schema. A deferred rolling version is resolved through plan_core because both interfaces need an actual version to offer installation. Product-only slots use the existing release adapter and separate progress IDs. A failed signed update never retries through that adapter.
- The current application updater has no verified target policy and the settings model has no variant overrides. Only the running app policy is enforced. Wire these inputs and the post-install app update recheck when the corresponding ref owners land. Do not infer a future app policy from unsigned metadata.
- The reference replace_checked and commit_binary steps live in CandidateCheck and core_lifecycle/binary.rs with the existing serialized lifecycle owner. A new target intent requires no installed program. Recheck stable versions before stopping. Enroll the original signed archive on the service host and finish the ticket according to the local commit. A lost reply requires matching the current digest. Old services can still run the earlier protocol but cannot enroll a new archive. Revisit the adapter when the shipped service has store support.
- Local acceptance covered catalog fixtures, updater lifecycle, managed filesystem tests, candidate preparation without an installed program, previous restart cases and binding freshness. No real privileged enrollment or Windows desktop run. Revert the wiring commit before the updater import to roll back. Preserve the existing managed store and user data.

### 2026-12-31 · App update admission, core variants and service ownership

- L3. Baseline `14b32ed567f3f9768c01167e67f9758da279625b`. The maintainer approved the Premium migration, authenticated catalog reads, desktop-only mutations, signing workflow changes and Service minor release after review and CI. No desktop release, host installation, key inspection, network changes or automated elevation. Acceptance requires verified policy binding, compatible service admission and preservation of both UI entry points and agent contracts.
- Map `ref/backend/nyanpasu-core/src/client/{app_update,activity/updates,core_catalog}` to the same Chimera modules. The application owner exposes `target_policy()` for the pending update. Core variants are device state, outside generic preference writes. Legacy `clash` and `clash-premium` selections migrate to Mihomo. Retain the existing typed migration sequence and persisted bit positions. Preserve the legacy presentation and Chimera Client slots.
- Map the shared RPC commands under `commands/system/core.rs` and desktop commands under `tauri/src/ipc/system`. The cached catalog summary allows authenticated HTTP queries. Details also require sensitive read access. Refresh and variant writes remain desktop operations. Retain native updater dispatch for product sidecars and the changelog until shared adapters own those interfaces. A reduced command reply prompts the UI to read its authorized snapshot.
- Map `ref/scripts/src/{release/sign-core-compat,updater/core-compat}.ts` and `tauri/src/adapters/app_update`. The installer types are Tauri v2 EXE, AppImage and app.tar.gz. Fixed WebView uses a separate manifest with standard platform keys. Stable manifests carry an additional signed beta entry for the existing beta fallback. Use the actual offered feed and architecture when checking declarations. Reject missing declarations, changed bytes, mismatched targets or channels. Preserve Chimera's policy bytes because the service compares their SHA-256 and the shipped builds differ from the ref package set.
- Map `service/compat.rs`, `actor_v2/{service_actor,endpoint/store}.rs` and `tauri/src/setup.rs`. The daemon owner probes after update and handles startup once. Keep the existing status watch while activity reporting is created after actor startup. Move to ref's observed constructor when that owner moves earlier. The IPC field `nyanpasu_config_dir` is a wire identifier. Keep the product sidecar exception until Chimera Client has catalog identities. Unregistered legacy service callers still have a separate runtime path. The desktop requires the managed protocol for shared cores.
- Local checks included typed migration and configuration, app update policy, signed payload fixture, RPC inventory and permissions, generated bindings, both UI type checks, Node updater and workflow tests, simulated service actors and Rust all-feature test compilation. No proof of live privileged enrollment, real desktop signing, interactive upgrade, agent mutation or multihost E2E. Revert desktop commits newest first with their matching runtime pointer and lockfile. Preserve installed stores and user data. Reverting code cannot reconstruct migrated Premium selections. Restore pre-migration configuration from backup only with permission. Keep published service tags immutable.
- Service [PR 131](https://github.com/MFSGA/Chimera_Service/pull/131) was rebased after review and three-platform checks. [Publish](https://github.com/MFSGA/Chimera_Service/actions/runs/52974717732) produced v1.14.0 at `2845e42759fa374d0177e663f25849051dc8c9cc`. Verified all 11 archives against their SHA-256 files and GitHub digests, inspected member names and compared the two policy files byte-for-byte. The version is sourced from the submodule manifest by the existing preparation code.

## Observed actors, Activity delivery and managed preflight

Baseline `14b32ed567f3f9768c01167e67f9758da279625b`, Service `2845e42759fa374d0177e663f25849051dc8c9cc` (1.14.0). Compare from `bd81f8f4`. L2 runtime changes plus explicit maintainer approval for desktop Activity, authorized HTTP system summaries and device-local notification preferences. No OS permission changes, service installation, host networking, release or history rewrite.

- Map `nyanpasu-*` to `chimera-*`. In `actor_v2/{service_actor,mod}.rs`, register `spawn_observed` before initial probes. In `tauri/src/setup.rs`, create the log before runtime owners and activate delivery after desktop state is managed. In `client/activity`, record sanitized service/core facts before watch coalescing, profile sources, effects and synchronization progress. Preserve the current effect owner's string codes through a conversion at the boundary. There is no separate validating phase in this sync owner. Remove these adaptations when the upstream typed owner and phases land.
- In `actor_v2/endpoint/store.rs`, bind `check_stored` to the active Service, check the binary digest and keep the temporary configuration scoped to the request. Feed the same inputs via the existing reconciler validator until workflow owns them directly. Service 1.14 returns an empty current record for a new slot. Map that specific result to CoreNotIngested so explicit enable can ingest an eligible bundled binary. Other errors cannot authorize enrollment. An existing preference alone cannot enroll a binary. Retain the two product slots.
- In `rpc/src/commands/system/activity.rs` and `events.rs`, expose only the system summary and its delta to authorized HTTP readers. Desktop retains detailed sensitive reads, owner-bound undo and task actions. Keep the dedicated notification preference out of generic patches and device sync. Both UIs invalidate the existing settings query via the same shared RPC. This workspace still exports native command wrappers separately. Export Activity payload types through Specta and use call_rpc to avoid non-existent native handlers and two incompatible Degradation schemas. Revisit with unified frontend RPC generation.
- In `ipc/system/core.rs`, follow the shared update command into `download_core_update` before acquiring the product mirror lock. The old product manifest remains for Chimera Client stable and Alpha until signed catalog support exists for both. The stable product still reads the legacy clash_rs template key only for older product manifests. Shared cores have no product URL fallback.

Acceptance checks cover actor observations, reconciler failures, configuration scope and impact, linked command schemas, sensitive reads, HTTP and desktop event filtering, six localized templates, binding generation and both interface and UI type checks. No real desktop, OS notification, privileged Service, live download or multi-platform E2E validation. Roll back by reverting the signed batches in reverse order. No new on-disk history or migration is required.

### Guard, network policy, Activity views and core recovery

L2, starting at `53eeaa8a`, pinned ref `14b32ed567f3f9768c01167e67f9758da279625b`, runtime `2845e42759fa374d0177e663f25849051dc8c9cc`. The maintainer approved configured network automation and its RPC surface. No new default rule, host network change during verification, Service deployment, release or history rewrite. Accept when these paths share the application state, preserve explicit stop and service refusal across retries, and both desktop shells can consume Activity through the shared interface.

- Map nyanpasu-core to chimera-core and retain Tauri setup injection. SystemProxyArgs routes guard_tick and refresh_guard outcomes to Activity. Preserve existing restore retry and stale-action handling while the local actor owns restoration.
- Client::spawn_network_automation uses the desktop NetdevNetworkEnvironment. Hosts without observation reject enabling rules. Keep ConfigCaptureSwitches on the existing shared capture transaction via a weak client handle until the native capture ports converge. This avoids retaining the client or issuing a second OS write. The new status, apply and Wi-Fi permission commands are desktop only. Authorized settings changes can activate saved rules.
- Map frontend/nyanpasu to frontend/chimera and query to interface. Use the existing call_rpc transport and event stream until bindings converge. Share Activity hydration, history, notifications and task controls with the legacy floating entry. Scope provider actions to the active profile. Use existing logs and updates routes pending filtered log navigation and a sync page. Sync has no navigation action. No mobile shell port.
- Map client/core_lifecycle and client/reconciler in place. Prefer one refreshed status projection for replacement. Keep the older direct port read path until all adapters supply projections. Carry typed failures or a blocked verdict across the current mailbox so subsequent planning cannot silently fall back locally. Independent review prompted separate stopped and pending-start replacement cases and a refusal replan check. The complete upstream workflow and actor ownership migration remains open.

Local evidence (fixtures and unit checks only)

- cargo test --offline --locked -p chimera-core --lib -- system_proxy::tests::guard (6)
- cargo test --locked --offline --no-fail-fast -p chimera-core -p chimera-rpc -p chimera --lib -- network_automation:: enabled_policy_reaches invalid_network_policy shared_rpc_configuration_respects linked_declarations shared_command_schemas (27)
- cargo check --offline --locked -p chimera --all-features --tests
- cargo test --locked --offline --no-fail-fast -p chimera-core -p chimera --lib -- a_missing_service_record startup_service_fallback_requires forced_triggers_preserve triggers_only_force ref_recovery_budget replacement_stops_an_unknown confirmed_apply_names binary_replacement_respects_explicit_stop binary_replacement_retries_pending_start service_policy_failure_survives refused_os_core_copy_keeps service_readiness_does_not_restart stop_core_intent_persists idle_conclusions_settle (14)
- pnpm typecheck:interface, pnpm exec tsc -p frontend/chimera/tsconfig.json --noEmit, pnpm lint:frontend-boundaries. Vitest providers-batch and providers-detail browser fixtures (42), activity-reducer and batch-activity (6).

No live policy, TUN, notifications, real desktop interaction, elevated installation or cross-platform E2E verified. Disable configured rules before downgrade and revert these signed batches in reverse order.

### Lifecycle ownership and Service operations (7929d345)

L2. Map ref 14b32ed567f3f9768c01167e67f9758da279625b nyanpasu-core/client/core_lifecycle to chimera-core/client/core_lifecycle. Replace the desktop alias with the actual shared CoreLifecycleWorkflow. Route daemon operations through ServiceOperation. Require local ownership before update and uninstall. Rearm after update, retain the current recovery policy on refusal and use one effective_host for startup and committed rounds. The mailbox still holds the Service transition lease through ready confirmation and uses the caller's timeout. The direct endpoint lacks a router projection so it checks its own run type only when no projection port exists. Keep the existing synchronized recovery budget until the actor owns all mutable workflow state. No new privilege, RPC, persistence or host change.

Independent review identified the fixture's stale order. After correcting it the command below passed 6 desktop and 3 shared library tests in backend. No real daemon or OS mutation was exercised. Revert the lifecycle commit to roll back.

`cargo test --offline --locked -p chimera -p chimera-core --lib -- service_owner_refuses_update service_control_commands_share desktop_service_commands_share start_and_restart_service_confirm ref_recovery_budget service_readiness_does_not_restart binary_replacement_respects_explicit_stop ref_effective_host service_mode_falls_back_on_settled`

### Session ports and runtime receipts

L2 on the same ref. Restore client/ports.rs, client/runtime.rs and client/mod.rs receipt semantics. Only an available confirmed receipt supplies candidate picks during transition. Only an accepted binding supplies SelfProxyPortSource. Tauri setup passes the Core host's own resolver to update, changelog and profile adapters instead of reading the legacy config port. Keep Arc around the existing watch store because the desktop preparation session owns it. Hosts without a session retain the injected info port until they implement the preparation session. No extra store, user configuration writes or network activation.

Independent review found no blocker. In backend, cargo test --locked --offline -p chimera-core --lib -- client::ports::tests client::clash_info::tests host_transition_hides_binding actual_builder_and_shared_owner_session passed 17 checks. The occupied-listener test also checks transition, acceptance and invalidation. No live proxy request was made. Roll back this batch as one commit.

### Runtime command and read boundary (L2)

Pinned ref 14b32ed567f3f9768c01167e67f9758da279625b, nyanpasu-core → chimera-core,
client/reconciler/mod.rs and client/clash_api.rs. Route shared client operations
through RuntimeReconcilerClient and redact controller read failures. Keep one
mailbox, the direct host adapter and existing synchronous config DTO. Remove the
adapter when all embedded hosts use the same runtime. Reject cached applied kind
on a disconnected endpoint, including when a snapshot survives disconnection.
No UI, agent, RPC schema or host networking changes. Check runtime projections,
read failures and desktop compilation. Revert this batch for rollback.

### Service command dispatch (L2)

Follow ref 14b32ed5 client/reconciler/mod.rs unit dispatch and
core_lifecycle/workflow.rs ServiceOperation across all six commands. The
desktop port still acquires one transition lease before enqueueing. Start and
restart carry the caller's readiness timeout because legacy callers can
override it. This difference can go once all hosts use the same timeout.
Preserve phases, failure retries, ownership checks and public RPC contracts.
Check desktop test compilation and service command fixtures without running a
daemon. Roll back by reverting the dispatch change.

### Runtime application and binary replacement (L2)

Pinned ref 14b32ed5 client/core_lifecycle/{apply,workflow}.rs and
client/reconciler/{apply,workflow}.rs map to Chimera's same modules plus
core_lifecycle/{binary,executor}.rs. Capture the previous controller before
submission. Read current status before consulting the confirmed receipt.
Return RestartIntent to the command executor. Preserve explicit stops and
retry a pending start without claiming a restart. Preserve all five submission
outcomes, including the desktop settlement's product identity check. Keep
direct endpoint handling until it supplies router snapshots. The local-only
ConfigCheckFailed exception for a missing or invalid installation matches
ref workflow.rs lines 573–584. No changes to RPC, bundles or the host.
21 focused fixture and unit tests passed. Revert this batch for rollback.

### Exclude concurrent changes during installer handoff (L2)

Reference 14b32ed5 client/reconciler/{mod,upgrade}.rs, client/mod.rs and
client/core_catalog.rs. Share the actor's handoff lock with CoreUpgradeGate
and RuntimeReconcilerClient. Reserve config edits for core, service mode,
variants and release channel. Route set_core_variant through patch_app_config.
Hold a command lease through publication and release it before the reply.
A rejected binary install must finish its progress with an error. Six service
commands must refuse before contacting the daemon while the write lock is held.

The separate actor and worker keep references to the same guard so dropping a
caller cannot release it during execution. The worker still finishes admitted
binary progress before publication to preserve the existing terminal callback
if the actor disappears. Revisit when the worker and actor share ref's single
request loop. No new RPC, host changes or update policy changes. Roll back by
reverting this batch. Verify with the service ownership and replacement fixtures.

### Submission, publication, host selection and requests (L2)

Base 605a9451, pinned ref 14b32ed567f3f9768c01167e67f9758da279625b.
Follow nyanpasu-core → chimera-core client/core_lifecycle/workflow.rs,
reconciler and runtime into the desktop adapters. Keep a single confirmed
receipt and mailbox, refuse stale bindings, and keep post-apply publication
retryable. No RPC schema, user data migration, real daemon changes or UI
replacement. Check focused fixtures, Rust compilation and signed commits.
Revert batches in reverse order to roll back. Changes to privilege, CI or
shared ownership outside this alignment require separate approval.

The shared submit_runtime classifies lost observations and invalidates the
session even for unchanged port numbers. RuntimeSubmission keeps the lower
registry's typed rollback, unknown operation and optional settlement evidence.
An applied report requires a fresh matching owner and generation. Publication
retains verified file promotion and receipt identity checks because the local
host also restores from this artifact. Keep those checks until all hosts use
the ref preparation port. 17 isolated submission, profile and publication
checks passed and the desktop all-feature test targets compiled.

### Service host handoff (L2)

Pinned 14b32ed5 core_lifecycle/workflow.rs and reconciler/startup.rs.
The startup path dispatches move_execution_host and adopt_ready_service
through the shared CoreFacade from setup rather than starting a daemon.
Use the same pending action as endpoint recovery. Consume a settled action
before retry, and keep an unresolved one blocked. Cancel a refused transition
only when this attempt acquired it. The desktop operation registry still
serializes adoption with the local run-type mirror. The existing Local fallback
after a confirmed Service release retains its explicit release proof. Automatic
startup does not use the converging Service path. No real daemon was contacted.
Check host handoff, startup and pending-action fixtures. Revert this batch
for rollback.

### Request admission and dispatch (L2)

Map 14b32ed5 client/reconciler/mod.rs to the typed client, dispatch.rs
RuntimeReconcilerState::request and the existing worker. All service commands,
start, stop, retry, binary install and connection interruption enter call.
Keep caller-provided readiness timeouts, shutdown, and storage acknowledgement.
The existing queue still handles exact request IDs, checked admissions and
the legacy shutdown waiters. Replacing it with ref's inline await would block
those messages and lose the current recovery evidence. Revisit after the
desktop command ports migrate. Desktop source notifications and retries use
the shared client. No wire changes or live networking. Nine request, Service
and replacement fixtures passed. Revert the dispatch batch for rollback.

### Inspect the accepted product and retained candidates (L2)

Use ref 14b32ed5 client/runtime_inspection.rs InspectionView for the promoted
document, effective configuration and failed candidates. Remove the separate
desktop reader. Keep the live receipt and generation checks for direct ports.
Both sides of the YAML diff are redacted. A replay failure returns the existing
RuntimeSnapshotChanged contract even for an invalid in-memory graph, since
the local invalid-delta test exercises that case. Do not log raw patch errors,
which can carry profile keys. Revisit when the remaining direct ports and
serialization error types converge. No DTO changes. The 25 inspection and
candidate checks passed before moving the reader methods to the shared client.
Revert this batch for rollback.

### Runtime input preparation (L2, ref 14b32ed5)

Port client/reconciler/preparation.rs constructors, capture order and
PrepareFailure to the same paths. Both the normal gate and staged profile
adapter sample script revision before reading content. Keep Core's session
allocator and port resolver mandatory at the public entry point. The local
profile reader is infallible, so there is no ref recovery error to map yet.
Preserve strict transform diagnostics and attach source information when
retaining the failed candidate. No persisted or RPC changes. 20 focused
checks passed for preparation, inputs, capture, build and validation.
Revert this batch together to restore builder-owned retention.

### Observe the reconciler directly (L2, ref 14b32ed5)

Map reconciler/mod.rs client reads and settlement to the shared watch,
snapshot store and reconciler/status.rs. Desktop configuration_status uses
the shared projection when connected. A direct fixture with missing owners
still needs the desktop projection until its composition matches production.
Keep separate source and runtime evidence because a source-only commit can
advance the former without applying a config. Both paths return Closed on
sender loss, even with a cached success. No RPC or storage changes. 17 focused
status tests passed, including disconnection with a cached applied receipt.
Revert this batch to restore reads through the command port.

### Confirmed runtime submission (L2, ref 14b32ed5, base b12ece03)

Map core_lifecycle/workflow.rs submit_runtime and runtime.rs confirmation to
checked, staged profile and restore paths. Record the receipt before optional
effective inspection. Preserve the original immutable product Arc for staged
file promotion and rollback. Associate the bound inspection copy with that
receipt instead of replacing the file identity. Observe the same controller
inside the registry operation, reject lost ownership, and invalidate only the
matching receipt so stale waiters cannot retire a replacement. Keep the
registry until the remaining desktop commands share ref's actor. No changes
to RPC, persisted data, privileges or host settings. The 30 focused runtime
and local host checks include stale receipt isolation. Revert this batch for
rollback. Review any future change to authority boundaries separately.

### One Core API lease (L2, ref 14b32ed5)

Use actor_v2/api.rs ApiClient::new(binding, endpoint) and matches with the
router's EndpointHandle. Remove CoreApiEndpoint, both endpoint adapters,
the desktop client and the second ApiLease wrapper. The existing legacy
readiness probe must construct an unbound client until it has a controller.
It cannot create a lease. Keep the existing Chimera Client socket fallback
and await monitor termination to preserve panic reporting. No new endpoint
access or RPC. Both API suites plus the retired-instance delay fixture passed
(9 desktop and 25 core). Revert the API batch as a unit.

### Observe outside the mutation deadline (L2)

Correction to the preceding submission notes. The desktop registry tracks
operations and timeouts. It does not serialize arbitrary submissions. Use
the bounded CoreClient effective_config call after the mutation completes,
as in ref 14b32ed5 actor_v2/facade.rs. Keep receipt and generation checks
on both sides of the asynchronous observation. A diagnostic delay must not
expire the mutation itself. No host effects. The desktop test targets compiled.
Revert this correction separately from the original snapshot changes.

### Reconciler closing and Service health (L2, ref 14b32ed5)

Port reconciler/mod.rs closing and sync_health_check to the existing actor
and its RuntimeReconcilerState. Parent cancellation gates background retries,
checked admission and Service follow-ups before the Shutdown command arrives.
Keep explicit shutdown waiters and worker cleanup. Read committed service mode
without copying the application document. ServiceActor probes daemon readiness
only while selected. The desktop IPC monitor still handles host transitions
and connectivity. Its legacy projection cannot overwrite the actor watch.
Remove this extra monitor when the remaining host-transition duties migrate.
No real service commands were run. 19 mailbox, dispatch, source and simulated
health checks passed. Revert the batch to undo the observation changes.

### Command identity and terminal delivery (L2, ref 14b32ed5)

Route the shared reconciler commands through call_as with one operation ID
from caller through the actor. Replace the per-command virtual methods with a
single dispatch entry. Follow ref's no-deadline wait for normal commands and
preserve an explicit timeout for bounded callers. A rejected send never ran,
so finish binary progress. A dropped reply retains the operation ID. Startup
keeps its cached first report, using this request's ID only on missing replies.
The existing worker returns application errors separately from transport errors
because an unsettled startup may still have a useful report. No wire changes.
Seven desktop fixtures and two shared startup tests passed. Revert together
with the fixture interface if rolling back.

### Desktop lifecycle owner (L2, same pinned ref)

Map ref actor_v2/facade.rs and setup to the desktop CoreFacade. Setup shares
one instance for both lifecycle ports. Remove LegacyCoreBridge, LegacyServiceBridge
and the parallel desktop API lease. CoreActor is the only production lease
owner, ServiceActor supplies probe, health and command settlement. Keep the
desktop transition lease until OS daemon commands move to the shared actor,
and the unbound manager path for fixtures. No IPC, UI or privilege changes.
Nine selected desktop tests passed, including stopped API and local operation
fencing. Revert this batch as a unit to restore the two bridges.

### Instance-bound controller reads and writes (L2, same pinned ref)

Port client/clash_api.rs calls to the CoreClient lease. Normal requests now
go straight to the actor without a separate status round trip. The desktop
running-client request still checks for a stopped core. RuntimeReconcilerClient
holds the existing optional router and injected fixture port together, so
the receiver is inner.reconciler instead of ref's mandatory inner.core_api.
Remove that difference when all fixtures supply the actor. Retain the desktop
version DTO, delay options and connection identifier contract. No host or
wire changes. Ran 19 shared projection/selection tests and 10 desktop checks
(including the stopped controller after review). Revert the client batch to
restore the previous acquisition route.

### Inspect the retained binding (L2, ref 14b32ed5)

Follow client/runtime.rs record_confirmed_apply and runtime_inspection.rs
recover_effective_snapshot. Read the pending snapshot held by the store,
checking the receipt, product and router generation before publication.
Review caught a same-instance reconnect path that would retain the old
generation. Rebind from the original artifact in the same watch update
as the receipt. The original Arc remains necessary for file promotion and
rollback. Only fixtures without a snapshot store reconstruct the pending
view on read. No API or persistence change. Seventeen runtime and inspection
tests passed, including generation 1 to 2 reconfirmation, old receipt rejection
and publication on generation 2. Revert both files together for rollback.

### Lifecycle ownership, ref 14b32ed5, base e9c44622 (L2)

Use the ref actor_v2/facade.rs pending action for Service writes from setup.
Follow core_lifecycle/workflow.rs restart order (stop, then start) and retain
the ownership checks for update and uninstall. No elevated operation, host
change, RPC change or data migration. The desktop host gate and readiness
hooks remain until the startup and release callers no longer require their
lease across reconciliation. The old command port and its separate failure
flag are confined to fixtures. The running-config fixture now uses CoreClient.
A read-only settlement probe runs outside the owner mutex so it cannot block
a concurrent submission. Five isolated actor checks passed, including a
production lease refusal with an unknown prior submission. No real daemon was
changed. Revert the setup, facade and transition changes together.

### Startup publication (L2, same ref)

Ref reconciler/mod.rs returns the startup report with its command. Chimera
retains an idempotent startup query for desktop callers and retries. Share
the immutable report at actor completion so the next Service command taking
the workflow cannot hide it. No IPC changes. The concurrent startup/Service
fixture failed before the change and passed with nine other desktop checks.
Revert the actor, progress and startup transaction changes together.

### One lifecycle workflow per reconciler (L2, same ref)

Map core_lifecycle/workflow.rs execute and replace_binary and the
reconciler startup, apply and completion paths to the concrete shared
CoreLifecycleWorkflow. Remove StartupHost, ApplyHost and ConvergenceHost
and the per-operation LifecycleHost forwarding methods. The fixture only
selects its extension command handler and lends the same concrete workflow.
Progress, terminal evidence, retry budget, reconnect signal and candidate
gate live on that workflow, which is no longer independently cloneable.
Retain locks while the worker moves out of the mailbox and typed fixture
startup commands until they use ordinary startup. No wire changes.
All-feature desktop test compilation and 16 isolated desktop tests passed.
Revert the workflow, executors and fixtures together.

### Runtime store and preparation (L2, ref 14b32ed5)

Use RuntimeSnapshotStore directly in the session, actor and desktop
composition. Its watch sender and revision allocator already clone shared
handles. Remove the outer Arc and RuntimeLifecycle alias. Preparation now
allocates through the same store as port selection, making a mismatched
revision allocator impossible. Keep attempt tracking on the runtime host,
outside the snapshot store. Use the shared transform diagnostic selector
so repeated transform IDs prefer the failing log. No persistence or wire
change. Desktop all-features test build and 30 isolated local runtime,
builder and preparation checks passed. Revert the store and its callers
together.

### Lifecycle publication (L2, ref 14b32ed5)

Follow ref runtime build publication for initial apply and retry through one build service and one product path. Remove desktop path injection. Rewriting on retry also repairs a missing disk product. Retain staged byte verification and readback before confirming the receipt because desktop recovery and the legacy projection consume that file. Keep the serialized host boundary. No persisted format or IPC change. Local runtime, build and preparation fixtures passed (30). Revert this batch together to restore separate path wiring.

### Core routing and Service commands (L2, ref 14b32ed5)

Map nyanpasu-core client/mod.rs, reconciler/{mod,workflow}.rs and core_lifecycle to chimera-core client and desktop callers. Read the Core actor directly, retaining the Service receiver as upstream does. Remove the second facade and its fixture injection. Explicit desktop controller requests still need fresh stop evidence, so share that check on CoreClient until callers no longer require it. Unknown status still attempts the binding.

StartService and RestartService now take no duration throughout the Rust command path. Keep the existing eight-second desktop readiness budget inside workflow execution while the desktop health monitor needs its host handoff. No UI, agent, IPC, host policy or storage format change. Router and Service filters passed (6 plus 3), including readiness ordering and explicit stop. No daemon mutation. Roll back the Rust callers and command variants together.

### Reconciler command ownership (L2, ref 14b32ed5, base c6c71513)

Align client/reconciler/{mod,workflow}, status publication, Service observation and runtime storage. Remove dynamic production dispatch, keep fixture injection isolated, preserve operation IDs, failure receipts, health epochs, both UIs and agent. No IPC, persistence, signing policy or host changes. Check native and fixture builds separately, run focused actor and publication tests, review each diff. Revert dependent commits in reverse order. Scope excludes changing user policy or pushing master.

Native call_as now executes on ActorClient. The dynamic facade exists only with test-support for actorless desktop fixtures. The typed lower request still carries internal recovery and checked-commit commands. Keep the handoff lock shared with upgrade admission. Mailbox completion publishes active, queued and completed IDs together through the ref watch before replying. Native library and all-feature test builds passed during migration. The mailbox/dispatch suite passed 16 checks including atomic queue publication after review.

### Service readiness (L2, same ref)

Native composition observes ServiceActor directly and allocates no legacy watch. Manager fixtures can still provide one. Keep the instance-directory ownership projection and desktop health epoch because IPC disconnects also retire desktop connections. Production health events do not republish legacy readiness. Verified native desktop compilation, chimera-core e2e-only compilation and 14 isolated desktop Service checks. Review caught an E2E probe arm for a fixture-only message, now gated with that message. Revert composition, actor and probe together.

### Runtime publication and rollback (L2, same ref)

Use ref RuntimeSnapshotStore watch ownership and RuntimeLifecycleState for live reads. Keep RuntimeCheckpoint for rollback only. Its restore reuses the allocator, never restoring a historical revision counter. ConfirmedRuntime gates inspection and publication with one acceptance check. Retry selects the exact artifact from the receipt, never an equal-digest promoted allocation. The desktop host verifies the actual bytes and still fences transitions, unlike ref's more permissive inspection reads. Test-only unbound publication remains for isolated recovery fixtures. Native desktop compilation, 50 runtime/local host tests and explicit retry without another Core apply passed. Revert the store and its readers together.

### Native workflow ownership (L2, same ref)

The native worker owns CoreLifecycleWorkflow directly, borrowing progress and the core for retry. Optional lifecycle, detached mutation maps and ProfileRuntime forwarding are confined to test-support. Service recovery returns its result through the executing command instead of a separate atomic flag. Read committed sources and convergence state directly. Retain the short progress locks while lower helpers still borrow the workflow across async operations.

Pass the shared commit sink to the native worker for confirmed port updates, as ref notify_bound does. Desktop setup remains the sole full startup publisher, even after a failed startup. Review found that passing the sink to CacheStartupUnsettled as well could run full effects twice. The actorless integration fixture supplies a test-only watch. Four desktop tests passed, including one native checked commit binding notification, shutdown binding, recovery budget and concurrent startup. No OS proxy or Service changed. Revert composition, commands and worker together.

### Desktop Service owner (L2, same ref)

Remove ServiceSource and the duplicate host-selection fallback. Production construction requires both a ServiceClient and the shared Core facade. Only manager fixtures can omit them or use the one-shot restart command. Keep ServiceHealthRounds in service_policy so the desktop monitor can discard late results without compiling a second command actor. Keep outstanding command drain at shutdown because OS helpers may outlive callers. Native build and six desktop actor/health tests passed. Revert the adapter, facade and actor policy changes as a group.

### Reconciler startup and recovery ownership (L2, same ref)

Map nyanpasu-core client/core_lifecycle/workflow.rs and client/reconciler to their chimera-core counterparts. ActorClient derives startup dependencies from its workflow. Candidate checks, release observations, confirmed bindings and recovery eligibility use the lifecycle directly. The workflow publishes an optional failed Service generation to the observer. Generation zero is valid. The router's committed host and connectivity decide recovery, including a final check before invoking the helper. A standalone manager without a router still needs its run type. Remove this fallback when the remaining manager fixtures use a router. The watch lets the observer read while the worker owns the workflow. It does not maintain a second writable generation.

Acceptance covers startup contention, stale generations, host selection and recovery budget. Five desktop fixture tests and three core policy tests passed. No external RPC, permissions, persisted schema, branding, host mutation or UI changes. Revert this batch together to restore separate spawn arguments and the mailbox delegates. Any new public authorization or migration would need separate approval.

### Lifecycle submission ownership (L2, ref 14b32ed567f3f9768c01167e67f9758da279625b)

Align client/core_lifecycle/{apply,workflow}, actor_v2 and client/reconciler with the pinned nyanpasu-core paths. The workflow captures the old connection and submits through its own Core. Drop desktop unit, replacement-only and settlement adapters. Only test-support has the synthetic verdict chain. Preserve the already checked CoreSpec and the operation registry until the shared router can own all desktop operations including cancelled helpers. An uncertain result still revokes the prior receipt. No RPC, persisted format, brand or host changes. Native desktop check and 39 local runtime/apply tests passed. Revert this commit as one unit. Further authorization needed for new privileges or migration.

### Core observer and controller access (L2, same ref)

Match ref client/mod.rs, clash_api.rs and reconciler/mod.rs. Only the application holds CoreClient for controller leases. The outer reconciler now observes status and events with CoreObserver. It no longer holds a lifecycle port or leases controllers. The outer application still needs the port for desktop baseline recovery and confirmed inspection. Only isolated fixtures may omit the router and supply a synthetic API. Preserve command and RPC shapes. Native library and all-feature desktop test compilation passed. Revert the four client files together.

### Startup ownership (L2, same ref)

Move startup execution and proof transitions to CoreLifecycleWorkflow. Remove StartupTransactionHost and the separate StartupExecutor object. Service reads subscribe to the same actor directly. The workflow and progress share one signal. Keep the admission fence until mailbox completion. Seven isolated startup/authority tests passed after fixing the lease failure path. No public RPC or host changes. Revert the startup and transaction files together.

### Single-session proof and publication (L2, same ref)

Use the lifecycle's original SessionPortResolver and candidate context throughout apply, retry, startup and completion. Resolve a pending product only from the accepted runtime store in production. Recheck its target after the asynchronous source read. Move retirement, release, quarantine and receipt verification onto the lifecycle itself. Keep independent stop and receipt evidence because the Service can update a revision without changing its process. The missing-report fallback also derives its result from the cached outcome. Eleven isolated desktop tests passed, including file-only repair and refusal of an unreadable owner. No real Service or RPC changes. Revert ownership, session and proof edits together.

### Core facade recovery and Service commands (L2, same ref)

Read router projections directly and consume settled actions on the shared actor_v2::facade::CoreFacade. Remove status, recovery capability, settlement, recovery and host-selection delegates. One move_execution_host operation retains the desktop registry and invalidates or restores local bindings on a failed handoff. Startup adoption cannot start a daemon. This retains the desktop transition lease for OS commands until the shared actor owns the outstanding helper drain. Standalone manager fixtures have no router. No system Service was changed. Nine isolated Service tests and all-feature desktop test compilation passed. Revert shared and desktop host changes together.

### Runtime round state (L2, same ref)

As in ref client/reconciler/apply and workflow, the selected configuration and interruption belong to one operation. RuntimeProgress now owns WorkerTerminal, reset with the pending attempt and consumed once. Keep one short progress lock because desktop dispatch still borrows the lifecycle across async commands. Do not hold it through Core I/O. Only the mailbox executes the effect after validating that the source is still current. Two state/worker tests and six desktop fixture tests passed. Revert progress, executor and fixture changes together. No change to external contracts or user data.

### Runtime receipt and baseline reads (L2, ref 14b32ed567f3f9768c01167e67f9758da279625b)

Match nyanpasu-core client/runtime_recovery and core_lifecycle with the existing shared actor_v2 runtime owner. Capture the accepted receipt before refreshing the actor, reject uncertain or displaced bindings and keep stopped, never applied and unobservable baselines separate. Only fixtures inject those two reads through CoreLifecyclePort. The desktop facade calls the shared lookup for publication repair. Selection proof now uses the lifecycle's own authority. Preserve the extra instance and connection checks because a disconnected projection can retain a stale snapshot. No UI, RPC, branding, installed Service, privilege or data changes. Seven focused desktop tests passed using isolated actors. Revert this batch together. New authorization or persistence changes require separate review.

### Workflow ownership (L2, same ref)

Follow core_lifecycle/workflow and reconciler/workflow by running source capture, apply, committed recovery and startup convergence directly on CoreLifecycleWorkflow. Eliminate SourceTransaction and parallel host/state arguments. Keep the existing mailbox serialization and shared borrows because desktop and fixture callers still borrow the workflow across await. No new external API, storage or host effects. Acceptance covers startup fallback, explicit retry, checked apply and authority. Seven focused desktop tests and the all-feature test build check passed. Revert this batch as one unit. No permission changes authorized.

### Profile source dispatch (L2, same ref)

Follow ref core_lifecycle/apply and reconciler/preparation. Get the API instance from the actor and the gate and ports from the same runtime host. Replace the four production source overloads with one desktop dispatch for the remaining manager path. Preserve the committed digest, staged bytes and explicit Service release evidence. These cannot be reconstructed from disk during the handoff. Remove this boundary when all desktop applies use prepared products. Baseline replay is only used by fixture TCC. Keep its exact-byte restore there and retain native rollback in the actor. Independent review flagged the fixture source path, so route both apply and compensation through the same source dispatch. Seven focused desktop tests passed before the fixture adjustment. No new IPC, storage or host operations. Revert the dispatch and callers together.

### Native observations (L2, same ref)

Map ref client/reconciler/mod.rs ClientInner and its nine observation methods directly to the shared client. Store the actual observer, snapshot store and watch receivers at setup. Production requires the runtime owner before opening a session. Injected clients may omit the router or mailbox and retain their existing optional reads. The desktop configuration observer uses reconciler_events to support both builds. Preserve a ServiceClient for the existing actor lifetime and keep the before/after instance checks for asynchronous inspection. Native and all-feature test-target checks passed. These check both Rust shapes, not actual desktop startup. No IPC or persistence change. Revert the shared client and desktop observer together.

### Observed bindings (L2, same ref)

Port client/runtime_recovery::ObservedRuntime and matches_confirmed_apply to AppliedConfigBinding. The host, connection generation and revision travel together through reconfirmation. Keep rejecting stale disconnected projections and contradictory core kinds. Only direct endpoints lack a router generation. Match the exact revision, source, running epoch and instance for those calls, preserving the unbound legacy case without fabricating a generation. No persisted format changes. All 32 filtered core tests passed including mismatched host evidence, reconnection and exact-byte restore. Revert both Rust files together.

### Receipt consumers and publication repair (L2, same ref)

Follow ref client/ports, runtime, core_lifecycle/workflow and reconciler/apply. SessionPortResolver::runtime clones a watch sender, never the store contents. The workflow retains that handle for pre-submit invalidation and pending publication. A retry checks the committed target and accepted receipt, writes only the pending product and rechecks the receipt. The shared diagnostic read takes one borrow for both the applied output and transform failure. Core API reads use the existing actor, with injected endpoints confined to test support. Keep the selected-host check on historical receipts for binary replacement and stopped-proxy decisions. Keep the transition exclusion in read() until the legacy execution-host handoff is gone. No change to branding, RPC data, profiles on disk, installed service or host settings. Revert the batch together. Any change to authorization or persistence requires new review.

Acceptance covers instance replacement, host transitions, restoration, Service refusal, source capture, explicit retry and shared session state. Review covered the real shared path and fixture differences. Neither the Rust fixtures nor the native compile check establishes desktop or OS behavior. For the round starting at da4b83db, compare production Rust function names and parsed bodies across changed files, excluding tests, fixture modules, pure moves and deleted wrappers. A changed caller is an integration change, not a byte-for-byte upstream copy.

The round touched 108 production function bodies under that comparison. Eleven match ref by name and parsed body after brand substitution, including nine reconciler observations, SessionPortResolver::runtime and RuntimeSnapshotStore::accepted_binding. The other 97 include changed consumers and local integration. They are not counted as exact upstream copies. Across the round 47 distinct tests passed in filtered cargo test --offline --locked --lib invocations for chimera and chimera-core. The final five focused checks covered explicit product repair, source authority, lifecycle visibility and stale inspection. No full suite or desktop E2E was run.

### Routed prepared submissions (L2, ref 14b32ed567f3f9768c01167e67f9758da279625b)

Move checked submission out of the Tauri CoreLifecyclePort override. Use the same actor_v2/facade::CoreFacade terminal as ref core_lifecycle/workflow::submit_runtime. Keep the registry because the desktop caller may cancel while the operation is still running. Record uncertainty in the admitted task. Split diagnostics out of the timed mutation and confirm the status, topology and applied revision before publishing. A slow effective-config request must not exhaust the mutation budget. No new synthetic candidate file for the checked route. Preserve held-file validation for fixture Profile Try and use the existing host for cleanup after recovery. Production profile edits already go through the checked source inbox. The inline endpoint remains for the older committed-source path until all such callers submit a prepared product.

No IPC, user data, installed services, network or brand changes. Revert this batch together. A new permission or data migration needs review. Independent review identified the timeout and cancellation windows, both corrected before commit. Native and all-feature test builds and 17 focused facade, candidate and direct endpoint tests passed. These tests do not run a live Service.

### Committed reads after Core submission (L2, ref 14b32ed5)

Follow client/{application,clash_config,session_state} snapshot reads through
reconciler, Core lifecycle, traffic and desktop callers. Read document and
version together. Remove the tuple accessor and confine typed shortcuts to
fixtures. The actor and static fixture share the same snapshot API. No change
to IPC, storage or branding. Both locked offline chimera library and all-feature
test target checks compiled. Revert this batch to restore the separate readers.

### Block mixed profile input after compensation failure (L2, ref 14b32ed5)

Port state/mutation/profile_content, reconciler/preparation, Profiles startup,
replay and profile-io cleanup classification. Check candidate, committed and
sync reads before touching content. Replay the on-disk revision before repair.
Only unresolved journal or cleanup cancellation blocks content after replay.
A failed catalog restore requires restart. No schema, network or public RPC
change. Preserve the existing cleanup reason externally. Chimera's detached
persistent manager needs an owned guard and a settlement callback to classify
resource vs catalog failure even if the requester disappears. Retire these
when persistence itself owns the upstream transaction. Keep the regular-file
check protecting mirror reads against special files.
Locked offline chimera library and all-feature test targets compiled.
13 chimera-core tests passed with filters state::mutation::profile_content,
reconciler::preparation::tests, authoritative_target_covers, test_local_write_,
materialization_reconciles_before. No desktop or host mutation test. Revert
this batch together to restore previous capture and replay contracts.

### Native source owners for checked application (L2, ref 14b32ed5)

Map client/{application,clash_config,session_state} and state/session_state
to ref directly. Production owns the actor, committed snapshot and settings
receiver in the shared inner object. Keep static variants only for fixtures.
Build CandidateGateSources from the actual owners in the core crate so the
desktop does not choose the dependency's test configuration. Preserve existing
mirror commits, error types and session shutdown barrier until the remaining
legacy writers migrate. No UI, network, wire format or branding change.
Rollback by reverting this commit. Authorization changes remain out of scope.

Offline locked checks for chimera --lib and --tests --all-features passed.
Ten focused chimera-core tests passed (session_state, checked overrides,
source-only patch and conflicting versions). Static review found no blocker.
No live proxy, desktop UI or Service tests.

Across this round from 84ca623a, 116 production Rust function bodies changed
by name and token comparison after removing test-only functions and moves.
21 match the same file and function name in ref after branding substitution.
Two of these are the source_versions and committed_version helpers for ref's
begin_round fallback. Chimera's startup still uses its own failure identity
and does not call these yet. Exclude those two from integrated counts.

### Start a committed runtime round (L2, ref 14b32ed567f3f9768c01167e67f9758da279625b)

Map reconciler/startup::begin_round to the same module and RuntimeReconciler.
Use the checked gate's RuntimePreparation for committed content, including
external profile policy. Observe recovery versions on capture failure. Close
before submission and consume settled Core actions before trusting inputs.
Chimera's mailbox still owns the final Round and release policy. Pass its
lifecycle explicitly to avoid locking candidate retention across async I/O.
Reject a source advance or changed handoff target before applying. Keep
ungated capture for construction and fixtures. Leave Stop independent.
No UI, IPC, privilege, branding or persistence changes. Roll back this commit
to restore the split capture path. Locked offline core build and seven focused
startup, preparation and recovery tests passed, without a live Service.

### Service recovery and host adoption (L2, same ref)

Move core_lifecycle/workflow::{follow_host,recovery_due,recover_service_endpoint,
finish_service_recovery,move_execution_host,adopt_ready_service} to shared
Core decisions. Production no longer dispatches move_execution_host through
CoreLifecyclePort. Retain the local operation registry for cancelled callers
and the shared Core mutex for serialized Service actions. Recheck under the
mutex before spending recovery budget. Only an actual host change resets the
policy. LocalRuntimeHost already invalidates ports at selection, so repeated
status observations must not invalidate newly published bindings.
No daemon install or host changes during verification. Four focused core tests
passed for budget, generation, preparation and handoff. Static review found no
blockers. Revert this commit to restore the desktop handoff route.

### Confirmed Service release and Core status (L2)

Map ref 14b32ed5 client/core_lifecycle and actor_v2 to the same Core paths.
Use the shared router for lifecycle status, including rollback. Reject uncertain
status. Retain a generation fence on confirmed daemon shutdown because the
desktop Service command can finish before the router receives disconnection.
Retire that binding without a second stop. Re-adopt after degraded restart.
Remove this extra proof when daemon and router acknowledgements are atomic.
No IPC or host changes. The confirmed_daemon_stop core test and eight isolated
desktop lifecycle tests passed. Static review cleared both handoff findings.
Revert this batch together to restore the previous status path.

### Bound controllers and connection demand (L2)

Ref 14b32ed5 actor_v2/api, clash/{ws,connection_rates}, client/clash_streams
map to the same paths. Require the router binding for every production
controller. Detached controllers are fixtures only. Main, legacy and agent
retain their existing entry points. Use ref's renewable demand for polled
details. Preserve explicit shutdown, log ownership and monitor panic propagation
until desktop cleanup and log configuration share ref's owner. Keep chrono
for the existing clock dependency and the Chimera Client WebSocket fallback
until the kernel supports the standard handshake. Reject empty instance IDs.
Four isolated tests passed (polled_details, same_instance, revoked_lease,
api_lease filters). Static review found no blockers. No live core or UI test.
Revert this batch atomically to restore the optional identity contract.

### Committed reads at lifecycle boundaries (L2, same ref)

Map ref client/reconciler/startup, core_lifecycle and traffic StateSnapshot
reads to the corresponding Chimera clients. Load the actor's immutable
VersionedState once per sample. Preserve version checks before publication
and local-source probe consent. Owned inputs still need a copy. The write
clients also supply read handles here because they still implement staged
commits. Remove the two load helpers when workflow construction passes
separate StateSnapshot handles throughout. Fixtures reconstruct a matching
pair from their own snapshot. Settings DTO access keeps ref's snapshot API.
No persistence, UI, permissions or host changes. Revert the snapshot batch
to restore owned reads. Independent review found no blocking issue.
Five focused tests passed with cargo test --offline --locked -p chimera-core
--lib -- authoritative_target_covers ref_recovery_budget confirmed_daemon_stop
polled_details same_instance. This covers fixtures, not live Service behavior.

### Actor evidence and Service release (L2, ref 14b32ed5)

The local split of 70973da4 retains its controller and snapshot changes.
The second commit also includes exactly the seven previously pending file
edits, including required rustfmt changes. The starting worktree tree ID
was 32b66f23138e6f7af2939bcbe6497c43c717a8f4. Recovery ref
refs/recovery/round29-70973da4 preserves the original commit.

Map ref client/core_lifecycle/workflow and reconciler/committed to the
workflow, operations and service modules. Take readiness and generation
from one ServiceClient probe. Only injected tests may supply legacy evidence.
Keep installation ownership checks as the current desktop daemon can serve
a different data directory. Keep the transition lease around release until
the actor alone admits desktop daemon commands. Registry handles now belong
to the workflow and status projection has one fallible implementation.
No public IPC, host, UI or persistent changes. Static review passed. Ran
cargo check --offline --locked -p chimera --lib and --tests --all-features,
and cargo test --offline --locked -p chimera --lib -- ref_service_actor_generation
startup_service_evidence_keeps ref_service_actor_does_not_publish
service_handoff_lease_failure stop_service_hands_core_back (5 passed).
No live Service test. Revert the batch to undo the ownership changes.

### Versioned recovery inputs and mutation results (L2, same ref)

Copy the reconciler mutation module, EngineVersions, selection and outcome
logic from ref. Pass the state engine Version through application and Clash
snapshots, CAS, source admission and checked commands. Remove the duplicate
domain conversion. Keep partial mailbox observations separate from the full
round, since an unobserved source cannot acknowledge even version zero.
Use numeric versions at existing receipt, diagnostic and fixture boundaries.
The legacy multi-domain transaction retains its atomic rollback checks.
No wire or persistent changes. Seven focused core tests passed for checked
notices, version zero, source authority, settlement, history and selection.
cargo check --offline --locked -p chimera-core -p chimera --tests --all-features
passed. Independent review found no blockers. Revert together with consumers.

### Profiles settlement (L2, same ref)

Map upstream client/mod.rs profile operations and state/profiles/actor.rs
to client/profile_operations.rs and the corresponding actor. Require the
Profiles owner outside test fixtures. The source publication decision now
travels with both kinds of report. Use receipt.source_version directly
instead of storing a duplicate revision. Share configuration_outcome for
the bounded wait. Source-only changes skip it, missing evidence stays Pending.
Retain layout notifications and existing main/legacy UI refresh events.
No new permissions or persisted data. Revert this commit as a unit.
Independent review checked both paths after correcting the initial assumption
that a persisted source already proved settlement. Native and all-feature
desktop checks passed. Fixture checks cover layout and activation only.

### Service recovery tick (L2, same ref)

Map ref client/reconciler/mod.rs ServiceRecoveryTick to reconciler/actor.rs.
Check lifecycle.recovery_due directly. Remove the asynchronous host query
from the shared workflow and desktop fixtures. The worker consumes evidence
for the previous action under the Core lock before reserving an attempt.
Keep admission checks for uncertain, busy and closing mailbox states and
an outstanding lease. Unlike ref's mutable owner, this worker can be queued
behind another action. Remove the recheck only with exclusive ownership.
No host actions, UI or protocol changes. Revert this commit to roll back.
Independent review found no blocker. Native desktop and all-feature tests
compiled. The following focused tests passed with offline locked Cargo.

- chimera --lib --all-features -- proxy_group_layout_is_profile_scoped create_proxy_group_folder_moves set_layout_commits_folders auto_activation_uses_actual
- chimera-core --lib -- ref_recovery_budget failed_generation_does_not_convert confirmed_daemon_stop

From b8b4ccb3 the Rust syntax comparison counted 109 changed production
function bodies, including integration changes. Ten match ref by name
and body tokens after branding, nine in corresponding files. This does
not establish full parity for the remaining functions.

### Service readiness and prepared runtime admission (L2, 47bfdf00)

Use pinned ref 14b32ed567f3f9768c01167e67f9758da279625b, runtime 2845e427.
Map client/core_lifecycle/workflow.rs and reconciler/startup.rs to the
shared workflow, startup_executor, committed_round and convergence_executor.
Goal: select the same eligible host for startup, failure reporting and
recovery. Keep the existing single watch for startup observers. A foreign
runtime must never count as available to this instance. No UI, IPC,
persistent format, privilege or network changes. Roll back signed batches
in reverse order. Native and fixture compilation and focused Rust tests
are the acceptance checks, without starting the system service.
Independent review found no blocker. Offline locked all-feature test
compilation and chimera-core --lib filters ref_recovery_budget,
failed_generation_does_not_convert and ref_effective_host passed (3).

### Prepared-only Core submissions

Ref core_lifecycle/ports.rs has no inline profile apply. Restrict
reconcile_with_profile_source, validate_profile_runtime, ReconcileProfiles
and raw profile dispatch to fixtures in the shared ports, actor and Tauri
facade. Production requires the checked gate and willing owner. An
unavailable candidate remains waiting. During review the Local to Service
path still depended on implicit selection in the old adapter. Start and
Restart now check the ready generation and stopped Core and adopt under
the transition lease before prepared apply, with a run-intent recheck.
The separate lease remains until the desktop platform helper is retired.
No change to the legacy UI. Re-review found no blocker. Native compilation
passed. Four all-feature chimera --lib fixtures passed (service_startup_submits_one_prepared_core_only,
desktop_service_commands_share, service_control_commands_share,
service_handoff_lease_failure). No live daemon transition was exercised.

### Committed read interfaces (L2)

Match ref client/mod.rs get_app_config, get_clash_config and get_profiles
async contracts. RPC handlers, desktop IPC, agent, service transition and
hotkey callers await the same source. Synchronous handlers keep
app_config_snapshot. Validation reads snapshots before accepting a patch.
No frontend payload changes. Offline all-feature test compilation passed
on macOS. Review also identified a Windows-only synchronous TUN guard.
Both stop and uninstall now await it. No Windows execution claimed.

### ClashConfigClient ownership (L2)

Match client/clash_config.rs and client/mod.rs with the shared typed
ClashConfigClient. Desktop uses the same owner as the reconciler, including
legacy CAS and rollback. Remove the duplicate desktop handle, Deref wrapper
and asynchronous snapshot shim. Platform validation and legacy saves stay
at the desktop boundary until those formats are retired. No schema changes.
Native and all-feature compilation passed. Four offline locked chimera-core
--lib tests passed for clash_version_conflict_after_preflight,
typed_clash_patch_checks_before_commit, rejected_clash_candidate_keeps_source
and source_only_clash_patch. Independent static review found no blocker.

### Service status publication (L2)

Follow the sole ServiceActor publisher in ref client/reconciler/mod.rs.
Remove the legacy status watch, probe, restart-policy sample, phase dispatch
and worker completion fields from native builds across actor, worker, client
and workflow. Keep them only for injected actorless fixtures, which verify
the old probe contract. Startup and endpoint recovery still observe actor
generation and ownership. Static review and native and all-feature checks
passed. Revert the batch to restore the optional watch fields.

### RuntimePreparation and recovery evidence (L2)

Copy ref reconciler/preparation.rs constructor group and capture through
strict/committed preparation. Keep new private so from_session always
installs the allocator of the Core store, shared even across restore.
Allocation remains fallible on exhaustion. Return PrepareFailure with the
candidate intact. The check, profile transaction and binary replacement
owners keep evidence with the source where available. Use ref plan.rs
blocks_fallback and workflow.rs reportable_candidates. No write to the
active runtime on candidate refusal. Independent review found no blocker.
Both desktop checks passed. Six offline locked chimera-core --lib tests
passed for rejected_build_names_its_own_unpublished_candidate,
real_builder_and_ref_preparation_share_bytes, committed_target_uses_one_core_owned,
profile_tcc_try_prepares_one_strict, observer_ignores_repeated_probes and
lifecycle_panic_preserves_recovery_evidence. No live Core or network tests.

### Core selection (L2)

Restrict CoreLifecyclePort::change_core, the facade implementation and the
manager lease selection route to fixtures. The production desktop command
selects a core through an Application patch and receives the same committed
outcome as other configuration clients. No privileged actions or real
core launch. Native check and the two isolated change_core tests passed on
the default stack, including postcommit failure. Independent review found
no remaining direct production caller. Revert this commit as one unit.

### Service ownership and configuration sources (L2, base 82d8196d)

Use the clean gitlink 14b32ed567f3f9768c01167e67f9758da279625b and
Chimera runtime 2845e427. Map ref backend/nyanpasu-core/src to
backend/chimera-core/src, NyanpasuAppConfig to ChimeraAppConfig, retaining
the Service wire directory names. Map ref tauri/src/ipc/system/service.rs
to the service commands in tauri/src/ipc.rs. Both desktop presentations
continue through the existing service-mutation commands. Agent diagnostics
read the same observed status. Preserve existing payloads, permissions,
distribution, data format or UI flows. No live host or daemon mutations.

- Follow actor_v2/service_actor and client/reconciler/mod.rs for daemon
  probes, readiness and connection retries. Remove the desktop monitor
  and retire command forwarding through the transition lease.
- Follow client/core_lifecycle/workflow.rs, reconciler/startup.rs and
  plan.rs for host-specific proof. Retain refusal of a foreign instance,
  unresolved operations, and Windows TUN preflight.
- Follow client/clash_config.rs and state application and Clash transactions
  for one checked configuration source, preserving rollback and receipts.
- Accept only with native and fixture compilation, scoped Rust checks of
  refusal, handoff, retry and commit behavior, and independent diff review.
  Roll back signed batches newest first. New permissions, migrations or
  changes to privileged operations require separate approval.

#### One daemon health monitor

Remove the desktop startup probe loop and the monitor stop adapter. Feed
the OS adapter into ServiceActor directly. Keep the extra config and data
directory comparison because this installation can share a daemon binary
and version with a different desktop. A change to just the installation
must reach consumers. Revisit when the actor itself isolates instances.
The old monitor helpers exercised in test fixtures do not establish
production health. Keep the Windows preflight and stop/uninstall checks.

Native desktop and both crates' all-feature test checks compiled. Passed
offline locked chimera-core --lib filters the_health_check_probes_while_on
(including a same-version directory change), observer_ignores_repeated_probes,
native_restart_preserves_single_service_actor_command_boundary, and
chimera --lib --all-features filters production_service_status_uses_ref,
ref_service_actor_is_the_source, foreign_runtime_cannot_claim_ready and
preflight_rejects_handoff. The restart fixture checks the legacy test
adapter. Independent review prompted a guarded Windows retry. No Windows
execution, privileged command or UI interaction was exercised.

#### Service update failures

Map ref nyanpasu-runtime-values/runtime_error, rpc-protocol/types/{errors,
public_errors} and rpc/privacy to chimera-contracts and the corresponding
RPC crates. Add the update_service error alternative required by the
workflow. Preserve retryability and operation identity internally and
disclose only the category on the public surface. No new callable RPC.
The all-features Specta update_typescript_bindings generator passed.
Independent review checked the four generated alternatives and projection.

#### Serialize Service management in the lifecycle round

Use ref client/core_lifecycle/workflow::execute and actor_v2/facade for
daemon commands. ActorClient and the reconciler now queue start, stop,
retry and recovery without a desktop host lock. Preserve the existing
update handoff reservation. On Windows its exclusive side also protects
TUN preflight against concurrent recovery. The reservation ends when
preflight finishes. It does not cover the subsequent configuration commit.
Ready must be compatible and owned. Wait for pending IPC within the caller
budget, reject a stopped daemon on preflight and keep the verified local
handback after a stop. Retain the fixture lease only for injected adapters
without a Service actor. Cargo feature unification cannot select it on
the real desktop. Remove it once these injection tests use an actor.

Both native and all-feature checks compiled. Locked offline tests passed
on chimera-core --lib (readiness_waits_for_ipc, queued_service_or_stop_precedes)
and chimera --lib --all-features (service_owner_refuses_update_and_uninstall,
stop_service_hands_core_back, start_and_restart_service_confirm_ready,
startup_lease_failure_caches_an_unsettled, startup_retry_lease_failure_is_drained,
typescript_bindings_are_fresh). Independent review led to the above fixture
and preflight fences and to distinguishing manual command priority from
source notification deferral. Verified that case with MarkDirty. These
fixtures do not exercise Windows, a real daemon, a real network or the UI.

#### Endpoint admission for coexisting desktop instances

Ref actor_v2/service_actor returns an endpoint after the protocol gate.
Chimera's installed and development builds can share the daemon. Check
the latest successful probe's config and data directories at all four
endpoint creation sites before adoption, convergence or recovery, including
the fresh probe after a daemon restart. Keep the wire fields intact.
Remove this difference when IPC endpoints are instance-scoped. Independent
review traced the production factory from setup through the desktop owner
resolver. Locked offline chimera-core --lib filters
startup_does_not_update_a_compatible_daemon_of_another_instance and
recovery_retries_a_live_daemon_without_a_status_response passed. The first
also exercises simulated restart with a foreign owner and subsequent
same-instance recovery. No real daemon was probed or started.

#### Handoff report and recovery policy

Use the CoreFacade pending handoff and its HandoffReport in
client/core_lifecycle/workflow. Retire the second host field and the
post-command status refreshes in the startup and committed executors.
Only a completed handoff or an explicit
Service start or selection, may re-arm the connection budget. Reconnection
success and NoChange do not. Keep the shutdown guard, retry floor, the
independent OS start budget and the generation check for an observed stop.
Chimera retains a cancellation guard while the shared runtime owner can
outlive a worker. A startup handoff still needs to verify the selected
instance before unlocking ordinary commands. Remove the extra guard once
the facade is the exclusive owner of all local runtime operations.

All-feature checks compiled. Offline chimera-core --lib filters
ref_recovery_budget_does_not_rearm, a_handoff_stays_pending_only_without_a_reply
and prepare_service_host_does_not_transfer_core_ownership passed.
Review traced the generation and cancellation paths and caught an early
startup admission in the draft. The final admission stays in startup_executor.
A same-host re-adoption retains the prior binding only for strict live
instance and revision checks. Reconcile when no matching receipt remains.
Stop handback, Start/Restart readiness, owner change during recovery and
receipt reuse passed as four chimera desktop fixtures. A final inspection
also required retiring an unverified binding before any retry that may
fail before submission. The broader ownership checks cover this final tree.

#### One runtime ownership proof

Map ref core_lifecycle/workflow::Ownership and reconciler/startup::converge
to the workflow, committed_round and decision. The mailbox, startup retry,
worker and observer share one proof. No completed worker copies a stale flag
back. An absent initial observation cannot authorize the fast path or
trigger a retry before startup. Startup and explicit service operations
establish the selected host only after their respective ownership checks.
On a failed manual handoff request recovery once, even without a new
readiness notice. Worker loss and panic withdraw proof.

The desktop still allows source notices during an outstanding worker, so
the proof is shared with ingress. An established connected host with a
verified receipt skips the second Service probe. Unlike ref, keep one fresh
probe and reconfirm the receipt because a coexisting instance can change
the daemon and deferred Profile retries need not call committed_run_type.
A contradictory observation uses the full ownership plan. Remove the
extra probe when the transport and ownership are instance-scoped.

Locked offline chimera-core --lib filters capacity_and_owner_fences,
lifecycle_panic_preserves_recovery, source_round_first_checks_s2,
observer_ignores_repeated_probes, host_transition_hides_binding,
queued_service_or_stop_precedes, reconciler::completion::tests::,
the_health_check_probes_while_on and source_notification_does_not_reapply
passed. The last two include a change of Core within one daemon and
both planning paths. Desktop --lib --all-features filters
source_owner_handoff_resumes_latest_committed_target_automatically,
service_owner_change_during_recovery_blocks_local_apply,
startup_does_not_mutate_or_handoff_unreadable_service_owner,
ready_service_reconcile_failure_retires_owned_core_before_local_fallback,
service_release_selects_local_before_one_prepared_core_apply and
ref_service_actor_generation_drives_startup_recovery_not_legacy_watch passed.
Independent review prompted the manual retry, fresh evidence and panic
changes. Recompiled all-feature tests after those corrections. The tests
are policy and fixture checks, not a running desktop or system daemon.

#### Attribute configuration notifications at the source

Same L2 scope and baseline. Port nyanpasu-core/src/client/event_sink.rs,
the CommitNotifications section of client/effects/{actor,ports}.rs and
sync/dirty.rs to chimera-core. The Application, Clash and Profiles owners
supply Attribution through the effects and UI fan-out. A sync-origin
document still refreshes both UIs, without triggering a new sync. Replace
the inline broadcast loop in client/sync.rs with sync_on_change. The
existing StateChanged wire names, runtime transform event, desktop sink
and explicit effects shutdown remain. The Profiles Replace handler scopes
its origin over the existing in-task commit until that owner takes it
explicitly. File-only profile transfers are a separate boundary.

Cargo check --locked --offline -p chimera -p chimera-core --tests
--all-features passed. Cargo test --locked --offline -p chimera-core
--lib -- sync::dirty::tests:: client::event_sink::tests:: passed (3).
No remote sync, credentials or desktop session were used. Revert the
notification change as a unit with its callers.

#### Keep the runtime mailbox available during configuration writes

Same L2 boundary. In ref client/reconciler/workflow.rs, the worker saves
explicit Start/Stop intent before finishing. In Chimera the existing
Checked request also waits for an exact-byte ACK, so waiting for the
Application actor from Completed would let the two mailboxes wait for
one another. Move the original proof and intent write to the active
worker. Return its Round, join the worker and settle exactly once. Keep
the final source fence in the mailbox for every other trigger.

Independent review also identified a version race. A later source-only
publication such as a saved Start intent supersedes pending checked bytes.
Keep rejecting the old version, and request the latest committed target
once when that queued work belongs to the same domain. Preserve outstanding
mode-effect evidence. No automatic apply while stopped or closing.

In backend, cargo test --locked --offline -p chimera --lib --all-features
with stop_core_intent_persists_across_restarts and explicit_stop_intent_survives_profiles
passed. The two-package all-features --lib filters persisting_stop_intent_leaves
and source_only_intent_supersedes also passed. The first holds a temporary
source mirror open during a real mailbox ACK. The second checks dispatch
and stale rejection separately. Core and daemon are simulated. Revert
dependent source-owner changes before restoring the previous timing.

#### Move typed configuration transactions to the source owners

Same L2 scope, reference and rollback order. Port ref nyanpasu-core/src
state/{application,clash_config}.rs, the matching client methods, the
mutation receipt protocol, client/core_run_intent.rs, the sync apply paths
and the hotkey settlement call in client/effects/actor.rs. The owners now
validate, prepare, commit, publish and release checked proposals. Both
desktop UIs and the agent still use the same requests. Sync writes pass
their version and attribution explicitly. Preserve the Chimera mirrors,
policy validation and channel rules. Leave out validation for fields
absent from the Chimera schema. No stored format or authorization change.

ReplaceRequested carries the expected source version, requested effects and
whether a host change needs validation followed by a fresh plan. That last
case cannot submit bytes prepared for the previous Core. Remove this extra
message when the preflight and preparation share the upstream snapshot.
Old prepared paths for special desktop commands are still separate here.
A hotkey save now waits on the published effect once. Independent review
also covered explicit Effects shutdown, which must release pending readers
after draining the fixture port even if Completed is no longer consumed.

Offline locked checks passed for chimera --lib and the two packages
--tests --all-features. In chimera-core --lib the state::application and
state::clash_config actor and receipt filters passed (14), as did the two
mutation_tests modules (12) and the two effects shutdown filters (2).
These use isolated sources and fake host effects. No real registration,
Service, remote synchronization or desktop E2E was exercised.

#### Retire the production Application patch command

Same L2 scope and rollback order. Follow ref client/mod.rs application
admission and state/application.rs. The live desktop now sends every
Application patch to the typed source owner. For host changes, ask the
runtime mailbox for admission without caching executable bytes. An
uncertain or closing mailbox refuses the proposal before persistence.
Recoverable startup ownership still uses a fresh committed target. Keep
the exact version fence across platform preflight and legacy mirror
publication. The former command requires an isolated source and the
native workflow rejects it even with Cargo test-support unification.

Review covered the fixture and mailbox bypasses. Both were closed. The
static dual-window fixture now declares itself isolated. The two-package
locked offline all-feature library filters covered source replanning,
Service preference, startup retry, Core selection, host change refusal
and acceptance and the Stop intent ACK. The desktop mock test
a_committed_switch_wakes_the_new_window_if_the_queue_is_not_empty passed.
Raw Clash overrides and the cross-domain legacy rollback transaction
still have dedicated paths. No desktop or daemon was launched.
