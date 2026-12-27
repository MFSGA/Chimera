# Chimera Tauri E2E

E2E testing is Chimera's main extension to the reference implementation. The project preserves both the main UI and the legacy UI, and adds agent capability on the shared business layer. Follow [AGENTS.md](../AGENTS.md) and the [alignment guide](../docs/ref-alignment-guide.md) when changing that layer.

This package uses WebdriverIO with an embedded WebDriver in the real Tauri application. It contains desktop, runtime, profile, settings, agent, network, and upgrade scenarios, plus supporting unit tests. Test suites prove the behavior they assert; they do not by themselves prove source or directory alignment with ref.

## Commands

Run from the repository root after installing dependencies and preparing required sidecars/resources:

```powershell
pnpm --filter @chimera/tauri-e2e test:unit
pnpm --filter @chimera/tauri-e2e typecheck
pnpm e2e:tauri:build
pnpm --filter @chimera/tauri-e2e test:smoke
```

`pnpm e2e:tauri` builds the application and runs the default smoke suite. `pnpm e2e:tauri:test` runs smoke against an existing binary. Neither command automatically runs unit tests or all desktop suites. Rebuild after relevant source changes.

| Command in `@chimera/tauri-e2e`              | Current selection                                                                                                                                                    |
| -------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `test`, `test:desktop`, `test:smoke`         | Smoke scenarios, including legacy proxy localization                                                                                                                 |
| `test:critical`                              | Smoke + runtime + profiles, then isolated subscription onboarding                                                                                                    |
| `test:runtime`, `test:settings`, `test:main` | The named group in `spec-suites.ts`                                                                                                                                  |
| `test:profiles`                              | Profile scenarios, then subscription onboarding in a separate app session                                                                                            |
| `test:subscription-onboarding`               | Legacy subscription onboarding in a fresh app session and runtime directory                                                                                          |
| `test:profile-auto-update`                   | Remote Profile auto-update contract in a dedicated main-first app session                                                                                            |
| `test:agent`                                 | Agent UI/orchestration with the default stale-proxy fixture                                                                                                          |
| `test:network`, `test:lan`                   | Allow LAN; requires the configured external test client                                                                                                              |
| `test:hermetic`                              | Smoke + runtime + profiles + settings + main + agent, then isolated subscription onboarding; excludes network, upgrade, and system                                   |
| `test:all`                                   | All non-system base groups, then isolated subscription onboarding and main-first auto-update suites; includes network prerequisites and the conditional upgrade spec |
| `test:system`                                | **Destructive Windows Service/TUN lifecycle**; dedicated disposable VM, elevated shell, clean service ownership and explicit opt-in required. Never automatic in CI  |
| `test:upgrade:v0.22.3`                       | Dedicated two-phase upgrade runner; requires its old/new binary setup                                                                                                |
| `test:unit`                                  | Explicit list in [package.json](package.json), including dynamic targets, failure evidence, and runtime paths                                                        |

Inspect [spec-suites.ts](spec-suites.ts) for the authoritative membership and [upgrade-v0223-v0230.ts](upgrade-v0223-v0230.ts) for upgrade prerequisites. The Profile auto-update spec is intentionally isolated because it must start with the main window; subscription onboarding is isolated to give its safety precondition a fresh app and config directory. Neither is included in legacy-start aggregate WDIO suites. Package scripts run the isolated subscription suite after the base suite succeeds; they stop on a base-suite failure. CI still runs it after a failed aggregate to help diagnose state leakage. Each WDIO process creates a distinct runtime directory when `CHIMERA_E2E_RUNTIME_DIR` is unset; callers that explicitly set this variable retain control of that directory, so separate runs may share state. The upgrade spec skips when `CHIMERA_E2E_UPGRADE_PHASE` is absent: a normal `test:all` result is not evidence that both upgrade phases ran. The unit command is an explicit list, not discovery of every `.test.ts` file.

## Current CI coverage

[The desktop workflow](../.github/workflows/e2e.yaml) currently runs on Windows: every pull request to a configured branch selects `hermetic`, then runs `subscription-onboarding` and `profile-auto-update-main` in separate app processes; scheduled runs do the same. Both isolated suites are available as manual `workflow_dispatch` choices. Pushes to configured branches select `smoke` when relevant code paths change. PR runs include all hermetic groups so changes outside the former `critical` selection receive desktop coverage; this adds roughly nine minutes compared with the former PR selection, plus the isolated regressions. The workflow also runs the controller-port fallback regression and registered harness unit tests. Network, the dedicated upgrade runner, and the destructive Windows `system` suite are not automatically exercised.

Check the workflow and suite membership when adding tests. Register new desktop specs and provide executable unit-test entries; report which assertions actually ran. Build, typecheck, skipped tests, and unselected suites are not test passes.

## Windows Service/TUN system lifecycle (manual only)

This is an **optional host-mutating integration test**, not a desktop UI interaction test and **not** a default CI or `test:all` target. It installs and restarts a system Service, changes the test app's TUN/Service settings, and checks Windows routes. Use only an isolated, disposable Windows VM you control, with no existing Chimera Service or TUN usage. Elevated permissions and the explicit opt-ins below are necessary but **do not prove VM isolation**; the operator is responsible for that prerequisite. Never run it on a daily-use host or shared hosted CI runner.

Build the matching E2E app and matching `chimera-service.exe` for the VM. Set `CHIMERA_E2E_SERVICE_BINARY` to the Service executable if it is not alongside the E2E app, and ensure the system-test runtime/config is isolated. In an elevated PowerShell session on that VM:

```powershell
$env:CHIMERA_E2E_SYSTEM_LIFECYCLE = '1'
$env:CHIMERA_E2E_DEDICATED_VM = '1'
pnpm --filter @chimera/tauri-e2e test:system
```

The WDIO configuration rejects the suite _before launching the test application_ unless opt-in, dedicated-VM acknowledgment, Windows elevation, a readable current Service executable and a not-installed Service are all confirmed. The spec also refuses to overwrite pre-enabled TUN/Service settings. Any failed or interrupted host-level cleanup must be resolved in that VM before reusing it. The ordinary `test:unit` command tests the fail-closed preflight logic without installing Service or changing network settings. Real Service/TUN behavior remains **unverified** until this dedicated VM suite is actually executed and its result recorded.

## Native Windows tray Quit (manual isolated desktop)

Run on a disposable Windows VM with an unlocked interactive Explorer desktop, no other Chimera instance or installed Chimera Service/TUN use, and a freshly rebuilt E2E binary. The dedicated runner is separate from WebdriverIO because Quit intentionally destroys the application and its WebDriver session.

```powershell
pnpm e2e:tauri:build
$env:CHIMERA_E2E_DEDICATED_VM = '1'
$env:CHIMERA_E2E_TRAY_QUIT = '1'
pnpm --filter @chimera/tauri-e2e test:tray-quit
```

The runner launches the actual E2E binary with fresh config/data directories. Its PID-specific native tooltip identifies the tray icon; Windows UI Automation finds the icon (including the overflow menu), right-clicks it, and clicks the Quit menu item owned by that process. It requires a normal exit within 30 seconds after the click, no remaining Chimera application process, and the original Windows proxy snapshot before harness cleanup. On failure it retains the app log and restores the proxy snapshot as a safety measure, not as a passing assertion. This is not a WebView IPC shortcut. It is not automatically run in CI: an interactive Explorer desktop is required. The current test does not enable proxy/TUN or install Service, nor prove shutdown of every sidecar or persistence after relaunch.

## Runtime and isolation

- The E2E build uses `backend/target/e2e` and the Cargo `e2e` feature. The embedded WebDriver is feature-gated; the normal release build should not include that test interface.
- The default binary is `backend/target/e2e/debug/chimera.exe` on Windows, or `chimera` elsewhere. `CHIMERA_E2E_BINARY` overrides it. The default embedded port is `4446`, configurable with `CHIMERA_E2E_WEBDRIVER_PORT`.
- The harness initially connects to the `legacy` window, except `profile-auto-update-main`, which starts in the `main` window. Main-window specs open and switch to the main window. Both UIs remain supported; shared changes need checks for affected flows in both.
- Each top-level spec starts and ends with the harness closing temporary non-app windows, focusing its configured initial window, and restoring that window's entry URL. Main specs use the shared main-window helper to reuse a rendered singleton, recover a stale blank main window when necessary, and enter their target route through SPA navigation. Persistent application/config state must still be restored explicitly by the owning test.
- Each normal run passes isolated config/data paths to the application. Windows uses a unique subdirectory of `tauri-e2e/.tmp/runtime`. macOS and Linux use a private, short temporary directory under `/tmp` so deep checkouts do not exceed the controller socket path limit. Only the launcher cleans up its own temporary directory. An interrupted run can leave a directory behind. Before launch, the harness seeds `enable_auto_check_update: false` into the E2E-only legacy configuration, which the normal migration loads into typed application state. This prevents public update notifications from obscuring UI controls in unrelated tests; installed/release builds still default to automatic update checks. Upgrade phases retain their original fixtures, and pre-existing typed state in an explicitly reused runtime is not overwritten. An explicit `CHIMERA_E2E_RUNTIME_DIR` is retained by the harness for callers such as the upgrade runner and can make separate processes share state.
- The application still runs production service/core/system-proxy initialization paths. Isolated files do not isolate host networking. Use a dedicated runner or VM for host-affecting tests and remain within the authorized scope.
- On Windows, the harness captures host proxy settings and attempts to restore them in `onComplete`, unless explicitly disabled. A forced termination can prevent cleanup. Process cleanup currently matches the E2E binary directory, not a per-run PID set; do not run independent sessions sharing that directory concurrently.
- Non-Windows host proxy restoration and process cleanup are not implemented by `process-cleanup.ts`. Do not infer cross-platform isolation or verification from the available binary-path branches.

## Agent evidence boundary

Selecting `agent`, `hermetic`, or `all` defaults to the `stale-proxy` agent fixture. In that fixture, the backend returns deterministic snapshots, bypasses the native confirmation dialog, and marks the simulated proxy as repaired rather than changing the real proxy.

These tests exercise the real desktop UI and parts of proposal orchestration. They do not prove native authorization, real host repair, rollback, or recovery. Add and report real-state tests separately when changing those behaviors; keep deterministic UI coverage.

## Artifacts and further details

The Windows job summary lists the primary suite, isolated runs, controller fallback and upload separately. A failed worker can add a registered spec filename. A setup failure can leave that list empty. Check the first failed step and its diagnostics. A `wait-` capture precedes error propagation, a `before-cleanup` capture precedes test cleanup, and `hook-` or `after-test` captures may show a later page.

`CHIMERA_E2E_ARTIFACT_DIR` enables harness failure screenshots, page source, and error files. Some specs also write local evidence under `.tmp`. Artifacts can contain application content and are not automatically redacted; use synthetic data and review evidence before sharing. Keep private configurations, credentials, subscription URLs, and raw logs out of commits.

See the [E2E architecture notes](../docs/tauri-e2e-minimal-architecture.md) for the implementation map and remaining coverage boundaries.
