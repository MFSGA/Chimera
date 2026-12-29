# RuntimeReconciler: independent Service release-owed maintenance

## Fixed upstream baseline

- Chimera starting point: `ac0d4e045ddad09df0d7ceb2607de7dde53b0bcf`.
- Pinned `ref`: `c4b35e04870a9caa53f21d10af6fcfde4a6f4c01`, unchanged.
- Ref source: `ref/backend/nyanpasu-core/src/client/reconciler/committed.rs::maintain_service_release`, `apply.rs::release_service` and `startup.rs::maintain`.
- Chimera mapping: `client/reconciler/release.rs` policy, `client/core_lifecycle/workflow.rs::maintain_service_release` execution, and the existing serialized `client/core_lifecycle/mod.rs` actor.

## Ownership and safety boundaries

### 2026-12-29 correction for manual service startup

On Chimera `4907f21e`, starting the daemon from Settings while Local was active led to a stop request about five seconds later. The same cleanup ran at startup with an already running daemon. A ready daemon and a stopped service core establish eligibility only. The user requests automatic cleanup by changing Service Mode from enabled to disabled. Starting the application, refreshing status or starting the daemon while Local is selected must leave it running.

The pinned desktop ref `beddab478`, local checkout `34ca07bce` and fetched `origin/main` at `067498761` track this edge in `nyanpasu-core/src/client/reconciler/{mod,startup}.rs`. Chimera seeds the preference in `actor.rs::pre_start`, observes committed changes at matched completions and gates the existing lease in `actor_state.rs::schedule_service_release`. A cancelled attempt cannot recreate a failed release. Unlike upstream's user-stopped case, Chimera still requires a verified running Local core. Keep this restriction until the stopped state has an equivalent owner proof.

The shared Settings hook follows the upstream `ServiceOperationProvider` in `settings/system/service/_modules/service-operation-context.tsx` at `067498761`. Each action sends one service mutation. The backend owns any required handoff. Both windows retain their existing controls and error prompts. The runtime reference was fetched at `975947a`. The installed service and local protocol stay on the compatible 1.13.0 line.

At the same desktop revision, `nyanpasu-rpc/src/forward.rs::service_status` publishes a summary alongside the full service status. Chimera's existing `setup/local_rpc.rs::observe_service` retains the full RPC event and broadcasts only the summary through the new typed Tauri `ServiceStatusSummaryChangedEvent`. The shared `MutationProvider` follows `frontend/query/src/provider/mutation-provider.tsx`. Both Chimera windows derive the summary and ownership checks from one query, so the listener cancels stale reads and refreshes that query on subscription and on change. The 15-second poll still covers missed events.

This L2 fix adds one desktop event. No command, configuration format, service protocol, agent API or submodule pin changes. The maintainer authorized Windows service operations on the development host and handled elevation. Installation, uninstallation, service upgrades and TUN were out of scope. Revert the reconciler and Settings commits together to roll back.

### Release prerequisites

A Service daemon is eligible for independent release only after the current **Local** Core has been verified against its exact accepted runtime receipt, target and selected instance, Service Mode is not preferred, and fresh Service evidence shows a **running daemon with a stopped Core owned by this installation**.

The maintenance workflow acquires the existing nonblocking Service transition lease, checks ownership evidence again while holding it, stops the daemon, confirms that it stopped, and re-probes to require an `Absent` daemon status. It also checks that the Local Core instance, run type and state-change timestamp did not change across the stop. The local runtime is not stopped, restarted or given a new Core config as part of cleanup.

The workflow refuses to stop a foreign Service, an unreadable Service, a still-running Service Core, a quarantined stopped Core, or an unproven Local Core. Running Service Core retirement remains the separate existing S2 owner-handoff flow, which uses conditional Core owner tokens rather than this daemon-only cleanup.

The Service endpoint automatic-recovery policy is suppressed when intentional release begins, as it is for an explicit StopService command. A failed stop is a maintenance debt, not a reason to roll back the committed source or invalidate a separately verified Local runtime.

## Debt and retry semantics

A dedicated `ServiceReleaseDebt` tracks `owed`, `in_flight`, and `pending_failure`. After Local convergence, and upon relevant Service observations, the single actor can schedule exactly one background `MaintainServiceRelease` command. It is a distinct CoreLifecycle mailbox operation, with a distinct `ServiceRelease` history trigger and no Core apply.

A failed stop retains the debt and publishes the error under `ReconcilerStatus.maintenance`. Ordinary Service readiness or source notifications cannot hammer the daemon: `pending_failure` latches the failure. An explicit user Retry can clear that latch and schedule another release attempt after the regular latest-source reconciliation. A successful stop clears the debt. Changing the selected preference back to Service or observing a foreign/absent daemon clears a stale debt without stopping anything.

The `ServiceRelease` round's outcome updates maintenance but does not change an independently verified `Converged` conclusion, nor does it advance observed source versions. No automatic unbounded retry timer or second runtime actor is introduced.

## Tests and acceptance

- Pure policy tests prove owned/stopped eligibility, foreign/running/unreadable exclusion, no duplicate in-flight attempt, failure latch, explicit retry and cancellation of stale debt.
- Actor tests verify release after switching back to Local. A failed stop leaves the daemon running with a recorded error until explicit Retry succeeds. After release, a manual start survives new readiness notifications and reconciliation.
- A separate Actor test verifies an unowned Service daemon remains running and receives zero stop attempts.
- Run `cargo test --locked -p chimera -p chimera-core --features chimera/verge-dev,chimera/deadlock-detection --lib` in `backend/`. The Windows run passed 1,937 tests with five ignored. Binding generation and freshness were checked separately.
- Run `pnpm test:frontend frontend/chimera/tests/system-service.browser.test.tsx frontend/chimera/tests/core-service-status.test.ts frontend/interface/tests/service-view.test.ts frontend/interface/tests/service-status.test.ts frontend/interface/tests/core-mutation.test.ts frontend/interface/tests/native-proxy-view.test.ts frontend/chimera/tests/providers-detail.browser.test.tsx`. All 180 tests passed. Chromium fixtures verify both windows issue one command per action, respond to a status event and retain the manual installation prompt on denial.

### Windows desktop evidence

On the authorized physical host, visible Settings controls in the development app exercised manual start and stop, refresh, details and the transition from Local to Service and back. Windows service state and the parent process of the listening core confirmed the handoff. A fresh Local launch preserved the running daemon. These were native UI clicks, separate from the mocked browser tests. The main window was exercised before the final event wiring. On the final build, Legacy showed the stopped state without a manual refresh within 5.5 seconds of the first Windows stopped observation. This is an upper bound between samples. A subsequent manual start stayed running.

The first launcher resolved to the installed client and changed the system proxy for about 75 seconds. The original settings were restored before exercising the development build. The independent proxy process stayed running. After testing, the Windows service was running with its core stopped, Service Mode was off, the four proxy settings matched the baseline and both development configuration files matched their original hashes. The test processes were terminated explicitly. Graceful tray exit and real elevation denial were not tested.

## Known remaining work

The upstream independent RuntimeReconciler actor, its complete `plan(Facts)` round loop, intermediate Core ownership transitions, a persistent Service release queue and filesystem promotion recovery before an accepted RuntimeProduct exists are outside this change. A failed release still requires explicit Retry. Real macOS and Linux service integration and the full desktop WebDriver suite remain unverified.
