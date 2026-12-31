## [0.32.0] - 2026-12-31 04:47:05

### ✅ Testing

- **desktop:** Verify all six service operations through the shared client by @MFSGA

- **desktop:** Isolate legacy configuration and child fixtures by @MFSGA

- **integrations:** Align browser coverage with upstream by @MFSGA

- **reconciler:** Remove obsolete startup timeout scenario by @MFSGA

### ✨ Features

- **core:** Port shared configuration backups and storage relocation by @MFSGA

- **core:** Align storage paths, usage and backup catalog with upstream by @MFSGA

- **core:** Share version reads and align update decisions with upstream by @MFSGA

- **core:** Persist explicit run intent and restore it on startup by @MFSGA

- **desktop:** Enable isolated Boa, unify runtime builds and adapt metric streams by @MFSGA

- **desktop:** Align startup reporters, migrations and script storage with ref by @MFSGA

- **desktop:** Run pending storage relocation before opening stores by @MFSGA

- **desktop:** Bind window and lifecycle commands to shared RPC by @MFSGA

- **desktop:** Route native dialogs and clipboard through shared RPC by @MFSGA

- **dns:** Edit saved DNS and hosts in a dedicated window by @MFSGA

- **logging:** Align rotation, reload and limit controls with ref by @MFSGA

- **logs:** Align core log storage controls and archive timestamps with ref by @MFSGA

- **logs:** Share archive export between native save and HTTP download by @MFSGA

- **profiles:** Align desktop file reveal and editor selection with ref by @MFSGA

- **tray:** Follow the system bar appearance for the normal icon by @MFSGA

- **tray:** Align click actions, state and icon sizing with ref by @MFSGA

### 🐛 Bug Fixes

- **desktop:** Drain owners after fatal panics by @MFSGA

- **desktop:** Handle confirmed Windows session endings by @MFSGA

- **desktop:** Align startup diagnostics and WebView2 recovery with ref by @MFSGA

- **desktop:** Resolve startup roots and migrate before logging and defaults by @MFSGA

- **desktop:** Coordinate restart and instance handoff before Tauri setup by @MFSGA

- **jobs:** Guard recoverable blocking handlers on their worker by @MFSGA

- **migration:** Omit generated runtime candidates from config backups by @MFSGA

- **profiles:** Settle tracked downloads across panic and shutdown by @MFSGA

- **profiles:** Reconcile external mirrors on producer startup by @MFSGA

### 📚 Documentation

- **lessons:** Record isolated fatal exit regressions by @MFSGA

- **lessons:** Record recoverable workers and isolated desktop tests by @MFSGA

- **lessons:** Record desktop handoff and shortcut failures by @MFSGA

- **storage:** Clarify startup integration and relocation fixture branding by @MFSGA

### 🔨 Refactor

- **core:** Require the service actor and share service management across clients by @MFSGA

- **core:** Align shared client settings and updates with upstream by @MFSGA

- **core:** Share job startup and profile sync reads by @MFSGA

- **desktop:** Use native RPC for CLI and log actions by @MFSGA

- **desktop:** Route file and profile openers through native RPC by @MFSGA

- **desktop:** Align CLI adapter and system commands with ref by @MFSGA

- **desktop:** Align window presentation and session geometry with ref by @MFSGA

- **desktop:** Align startup and tray proxy selection with ref by @MFSGA

- **desktop:** Track hotkeys through shutdown and handoff by @MFSGA

- **desktop:** Route pending links to the selected window by @MFSGA

- **desktop:** Track connection streams from the shared client by @MFSGA

- **effects:** Align desktop dispatch and core log levels with ref by @MFSGA

- **logs:** Align shared log sessions and event reporting with ref by @MFSGA

- **rpc:** Route desktop icons through the shared registry by @MFSGA

- **rpc:** Forward desktop events through the shared bus by @MFSGA

- **rpc:** Register desktop transports after setup by @MFSGA

- **startup:** Align bundle setup and desktop builder ordering by @MFSGA

- **startup:** Separate the RPC transport from Specta schema export by @MFSGA

- **startup:** Align migration output, logging and profile initialization by @MFSGA

- **startup:** Align profiling and deep link delivery with upstream by @MFSGA

- **startup:** Share runtime owners and preserve resolved paths by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.31.0...v0.32.0

## [0.31.0] - 2026-12-29 13:11:08

### ✅ Testing

- **ci:** Retain Rust binding checks for Prettier upgrades by @MFSGA

- **config:** Account for remote access as a dedicated settings command by @MFSGA

- **e2e:** Verify the reloaded editor and selected file root by @MFSGA

- **e2e:** Verify active controls and applied state across desktop transitions by @MFSGA

- **frontend:** Align Vitest and Chromium suites with the pinned reference by @MFSGA

- **profiles:** Resolve visible import controls before pointer actions by @MFSGA in [#643](https://github.com/MFSGA/Chimera/pull/643)

- **rpc:** Include remote access and TLS reset in privacy projections by @MFSGA

- **settings:** Verify desktop navigation groups and new settings pages by @MFSGA

- **updater:** Reacquire the auto-check switch and verify reloads by @MFSGA

- **webui:** Restore built browser coverage from 1221latest by @MFSGA

### ✨ Features

- **activity:** Retain session history with separate desktop and summary views by @MFSGA

- **cli:** Inspect agent skills and safely refresh managed installations by @MFSGA

- **cli:** Add capability-aware socket client and isolate verge-dev discovery by @MFSGA

- **desktop:** Wire persisted RPC settings and bundle native CLI installation by @MFSGA

- **desktop:** Opt in to same-user RPC and forward desktop events until shutdown by @MFSGA

- **interface:** Share RPC transport and capability-aware browser hooks by @MFSGA

- **ipc:** Authorize desktop CLI integration and expose core skill summaries by @MFSGA

- **providers:** Align responsive cards and desktop inspection themes by @MFSGA

- **providers:** Show provider nodes, delay history and subscription details by @MFSGA

- **providers:** Inspect and search rule sets from the active runtime by @MFSGA

- **rpc:** Integrate authenticated remote access, TLS, grants and session management by @MFSGA

- **rpc:** Port same-user socket dispatch and event subscriptions by @MFSGA

- **settings:** Add CLI and agent integrations with a read-only WebUI guide by @MFSGA

- **webui:** Integrate authenticated browser pages and remote access settings by @MFSGA

### 🐛 Bug Fixes

- **ci:** Verify nightly updater versions and gate optional mirrors by @MFSGA

- **ci:** Isolate frozen Deno tests from pnpm dependency updates by @MFSGA

- **ci:** Mount CLI skills, verify bundle inputs and isolate PR closure by @MFSGA

- **core:** Complete icon cache writes before returning by @MFSGA

- **credits:** Attribute reviewed Lix binaries and caniuse-lite data by @MFSGA

- **credits:** Account for the bundled Chimera CLI sidecar by @MFSGA

- **deps:** Resolve the pinned YAML fork against its Specta branch by @MFSGA

- **deps:** Satisfy the CSS parser peers required by lint updates by @MFSGA

- **e2e:** Isolate provider cleanup from layout and locale checks by @MFSGA

- **e2e:** Verify dashboard document replacement before reading restored state by @MFSGA

- **e2e:** Wait for the traffic sidebar to settle before pointer actions by @MFSGA

- **e2e:** Dismiss layout popups before testing tooltip hover by @MFSGA

- **e2e:** Isolate main layout window size and preserve the cached language by @MFSGA

- **e2e:** Recheck live controls and preserve evidence before cleanup by @MFSGA

- **editor:** Wrap footer actions together at narrow widths as in upstream by @MFSGA

- **frontend:** Keep subscription and provider update failures retryable (#641) by @MFSGA in [#641](https://github.com/MFSGA/Chimera/pull/641)

- **legacy:** Defer log and rule measurements during resize by @MFSGA

- **linux:** Route service elevation through the desktop polkit agent by @MFSGA

- **manifest:** Use published Chimera Client stable and refresh the alpha revision by @MFSGA

- **profiles:** Keep lifecycle task results consistent with committed changes (#642) by @MFSGA in [#642](https://github.com/MFSGA/Chimera/pull/642)

- **profiles:** Isolate the sticky detail header below the side panel by @MFSGA

- **providers:** Wait for profile identity and isolate health checks by @MFSGA

- **router:** Freeze outgoing matches by route ID during transitions by @MFSGA

- **rpc:** Align TLS connection limits, live certificate names and asset negotiation with ref by @MFSGA

- **service:** Release the daemon only when leaving service mode by @MFSGA

- **service:** Wait for mode changes and host handoff before showing fallback by @MFSGA

- **service:** Distinguish confirmed user stops from failed core attempts by @MFSGA

- **service:** Bind Unix updates to the desktop owner and retain the Windows update contract by @MFSGA

- **service:** Require the 1.13 daemon contract and upgrade older running services by @MFSGA

- **settings:** Follow upstream service actions and status events by @MFSGA

- **settings:** Align service status and recovery actions across both interfaces by @MFSGA in [#644](https://github.com/MFSGA/Chimera/pull/644)

- **ui:** Satisfy the lint rule on Windows platform detection by @MFSGA

- **webui:** Keep navigation, log cursors and event refresh dependencies current by @MFSGA

### 📚 Documentation

- **ci:** Document Ubuntu and Windows validation and macOS packaging by @MFSGA

- **ref:** Pin beddab478 and document desktop migration boundaries by @MFSGA

- Record icon readback and service handoff regressions by @MFSGA

### 🔨 Refactor

- **scripts:** Organize generation release and updater modules by reference layout by @MFSGA

### 🧹 Miscellaneous Tasks

- **ui:** Regenerate data slots after desktop and remote settings migration by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.30.1...v0.31.0

## [0.30.1] - 2026-12-24 07:00:49

### ✅ Testing

- **core:** Allocate a free SOCKS port in the sticky binding fixture by @MFSGA

- **dashboard:** Protect unreadable widget settings and verify core artwork by @MFSGA

- **desktop:** Follow current switches, responsive panels and remounted controls by @MFSGA

- **desktop:** Drop obsolete selectors and imports after UI integration by @MFSGA

- **network:** Target fixture connections and verify redacted proxy artwork by @MFSGA

- **profiles:** Await receipt rejection and isolate desktop convergence by @MFSGA

- **profiles:** Await the selected runtime root and preserve rejected revisions by @MFSGA

- **settings:** Exercise visible routes, MIPS controls and updater restoration by @MFSGA

- **traffic:** Cover local and public source address attribution by @MFSGA

### ✨ Features

- **config:** Unify checked mutations and explicit connection interruption by @MFSGA

- **credits:** Generate and display open source license credits by @MFSGA

- **dashboard:** Align widget registry and gallery by @MFSGA

- **desktop:** Align settings, about and shortcut behavior by @MFSGA

- **icons:** Serve cached images through a desktop URI handler by @MFSGA

- **profiles:** Align editor, import and inspector workflows by @MFSGA

- **rpc:** Register configuration commands and runtime observations by @MFSGA

- **rpc:** Define the protocol, command registry and audit boundary by @MFSGA

- **rpc:** Define caller permissions, grants and local wire frames by @MFSGA

- **runtime:** Align service IPC, native storage and logging by @MFSGA

- **runtime:** Align engine tests, DNS and startup recovery by @MFSGA

- **scripts:** Preserve Lua map order and Clash RS network settings by @MFSGA

- **settings:** Align DNS, core and network control settings by @MFSGA

- **theme:** Add HCT picker and custom stylesheet management by @MFSGA

- **tray:** Integrate webview tray and transparent proxy shortcuts by @MFSGA

- **tray:** Port native menu rendering and window placement by @MFSGA

- **tray:** Share icon presentation and widget preferences by @MFSGA

- **ui:** Align header shortcuts and desktop diagnostics by @MFSGA

- **ui:** Align profile navigation and verify reference controls by @MFSGA

- **ui:** Align connection filters, logs and profile inspection by @MFSGA

- **updater:** Expose native update workflow and release notes by @MFSGA

- **widget:** Integrate native statistic widget and presentation controls by @MFSGA

### 🐛 Bug Fixes

- **core:** Use ordinary comments for interrupt_mode on nightly 2026-12-23 by @MFSGA

- **desktop:** Gate widget controls on readable settings and apply theme previews immediately by @MFSGA

- **desktop:** Invalidate proxy snapshots and refresh diagnostics after reconciliation by @MFSGA

- **e2e:** Support Monaco input and check both YAML views on repeated reopen by @MFSGA

- **e2e:** Deliver pointerleave to exited ancestors and verify tooltip dismissal by @MFSGA

- **e2e:** Tolerate reset probes on the reserved controller port by @MFSGA

- **nix:** Provide fontconfig to the Linux desktop runtime by @MFSGA

- **prepare:** Renew expired GitHub asset redirects on retry by @MFSGA

- **profiles:** Return original config and transform text to the editor by @MFSGA

- **rpc:** Match profile failure payloads and report the desktop version by @MFSGA

- **runtime:** Prove unchanged Core state after terminal failure by @MFSGA

- **runtime:** Report rejected candidate transforms to the editor without applying them by @MFSGA

- **ui:** Align checkbox, lazy image and controller tests by @MFSGA

### 📚 Documentation

- Record desktop regression evidence and manifest recovery by @MFSGA

### 🔨 Refactor

- **config:** Share source transactions and startup convergence in Core by @MFSGA

- **core:** Move native client operations behind a typed facade by @MFSGA

- **core:** Share derive helpers and network adapters by @MFSGA

- **runtime:** Align reference reconcile request and admission baseline by @MFSGA

- **runtime:** Align reference round identity and prepared apply execution by @MFSGA

- **runtime:** Share reference Core error conversion by @MFSGA

- **runtime:** Consolidate frozen inputs and desktop forwarding by @MFSGA

- **runtime:** Sync reference service runtime crate split by @MFSGA

- **runtime:** Assemble shared production reconciler and runtime owner by @MFSGA

- **runtime:** Preserve typed apply outcomes and confirmed snapshots by @MFSGA

- **runtime:** Move actor admission and workflow ownership into Core by @MFSGA

- **runtime:** Centralize startup, service fallback and shutdown by @MFSGA

- **ui:** Align navigation, shared controls and tasks by @MFSGA

### 🧹 Miscellaneous Tasks

- **runtime:** Pin released Chimera Service v1.13.0 by @MFSGA

- Normalize widget assets and license line endings by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.30.0...v0.30.1

## [0.30.0] - 2026-12-22 18:45:54

### ✅ Testing

- **build:** Prepare to use node to scripts by @MFSGA

### ✨ Features

- **configuration:** Share source receipts and convergence diagnostics by @MFSGA

- **desktop:** Align setup, devtools and single-instance lifecycle by @MFSGA

### 🐛 Bug Fixes

- **desktop:** Use Skia CPU rendering in Linux Tauri development by @MFSGA

- **frontend:** Revalidate Vite modules and make React Scan opt-in on Linux by @MFSGA

- **manifest:** Update Chimera Client Alpha for IPC WebSocket support by @MFSGA

### 📚 Documentation

- Record Linux WebKit crashes and Alpha IPC diagnostics by @MFSGA

### 🔨 Refactor

- **core:** Consolidate proxy graph and controller execution by @MFSGA

- **runtime:** Share committed convergence and round settlement by @MFSGA

- **runtime:** Unify prepared builds and candidate admission by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.29.1...v0.30.0

## [0.29.1] - 2026-11-24 16:31:12

### ✅ Testing

- **e2e:** Cover native Windows tray quit lifecycle by @MFSGA

- **runtime:** Align committed-source fixtures with ref S4 admission by @MFSGA

### ✨ Features

- **core:** Align profile import and runtime recovery across lifecycle triggers by @MFSGA

- **logs:** Align app and service file log viewers with ref by @MFSGA

### 🐛 Bug Fixes

- **ci:** Align daily manifest publication with ref by @MFSGA

- **config:** Redact controller credentials before generic keys by @MFSGA

- **editor:** Correct diff editor model lifecycle by @MFSGA

- **editor:** Restore Monaco YAML worker compatibility by @MFSGA

- **proxy:** Preserve shutdown error for cancelled reconciliation by @MFSGA

- **runtime:** Share root shutdown cancellation token by @MFSGA

- **runtime:** Enforce checked source and proven S2/S3 ownership by @MFSGA

- **storage:** Align KV read recovery with ref by @MFSGA

### 🔨 Refactor

- **build:** Align scripts and supported platforms with ref by @MFSGA

- **config:** Settle checked application and clash writes in shared owners by @MFSGA

- **core:** Move application clash and profile source owners into shared core by @MFSGA

- **core:** Share session ownership and adopt ref frontend reporting by @MFSGA

- **core:** Migrate ref runtime owners and persistent observers by @MFSGA

- **diagnose:** Adopt ref diagnostics and shared owner support by @MFSGA

- **effects:** Share effect ownership and connect ref mutation coordinator by @MFSGA

- **exit:** Align owner shutdown lifecycle with ref by @MFSGA

- **runtime:** Consolidate startup convergence and lifecycle ownership in shared core by @MFSGA

- **runtime:** Share startup retry state and retire legacy recovery replay by @MFSGA

- **runtime:** Retire legacy profile admission and share round settlement by @MFSGA

- **runtime:** Share candidate checking and reconciler admission state by @MFSGA

- **runtime:** Share service recovery and conditional owner retirement by @MFSGA

- **runtime:** Share ownership evidence and startup receipt proofs by @MFSGA

- **runtime:** Share checked apply execution and connection effects by @MFSGA

- **runtime:** Share reconciler preparation and settlement with core by @MFSGA

- **runtime:** Converge S4 admission, application and attempt settlement by @MFSGA

- **streams:** Adopt native observers, persistent logs and frontend contracts by @MFSGA

### 🧹 Miscellaneous Tasks

- **ref:** Pin upstream convergence and storage baseline by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.29.0...v0.29.1

## [0.29.0] - 2026-11-23 08:15:23

### ✨ Features

- **connections:** Port floating dock and virtualized connection rows by @MFSGA

- **network:** Port opt-in network automation and private policy ownership by @MFSGA

- **network:** Add direct egress probes and traffic dashboard sources by @MFSGA

- **providers:** Port native provider details and task failures by @MFSGA

- **proxies:** Align profile-scoped group layouts and runtime builders by @MFSGA

- **settings:** Align DNS editor and capability-driven TUN controls by @MFSGA

- **settings:** Align reference settings navigation and prepared runtime ports by @MFSGA

- **traffic:** Align ref local egress attribution with committed source gates by @MFSGA

- **tun:** Expose MIPS stack and controller with core capability matrix by @MFSGA

- **ui:** Align dashboard v2 layout and migration error handling by @MFSGA

- **ui:** Align connection history and dashboard control surfaces by @MFSGA

- **ui:** Align Providers view and subscription accounting by @MFSGA

- **ui:** Align native Proxies and Rules dashboard sections by @MFSGA

### 🐛 Bug Fixes

- **ci:** Remove required commit signature checks by @MFSGA

- **runtime:** Diagnose Profile activation and coalesce Service readiness by @MFSGA

- **runtime:** Bound source retries and provider operations during startup by @MFSGA

- **runtime:** Recover retained source through Service readiness changes by @MFSGA

- **startup:** Fence deferred source recovery by outcome by @MFSGA

### 🔨 Refactor

- **contracts:** Retain typed Core, Profile and proxy mutation outcomes by @MFSGA

- **core:** Route live APIs and UI through fenced actor state by @MFSGA

- **core:** Adopt CoreActor and ServiceActor lifecycle ownership by @MFSGA

- **migration:** Isolate desktop migration and persist dashboard editing by @MFSGA

- **os:** Consolidate system integration and Core installation ports by @MFSGA

- **owners:** Port crash reporting and drain Core and Service tasks by @MFSGA

- **profiles:** Preserve typed precommit gates and dashboard previews by @MFSGA

- **profiles:** Share network fetch and materialization ports by @MFSGA

- **reconciler:** Enforce checked candidate and source-generation fences by @MFSGA

- **reconciler:** Admit checked Profile candidates through one owner by @MFSGA

- **runtime:** Require Core-owned CandidateCheck in production by @MFSGA

- **runtime:** Unify frozen Profile content with shared Core builder by @MFSGA

- **runtime:** Align stored snapshots and unified config ownership by @MFSGA

- **runtime:** Share prepared Core apply across hosts and Profile TCC by @MFSGA

- **runtime:** Reuse checked source gates and settle Core side effects by @MFSGA

- **runtime:** Implement verified S2-S4 convergence and host handoff by @MFSGA

- **runtime:** Commit sources before Core apply and protect proxy metadata by @MFSGA

- **service:** Reconcile Service readiness and Core host ownership by @MFSGA

- **startup:** Centralize workflow orchestration and recovery by @MFSGA

- **startup:** Align platform setup and failure recovery with ref by @MFSGA

- **state:** Version sources and fence runtime content snapshots by @MFSGA

- **storage:** Migrate reference persistence and shared storage owners by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.28.3...v0.29.0

## [0.28.3] - 2026-11-14 01:39:16

### ✅ Testing

- **e2e:** Use physical pointer helper for inspect tabs by @MFSGA

- **e2e:** Assert visible inspect output directly by @MFSGA

- **e2e:** Stabilize profiles navigation contracts by @MFSGA

- **e2e:** Emulate visible pointer interactions in desktop driver by @MFSGA

- **e2e:** Stabilize tooltip hover and nested ScrollArea wheel by @MFSGA

- **updater:** Cover settings, lifecycle recovery and migration record by @MFSGA

### ✨ Features

- **network:** Integrate Linux transparent proxy and diagnostics by @MFSGA

- **profiles:** Align transform chain editor with ref by @MFSGA

- **profiles:** Provide inspect viewer and runtime graph primitives by @MFSGA

- **runtime:** Migrate upstream include-all expansion by @MFSGA

- **runtime:** Inspect effective and applied runtime snapshots by @MFSGA

- **runtime:** Integrate configuration ownership and TUN auto-route by @MFSGA

- **settings:** Refine transparent proxy interface controls by @MFSGA

- **ui:** Expose include-all toggle and review compatibility by @MFSGA

- **ui:** Align log, settings and grouped profile navigation by @MFSGA

- **updater:** Share main and legacy UI update experience by @MFSGA

- **updater:** Integrate Tauri backend, typed IPC and client lifecycle by @MFSGA

- **updater:** Align shared app update client and preferences by @MFSGA

### 🐛 Bug Fixes

- **ci:** Pin Ubuntu runner and retry apt downloads by @MFSGA

- **core:** Avoid restarting inactive cores during binary updates by @MFSGA

- **e2e:** Preserve executable install dir with isolated roots by @MFSGA

- **i18n:** Fall back to base locale on first launch by @MFSGA

- **legacy:** Preserve include-all setting across runtime bridges by @MFSGA

- **nixos:** Restore compatible NixOS development environment by @MFSGA

- **profiles:** Load runtime configuration diff on demand by @MFSGA

- **startup:** Repair app startup and sparse config patches by @MFSGA

- **startup:** Defer secondary-instance window activation by @MFSGA

- **tests:** Changed for ci by @MFSGA

- **ui:** Preserve DropdownMenu content slot attributes by @MFSGA

- **window:** Persist geometry through session state actor by @MFSGA

### 🔨 Refactor

- **check:** Rectify the check workflow by @MFSGA

- **check:** Replace Deno with Node by @MFSGA

- **ci:** Migrate release utilities to Node by @MFSGA

- **ref:** Align utility initialization modules by @MFSGA

- **runtime:** Expose legacy include-all as distinct inspect step by @MFSGA

- **runtime:** Declare post-builtin defaults in ownership plan by @MFSGA

- **runtime:** Inspect final core filtering and defaults by @MFSGA

- **runtime:** Expose guard and TUN ownership stages by @MFSGA

- **runtime:** Extract compatible field ownership plan by @MFSGA

- **ui:** Align modal lifecycle and settings lists by @MFSGA

- **window:** Align lifecycle and harden startup by @MFSGA

### 🧹 Miscellaneous Tasks

- **deps:** Update frontend toolchain and UI packages by @MFSGA

- **runtime:** Pin compatible Service v1.11.2 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.28.2...v0.28.3

## [0.28.2] - 2026-11-11 08:25:22

### ✅ Testing

- **core:** Verify bound rules and version controller reads by @MFSGA

- **e2e:** Resolve profile menu labels from active locale by @MFSGA

- **ui:** Cover ScrollArea DOM behavior against reference by @MFSGA

### ✨ Features

- **paths:** Introduce ref-aligned path resolver by @MFSGA

- **proxies:** Expose bound provider healthcheck through IPC by @MFSGA

- **query:** Expose provider healthcheck and reconcile uncertain cache by @MFSGA

- **updater:** Add typed release metadata and update sources by @MFSGA

### 🐛 Bug Fixes

- **hotkey:** Resolve pending dispatches on app exit by @MFSGA

- **i18n:** Use the correct languagse setting order by @MFSGA

- **profiles:** Canonicalize external mirror watcher path by @MFSGA

- **proxies:** Fence owner cancellation after connection effects by @MFSGA

- **proxies:** Fence provider mutations after owner shutdown by @MFSGA

- **proxies:** Fence route effects on owner shutdown by @MFSGA

- **proxies:** Fence snapshot publication during shutdown by @MFSGA

- **proxies:** Coalesce legacy reads and fence late successful snapshots by @MFSGA

- **proxies:** Reconcile provider mutations with source snapshot by @MFSGA

- **proxies:** Fence stale cache after failed controller reread by @MFSGA

- **proxies:** Reread rejected selections from source controller by @MFSGA

- **service:** Avoid stale monitor exit IPC publication by @MFSGA

- **service:** Revoke stale health observations by generation by @MFSGA

- **service:** Serialize health monitor admission and stop signaling by @MFSGA

- **updater:** Keep exit gate unclean after failed core shutdown by @MFSGA

### 💅 Styling

- **toolchain:** Align TOML formatting with ref by @MFSGA

### 📚 Documentation

- **ref:** Record provider shutdown fencing coverage by @MFSGA

- **ref:** Record proxy shutdown route fencing by @MFSGA

- **ref:** Record shutdown snapshot fence and verification by @MFSGA

- **ref:** Update proxy actor verification counts by @MFSGA

- **ref:** Record core-owned proxy actor migration by @MFSGA

- **ref:** Record verified proxy read and stream epoch slices by @MFSGA

- **ref:** Record provider healthcheck parity and verification by @MFSGA

- **ref:** Record ServiceActor settlement verification matrix by @MFSGA

- **ui:** Preserve Tooltip alignment decision by @MFSGA

- Clarify Chimera ecosystem and preserve local Service by @MFSGA

### 🔨 Refactor

- **hotkey:** Reconcile shortcuts on async main-thread dispatcher by @MFSGA

- **hotkey:** Introduce ref-aligned main-thread executor by @MFSGA

- **proxies:** Move proxy snapshot ownership into core actor by @MFSGA

- **service:** Move status watch publication into core by @MFSGA

- **tauri:** Wire startup paths and bundle metadata by @MFSGA

- **ui:** Align Sparkline with ref compositor model by @MFSGA

- **ui:** Align Tooltip lifecycle and root provider with ref by @MFSGA

- **ui:** Align shared DropdownMenu with ref MenuSurface by @MFSGA

- **ui:** Align TextMarquee WAAPI lifecycle with upstream by @MFSGA

### 🧹 Miscellaneous Tasks

- **nix:** Improve NixOS development shell support by @MFSGA

- **ref:** Advance verified nightly toolchain baseline by @MFSGA

- **ref:** Advance verified upstream router dependencies by @MFSGA

- **ref:** Sync verified upstream manifest main by @MFSGA

- **rust:** Pin nightly toolchain to 2026-11-09 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.28.1...v0.28.2

## [0.28.1] - 2026-11-09 05:25:48

### ✅ Testing

- **e2e:** Handle visible updater prompt in legacy navigation by @MFSGA

### ✨ Features

- **clash-api:** Adopt runtime API and pin reference baseline by @MFSGA

- **proxies:** Test pinned groups with provider-aware bounded delays by @MFSGA

- **proxies:** Sync reference and safely clear fixed group selection by @MFSGA

- **proxies:** Support provider-aware delay tests through typed core IPC by @MFSGA

- **proxies:** Integrate instance-bound native proxy graph and UI by @MFSGA

- **toolchain:** Use nightly by @MFSGA

### 🐛 Bug Fixes

- **ci:** Include Node types in Chimera frontend typecheck by @MFSGA in [#634](https://github.com/MFSGA/Chimera/pull/634)

- **editor:** Solve the closing window issue by @MFSGA

- **prepare:** Back off rolling Alpha asset 404s by @MFSGA

- **setup:** Solve the blocking problem by @MFSGA

### 📚 Documentation

- **ref:** Record Clash streams actor migration by @MFSGA

- **ref:** Record runtime main merge and service control port by @MFSGA

- **ref:** Record core ownership of service watch state by @MFSGA

- **ui:** Record signed UI slices and next ref migration queue by @MFSGA in [#621](https://github.com/MFSGA/Chimera/pull/621)

- **ui:** Snapshot pinned reference migration gaps by @MFSGA

### 🔨 Refactor

- **client:** Own Clash streams through ChimeraClient by @MFSGA

- **core:** Move Clash streams actor into core by @MFSGA

- **core:** Bind Clash streams to revocable API instances by @MFSGA

- **core:** Own ServiceProcessControl and typed host failures by @MFSGA

- **core:** Own ServiceActor status projection and readiness state by @MFSGA

- **core:** Centralize Service compatibility gate and new migration policy by @MFSGA

- **core:** Sync upstream and move Service readiness policy to core by @MFSGA

- **core:** Move Actor V2 endpoint contract and host projections to core by @MFSGA

- **core:** Import upstream runtime intent and controller information by @MFSGA

- **core:** Unify runtime-bound group latency and proxy snapshot publication by @MFSGA

- **core:** Sync reference and classify Clash API failures by @MFSGA

- **core:** Own scoped Clash API clients and connection interruption by @MFSGA

- **core:** Extract Clash DTOs, client projections and connection rates by @MFSGA

- **logs:** Align seven level filters and visible navigation by @MFSGA

- **runtime:** Pin upstream-aligned graceful Service lifecycle by @MFSGA

- **tauri:** Adapt consumers to core Clash streams by @MFSGA

- **ui:** Integrate ScrollArea state and sticky headers by @MFSGA

- **ui:** Integrate Modal layout contract with cumulative tests by @MFSGA in [#628](https://github.com/MFSGA/Chimera/pull/628)

- **ui:** Integrate Slider with cumulative test contract by @MFSGA in [#627](https://github.com/MFSGA/Chimera/pull/627)

- **ui:** Align SearchField and NavigationSidebar with pinned ref by @MFSGA

- **ui:** Align HighlightText, legacy consumers and SSR coverage by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.28.0...v0.28.1

## [0.28.0] - 2026-11-06 03:39:25

### ✅ Testing

- **clash-api:** Give Windows pipe fixtures collision-proof names by @MFSGA

- **e2e:** Require one visible theme option instead of unique menu item by @MFSGA in [#580](https://github.com/MFSGA/Chimera/pull/580)

- **e2e:** Capture theme popup before cleanup on failure by @MFSGA in [#579](https://github.com/MFSGA/Chimera/pull/579)

- **e2e:** Avoid slow WebDriver scroll command before mouse actions by @MFSGA

- **e2e:** Poll language route stability outside WebView timers by @MFSGA in [#578](https://github.com/MFSGA/Chimera/pull/578)

- **e2e:** Use native WebDriver mouse actions for visible controls by @MFSGA

- **e2e:** Expose stage before long-running Windows UI actions by @MFSGA in [#577](https://github.com/MFSGA/Chimera/pull/577)

- **e2e:** Retry theme menu via real keyboard and record stages by @MFSGA

- **e2e:** Choose theme menu items through real pointer input by @MFSGA in [#576](https://github.com/MFSGA/Chimera/pull/576)

- **e2e:** Click only the current visible Profile details link by @MFSGA

- **e2e:** Record pointer hit evidence on detail navigation failure by @MFSGA in [#575](https://github.com/MFSGA/Chimera/pull/575)

- **e2e:** Diagnose Profile detail navigation after real click by @MFSGA in [#574](https://github.com/MFSGA/Chimera/pull/574)

- **e2e:** Click visible Profile folder details through WebDriver by @MFSGA in [#573](https://github.com/MFSGA/Chimera/pull/573)

- **e2e:** Wait for the actual visible Profile folder heading by @MFSGA in [#572](https://github.com/MFSGA/Chimera/pull/572)

- **e2e:** Target visible folder details and preserve failure cause by @MFSGA in [#571](https://github.com/MFSGA/Chimera/pull/571)

- **e2e:** Exercise Profile folder navigation through visible UI by @MFSGA in [#570](https://github.com/MFSGA/Chimera/pull/570)

- **e2e:** Stabilize Windows pointer and settings flows by @MFSGA

- **e2e:** Exercise Profile folders through visible UI by @MFSGA

- **e2e:** Await settled Profile card motion before layout check by @MFSGA

- **e2e:** Measure the actual responsive Profile card grid by @MFSGA

- **e2e:** Capture route and pointer hit evidence on layout failures by @MFSGA

- **i18n:** Handle structured plural messages in locale checks by @MFSGA

- **lua:** Isolate memory guard from instruction timeout by @MFSGA

### ✨ Features

- **api:** Add client compatibility endpoints by @MFSGA

- **api:** Align Clash API with reference behavior by @MFSGA

- **backup:** Create verifiable migration snapshots and safe restore by @MFSGA

- **core:** Route requests through bound API client by @MFSGA

- **core:** Align local host native store lifecycle by @MFSGA

- **dashboard:** Settle layout selection after resize by @MFSGA

- **frontend:** Add reference-aligned constants and hooks by @MFSGA

- **jobs:** Preserve typed journal errors for safe recovery by @MFSGA

- **migration:** Guard revision state and snapshot before applying steps by @MFSGA

- **profiles:** Align folder routes and atomic scoped imports with ref by @MFSGA

- **profiles:** Align folder sections and management UI with ref by @MFSGA

- **profiles:** Align folder layout model actor IPC and query with ref by @MFSGA

- **profiles:** Align card features subscription metrics and content summary with ref by @MFSGA

- **profiles:** Align transform add menu with ref by @MFSGA

- **profiles:** Align detail loading and missing states with ref by @MFSGA

- **startup:** Report typed migration and client setup failures by @MFSGA

- **storage:** Align window-scoped KV state with ref (#548) by @MFSGA

- **system-proxy:** Align shared effects ownership with ref (#539) by @MFSGA

- **traffic:** Align Flow topology with ref Sankey (#533) by @MFSGA

- **tray:** Expose script mode for premium core by @MFSGA

- **ui:** Add date-time field and shared tooltip dependencies by @MFSGA

- **ui:** Port reference navigation, menus and reusable components by @MFSGA

- **ui:** Align glass controls and progress primitives by @MFSGA

### 🐛 Bug Fixes

- **ci:** Align nightly Linux RPM versions and macOS updater paths by @MFSGA

- **config:** Prevent silent reinitialization of unreadable app settings by @MFSGA

- **deps:** Sync backend lock with runtime by @MFSGA

- **e2e:** Isolate auto-update checks and improve transient download retries (#597) by @MFSGA in [#597](https://github.com/MFSGA/Chimera/pull/597)

- **e2e:** Satisfy lint braces in route polling by @MFSGA

- **jobs:** Preserve journal evidence on startup failures by @MFSGA

- **logging:** Filter debug terminal output with the file layer by @MFSGA

- **profiles:** Align remote imports and folder routes by @MFSGA

- **recovery:** Classify IO and redb failures before preserving data by @MFSGA

- **router:** Keep exiting routes out of pointer hit testing by @MFSGA

- **router:** Freeze the outgoing route state like ref by @MFSGA

- **router:** Retain exiting route presence across transitions by @MFSGA

- **runtime:** Retain Lua guard and filtered debug logging by @MFSGA

- **runtime:** Point service submodule to CI fix by @MFSGA

- **runtime:** Align reused pid cleanup with upstream by @MFSGA

- **session:** Share safe state recovery between migration and client by @MFSGA

- **state:** Synchronize committed changes across windows by @MFSGA

- **traffic:** Generate analysis links from visible query state by @MFSGA

- **traffic:** Retain search state across analysis navigation by @MFSGA

- **tray:** Serialize snapshot refreshes by @MFSGA

- **ui:** Stabilize route transitions and traffic navigation by @MFSGA

- **ui:** Isolate nested motion from routed exit barrier by @MFSGA

- **ui:** Release exiting route presence after slide-out by @MFSGA

- **updater:** Build stable release asset URLs by @MFSGA

- **widgets:** Expose dashboard shortcut card headers by @MFSGA

- **window:** Keep WebView2 visibility in sync (#540) by @MFSGA

- **windows:** Gracefully stop managed cores by @MFSGA

### 📚 Documentation

- **api:** Record bound client integration by @MFSGA

- **api:** Document reference alignment and verification by @MFSGA

- **governance:** Require ref-first user E2E and CI visual evidence by @MFSGA

- **governance:** Honor explicit maintainer-directed manual updates by @MFSGA in [#568](https://github.com/MFSGA/Chimera/pull/568)

- **lessons:** Record dependency release-age failure by @MFSGA

- **lessons:** Verify v0.27.1 release fixes by @MFSGA

- **ref:** Record migration safety acceptance and remaining gaps by @MFSGA

### 🔨 Refactor

- **core:** Reuse core manager from runtime submodule by @MFSGA

- **frontend:** Align shared menus and profile module paths with ref by @MFSGA

- **profiles:** Align active card gradient and actions with ref by @MFSGA

- **profiles:** Align card actions and content editor with ref by @MFSGA

- **profiles:** Align transform chain row primitives with ref by @MFSGA

- **profiles:** Extract shared transform chain draft and editor by @MFSGA

- **profiles:** Align transform and used-by detail sections with ref by @MFSGA

- **profiles:** Align subscription option controls with ref by @MFSGA

- **profiles:** Align sync history modules with ref by @MFSGA

- **profiles:** Align deletion and subscription sections with ref by @MFSGA

- **profiles:** Align file detail section with ref by @MFSGA

- **profiles:** Align import and detail header with ref by @MFSGA

- **runtime:** Align service helper wiring with ref by @MFSGA

- **startup:** Separate path discovery from directory creation by @MFSGA

- **startup:** Reuse resolved paths across config logging and setup by @MFSGA

- **ui:** Align shared UI primitives with ref and prepare NixOS by @MFSGA

- **utils:** Reuse utility crate from runtime submodule by @MFSGA

### 🧹 Miscellaneous Tasks

- **deps:** Update dependency knip to v6.44.1 by @renovate-bot in [#558](https://github.com/MFSGA/Chimera/pull/558)

- **deps:** Update rust crate redb to v4.4.0 by @renovate-bot

- **deps:** Merge Knip 6.43 update by @MFSGA

- **deps:** Merge Tauri package alignment by @MFSGA

- **deps:** Align collection UI libraries with ref by @MFSGA

- **deps:** Refresh frontend dependency set (#549) by @MFSGA

- **deps:** Update tanstack-router monorepo (#535) by @MFSGA

- **ref:** Sync upstream reference baseline by @MFSGA

- **ref:** Sync baseline to upstream main by @MFSGA

- **ref:** Sync upstream main to 8e1084e4 by @MFSGA

- **ref:** Update baseline to eb81fda5 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.27.1...v0.28.0

## [0.27.1] - 2026-10-26 11:11:26

### 🐛 Bug Fixes

- **ci:** Retry release draft preflight lookup by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.27.0...v0.27.1

## [0.27.0] - 2026-10-26 10:11:36

### ✅ Testing

- **ci:** Include Windows suffix in Alpha fixture by @MFSGA

- **core:** Avoid fixed port collisions in resolver tests by @MFSGA

- **e2e:** Wait for refreshed language document by @MFSGA

- **e2e:** Describe pointer input coverage accurately by @MFSGA

- **e2e:** Select fully visible proxy node by @MFSGA

- **e2e:** Cover legacy routes without headings by @MFSGA

- **e2e:** Stabilize locale and app-state checks by @MFSGA

- **e2e:** Clean up locale setup failures by @MFSGA

- **e2e:** Stabilize language locale synchronization by @MFSGA

- **e2e:** Use typed app config for language sync by @MFSGA

- **e2e:** Wait for locale sync before snapshot by @MFSGA

- **e2e:** Diagnose legacy profile edit failures by @MFSGA

- **e2e:** Stabilize settings navigation and native window behavior by @MFSGA

- **e2e:** Stabilize main layout checks across platforms by @MFSGA

- **e2e:** Preserve onboarding setup during cleanup by @MFSGA

- **e2e:** Stabilize initial window restoration by @MFSGA

- **e2e:** Port guarded Windows service TUN lifecycle suite by @MFSGA

- **e2e:** Wait for stable legacy connections layout by @MFSGA

- **hotkeys:** Cover parser and actor reconciliation by @MFSGA

- **profiles:** Make aborted refresh notification deterministic by @MFSGA

- **settings:** Verify typed state and service flows by @MFSGA

- **utils:** Keep supervisor output streaming by @MFSGA

### ✨ Features

- **agent:** Add privacy-safe audit and diagnostic history by @MFSGA

- **agent:** Execute proposals through verified diagnosis by @MFSGA

- **connections:** Open legacy details on click by @MFSGA

- **connections:** Align shared connection views with ref by @MFSGA

- **connections:** Add route-aware persistent traffic history by @MFSGA

- **core:** Support Chimera Client Alpha in Service mode by @MFSGA

- **dashboard:** Configure widgets per instance (#490) by @MFSGA

- **dashboard:** Align widget library with ref by @MFSGA

- **effects:** Execute application effects and publish committed slices by @MFSGA

- **i18n:** Add Japanese language support by @MFSGA

- **macos:** Add DNS proxy lifecycle with TUN authorization by @MFSGA

- **profiles:** Add durable sync history (#485) by @MFSGA

- **profiles:** Align transform-chain editor with ref (#484) by @MFSGA

- **profiles:** Allow disabling remote auto sync (#482) by @MFSGA

- **scripts:** Align core sidecar preparation with ref (#480) by @MFSGA

- **settings:** Add typed application and clash APIs by @MFSGA

- **traffic:** Resolve geography from core GeoIP index (#505) by @MFSGA in [#505](https://github.com/MFSGA/Chimera/pull/505)

- **traffic:** Align report query lifecycle with ref (#489) by @MFSGA

- **traffic:** Add ref-aligned traffic analysis (#481) by @MFSGA

### 🐛 Bug Fixes

- **agent:** Recognize bracketed IPv6 loopback proxy hosts by @MFSGA

- **ci:** Sync Linux cross-build with master by @MFSGA

- **ci:** Preserve cross build config JSON by @MFSGA

- **ci:** Configure Linux ARM64 cross image by @MFSGA

- **ci:** Use default CRT for Windows doctests by @MFSGA

- **ci:** Stabilize backend checks across platforms by @MFSGA

- **ci:** Stabilize manifest and scheduled e2e workflows by @MFSGA

- **ci:** Align Windows E2E WebView2 bindings by @MFSGA

- **e2e:** Stop route marker polling after timeout by @MFSGA

- **e2e:** Verify keyboard focus and proxy visibility by @MFSGA

- **e2e:** Recover unsnapshotted legacy routes by @MFSGA

- **e2e:** Stabilize route and recovery checks by @MFSGA

- **i18n:** Apply locale changes without waiting for refetch by @MFSGA

- **i18n:** Sync document language with locale by @MFSGA

- **i18n:** Rename experimental UI switch to new page by @MFSGA

- **i18n:** Localize legacy proxy empty states by @MFSGA

- **language:** Verify selection with mouse input by @MFSGA

- **lint:** Exclude ref submodule from quality checks by @MFSGA

- **macos:** Restore TUN core authorization by @MFSGA

- **macos:** Align window header and traffic lights by @MFSGA

- **macos:** Simplify TUN DNS flow by @MFSGA

- **macos:** Include DNS proxy extension resources by @MFSGA

- **macos:** Authorize core and system DNS before TUN by @MFSGA

- **macos:** Prepare Chimera Client sidecar by @MFSGA

- **profiles:** Anchor initial refresh deadline by @MFSGA

- **profiles:** Align missing file diagnostics with ref by @MFSGA

- **proxy-mode:** Align interruption behavior and legacy controls by @MFSGA

- **query:** Invalidate proxy snapshots on profile changes by @MFSGA

- **review:** Close E2E and governance gaps by @MFSGA

- **runtime:** Preserve configuration and recovery state by @MFSGA

- **runtime:** Reject failed profile transform candidates (#427) by @MFSGA

- **runtime:** Pin DNS guard service revision by @MFSGA

- **scripts:** Refresh Chimera Client alpha assets (#479) by @MFSGA

- **security:** Allow WebView connect sources (#478) by @MFSGA

- **settings:** Restore clash runtime after save failure by @MFSGA

- **settings:** Reconcile runtime-affecting app patches by @MFSGA

- **ui:** Attach virtualizers to scroll viewports by @MFSGA

- **ui:** Refresh proxy queries after runtime updates by @MFSGA

### 📚 Documentation

- **governance:** Define authorized history rewrites by @MFSGA

- **governance:** Streamline routine code approvals by @MFSGA

- **governance:** Define verified AI development workflow by @MFSGA

- **readme:** Clarify agent-first product vision by @MFSGA

- **testing:** Record language refresh identity check by @MFSGA

- **testing:** Correct route timer evidence head by @MFSGA

- Record typed clash rollback lesson by @MFSGA

### 🔨 Refactor

- **profiles:** Align content queries with reference by @MFSGA

- **settings:** Migrate consumers to typed hooks by @MFSGA

### 🧹 Miscellaneous Tasks

- **deps:** Update some deps by @MFSGA

- **deps:** Update dependency @iconify/json to v2.2.546 (#519) by @MFSGA in [#519](https://github.com/MFSGA/Chimera/pull/519)

- **deps:** Update rust crate memmap2 to v0.9.12 (#520) by @MFSGA in [#520](https://github.com/MFSGA/Chimera/pull/520)

- **deps:** Update dependency stylelint-config-recess-order to v7.8.2 (#511) by @MFSGA in [#511](https://github.com/MFSGA/Chimera/pull/511)

- **deps:** Update postcss to 8.5.31 by @MFSGA

- **deps:** Update rust crate jiff to v0.2.38 (#510) by @MFSGA in [#510](https://github.com/MFSGA/Chimera/pull/510)

- **deps:** Update dependency meta-json-schema to v1.19.32 (#498) by @MFSGA in [#498](https://github.com/MFSGA/Chimera/pull/498)

- **deps:** Update dependency @iconify/json to v2.2.545 (#497) by @MFSGA in [#497](https://github.com/MFSGA/Chimera/pull/497)

- **deps:** Update lint packages (#503) by @MFSGA in [#503](https://github.com/MFSGA/Chimera/pull/503)

- **deps:** Update rust crate arc-swap to v1.9.3 (#504) by @MFSGA in [#504](https://github.com/MFSGA/Chimera/pull/504)

- **deps:** Align Tokio with updated ref (#477) by @MFSGA

- **deps:** Consolidate October dependency updates by @MFSGA

- **deps:** Align dependency versions and tooling with ref by @MFSGA

- **deps:** Align frontend and Rust workspaces with ref by @MFSGA

- **merge:** Sync master before e2e verification by @MFSGA

- **ref:** Sync upstream reference baseline (#506) by @MFSGA in [#506](https://github.com/MFSGA/Chimera/pull/506)

- **ref:** Sync baseline to d43819fb (#488) by @MFSGA

- **ref:** Sync baseline to 31019da1 by @MFSGA

- **ref:** Record updated alignment baseline by @MFSGA

- **ref:** Track reference submodule by @MFSGA

- **renovate:** Automerge green patch and minor updates by @MFSGA

- **renovate:** Protect reference and bound PR churn by @MFSGA

- Sync master into profile refresh test PR by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.26.0...v0.27.0

## [0.26.1] - 2026-10-22 14:46:24

### ✅ Testing

- **ci:** Include Windows suffix in Alpha fixture by @MFSGA

- **core:** Avoid fixed port collisions in resolver tests by @MFSGA

- **e2e:** Clean up locale setup failures by @MFSGA

- **e2e:** Stabilize language locale synchronization by @MFSGA

- **e2e:** Use typed app config for language sync by @MFSGA

- **e2e:** Wait for locale sync before snapshot by @MFSGA

- **e2e:** Diagnose legacy profile edit failures by @MFSGA

- **e2e:** Stabilize settings navigation and native window behavior by @MFSGA

- **e2e:** Stabilize main layout checks across platforms by @MFSGA

- **e2e:** Preserve onboarding setup during cleanup by @MFSGA

- **e2e:** Stabilize initial window restoration by @MFSGA

- **e2e:** Port guarded Windows service TUN lifecycle suite by @MFSGA

- **e2e:** Wait for stable legacy connections layout by @MFSGA

- **hotkeys:** Cover parser and actor reconciliation by @MFSGA

- **settings:** Verify typed state and service flows by @MFSGA

- **utils:** Keep supervisor output streaming by @MFSGA

### ✨ Features

- **agent:** Add privacy-safe audit and diagnostic history by @MFSGA

- **agent:** Execute proposals through verified diagnosis by @MFSGA

- **connections:** Align shared connection views with ref by @MFSGA

- **connections:** Add route-aware persistent traffic history by @MFSGA

- **core:** Support Chimera Client Alpha in Service mode by @MFSGA

- **dashboard:** Configure widgets per instance (#490) by @MFSGA

- **dashboard:** Align widget library with ref by @MFSGA

- **effects:** Execute application effects and publish committed slices by @MFSGA

- **i18n:** Add Japanese language support by @MFSGA

- **macos:** Add DNS proxy lifecycle with TUN authorization by @MFSGA

- **profiles:** Add durable sync history (#485) by @MFSGA

- **profiles:** Align transform-chain editor with ref (#484) by @MFSGA

- **profiles:** Allow disabling remote auto sync (#482) by @MFSGA

- **scripts:** Align core sidecar preparation with ref (#480) by @MFSGA

- **settings:** Add typed application and clash APIs by @MFSGA

- **traffic:** Resolve geography from core GeoIP index (#505) by @MFSGA in [#505](https://github.com/MFSGA/Chimera/pull/505)

- **traffic:** Align report query lifecycle with ref (#489) by @MFSGA

- **traffic:** Add ref-aligned traffic analysis (#481) by @MFSGA

### 🐛 Bug Fixes

- **agent:** Recognize bracketed IPv6 loopback proxy hosts by @MFSGA

- **ci:** Use default CRT for Windows doctests by @MFSGA

- **ci:** Stabilize backend checks across platforms by @MFSGA

- **ci:** Stabilize manifest and scheduled e2e workflows by @MFSGA

- **ci:** Align Windows E2E WebView2 bindings by @MFSGA

- **i18n:** Apply locale changes without waiting for refetch by @MFSGA

- **i18n:** Sync document language with locale by @MFSGA

- **i18n:** Rename experimental UI switch to new page by @MFSGA

- **i18n:** Localize legacy proxy empty states by @MFSGA

- **lint:** Exclude ref submodule from quality checks by @MFSGA

- **macos:** Restore TUN core authorization by @MFSGA

- **macos:** Align window header and traffic lights by @MFSGA

- **macos:** Simplify TUN DNS flow by @MFSGA

- **macos:** Include DNS proxy extension resources by @MFSGA

- **macos:** Authorize core and system DNS before TUN by @MFSGA

- **macos:** Prepare Chimera Client sidecar by @MFSGA

- **profiles:** Anchor initial refresh deadline by @MFSGA

- **profiles:** Align missing file diagnostics with ref by @MFSGA

- **proxy-mode:** Align interruption behavior and legacy controls by @MFSGA

- **query:** Invalidate proxy snapshots on profile changes by @MFSGA

- **runtime:** Preserve configuration and recovery state by @MFSGA

- **runtime:** Reject failed profile transform candidates (#427) by @MFSGA

- **runtime:** Pin DNS guard service revision by @MFSGA

- **scripts:** Refresh Chimera Client alpha assets (#479) by @MFSGA

- **security:** Allow WebView connect sources (#478) by @MFSGA

- **settings:** Restore clash runtime after save failure by @MFSGA

- **settings:** Reconcile runtime-affecting app patches by @MFSGA

- **ui:** Attach virtualizers to scroll viewports by @MFSGA

- **ui:** Refresh proxy queries after runtime updates by @MFSGA

### 📚 Documentation

- **governance:** Streamline routine code approvals by @MFSGA

- **governance:** Define verified AI development workflow by @MFSGA

- **readme:** Clarify agent-first product vision by @MFSGA

- Record typed clash rollback lesson by @MFSGA

### 🔨 Refactor

- **profiles:** Align content queries with reference by @MFSGA

- **settings:** Migrate consumers to typed hooks by @MFSGA

### 🧹 Miscellaneous Tasks

- **deps:** Update rust crate memmap2 to v0.9.12 (#520) by @MFSGA in [#520](https://github.com/MFSGA/Chimera/pull/520)

- **deps:** Update dependency stylelint-config-recess-order to v7.8.2 (#511) by @MFSGA in [#511](https://github.com/MFSGA/Chimera/pull/511)

- **deps:** Update postcss to 8.5.31 by @MFSGA

- **deps:** Update rust crate jiff to v0.2.38 (#510) by @MFSGA in [#510](https://github.com/MFSGA/Chimera/pull/510)

- **deps:** Update dependency meta-json-schema to v1.19.32 (#498) by @MFSGA in [#498](https://github.com/MFSGA/Chimera/pull/498)

- **deps:** Update dependency @iconify/json to v2.2.545 (#497) by @MFSGA in [#497](https://github.com/MFSGA/Chimera/pull/497)

- **deps:** Update lint packages (#503) by @MFSGA in [#503](https://github.com/MFSGA/Chimera/pull/503)

- **deps:** Update rust crate arc-swap to v1.9.3 (#504) by @MFSGA in [#504](https://github.com/MFSGA/Chimera/pull/504)

- **deps:** Align Tokio with updated ref (#477) by @MFSGA

- **deps:** Consolidate October dependency updates by @MFSGA

- **deps:** Align dependency versions and tooling with ref by @MFSGA

- **deps:** Align frontend and Rust workspaces with ref by @MFSGA

- **ref:** Sync upstream reference baseline (#506) by @MFSGA in [#506](https://github.com/MFSGA/Chimera/pull/506)

- **ref:** Sync baseline to d43819fb (#488) by @MFSGA

- **ref:** Sync baseline to 31019da1 by @MFSGA

- **ref:** Record updated alignment baseline by @MFSGA

- **ref:** Track reference submodule by @MFSGA

- **renovate:** Automerge green patch and minor updates by @MFSGA

- **renovate:** Protect reference and bound PR churn by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.26.0...v0.26.1

## [0.26.0] - 2026-10-13 02:41:16

### ✅ Testing

- **core:** Avoid fixed port collisions in resolver tests by @MFSGA

- **e2e:** Decouple window restore from height by @MFSGA

- **e2e:** Account for first window DPI clamp by @MFSGA

- **e2e:** Port guarded Windows service TUN lifecycle suite by @MFSGA

### ✨ Features

- **core:** Preserve Chimera Client Alpha in Service mode by @MFSGA

- **core:** Add Chimera Client Alpha support by @MFSGA

### 🐛 Bug Fixes

- **ci:** Stabilize manifest and scheduled e2e workflows by @MFSGA

- **profiles:** Align missing file diagnostics with ref by @MFSGA

- **ui:** Refresh proxy queries after runtime updates by @MFSGA

### 🔨 Refactor

- **profiles:** Align content queries with reference by @MFSGA

### 🧹 Miscellaneous Tasks

- **core:** Update Chimera Service to v1.10.2 by @MFSGA

- **renovate:** Automerge green patch and minor updates by @MFSGA in [#474](https://github.com/MFSGA/Chimera/pull/474)

- **renovate:** Protect reference and bound PR churn by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.25.6...v0.26.0

## [0.25.6] - 2026-10-10 17:42:31

### ✅ Testing

- **e2e:** Wait for stable legacy connections layout by @MFSGA

### ✨ Features

- **connections:** Align on-demand details with reference by @MFSGA

- **connections:** Share reference viewers across main and legacy by @MFSGA

### 🐛 Bug Fixes

- **deps:** Update dependency virtua to v0.53.3 (#445) by @MFSGA in [#445](https://github.com/MFSGA/Chimera/pull/445)

- **i18n:** Rename experimental UI switch to new page by @MFSGA

- **proxy-mode:** Follow configured connection interruption policy by @MFSGA

### 🔨 Refactor

- **legacy-ui:** Remove unsupported proxy chain controls by @MFSGA

### 🧹 Miscellaneous Tasks

- **deps:** Update dependency sass-embedded to v1.105.1 (#440) by @MFSGA in [#440](https://github.com/MFSGA/Chimera/pull/440)

- **deps:** Update dependency ubuntu to v26 (#452) by @MFSGA in [#452](https://github.com/MFSGA/Chimera/pull/452)

- **deps:** Update rust crate camino to v1.2.6 (#443) by @MFSGA in [#443](https://github.com/MFSGA/Chimera/pull/443)

- **deps:** Update pnpm to v12.9.1 (#442) by @MFSGA in [#442](https://github.com/MFSGA/Chimera/pull/442)

- **deps:** Update dependency stylelint-scss to v7.3.0 (#441) by @MFSGA in [#441](https://github.com/MFSGA/Chimera/pull/441)

- **deps:** Update dependency oxlint to v1.87.0 (#439) by @MFSGA in [#439](https://github.com/MFSGA/Chimera/pull/439)

- **deps:** Update rust crate zerocopy to v0.8.61 (#437) by @MFSGA in [#437](https://github.com/MFSGA/Chimera/pull/437)

- **deps:** Update renovatebot/github-action action to v46.3.7 (#436) by @MFSGA in [#436](https://github.com/MFSGA/Chimera/pull/436)

- **deps:** Update dependency nanoid to v6.0.2 (#434) by @MFSGA in [#434](https://github.com/MFSGA/Chimera/pull/434)

- **deps:** Update dependency @iconify/json to v2.2.539 by @renovate-bot

- **deps:** Update bundler packages by @renovate-bot

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.25.5...v0.25.6

## [0.25.5] - 2026-10-07 03:54:47

### ✨ Features

- **connections:** Add traffic history views by @MFSGA

- **connections:** Sync search state with route by @MFSGA

- **traffic:** Persist and query connection history by @MFSGA

### 🐛 Bug Fixes

- **ci:** Align Windows E2E WebView2 bindings by @MFSGA

- **i18n:** Localize legacy proxy empty states by @MFSGA

- **runtime:** Reject failed profile transform candidates (#427) by @MFSGA in [#427](https://github.com/MFSGA/Chimera/pull/427)

### 📚 Documentation

- **alignment:** Record dependency convergence by @MFSGA

### 🧹 Miscellaneous Tasks

- **deps:** Refresh scripts and CI tooling (#430) by @MFSGA in [#430](https://github.com/MFSGA/Chimera/pull/430)

- **deps:** Update WebdriverIO stack to 9.32.0 (#429) by @MFSGA in [#429](https://github.com/MFSGA/Chimera/pull/429)

- **deps:** Align frontend dependencies with ref (#431) by @MFSGA in [#431](https://github.com/MFSGA/Chimera/pull/431)

- **deps:** Align Rust crate versions with ref (#428) by @MFSGA in [#428](https://github.com/MFSGA/Chimera/pull/428)

- **deps:** Align Rust dependencies with ref by @MFSGA

- **deps:** Align frontend workspace with ref by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.25.4...v0.25.5

## [0.25.4] - 2026-10-04 09:05:11

### ✅ Testing

- **hotkeys:** Cover parser and actor reconciliation by @MFSGA

### ✨ Features

- **effects:** Publish committed profile slices by @MFSGA

- **effects:** Add application effects executor by @MFSGA

### 🐛 Bug Fixes

- **macos:** Restore TUN core authorization by @MFSGA

- **macos:** Align window traffic lights by @MFSGA

- **macos:** Simplify TUN DNS flow by @MFSGA

- **ui:** Align macOS header with Nyanpasu by @MFSGA

### 🧹 Miscellaneous Tasks

- **runtime:** Update service submodule by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.25.3...v0.25.4

## [0.25.3] - 2026-10-02 20:01:19

### ✨ Features

- **macos:** Add DNS proxy lifecycle by @MFSGA

- Persist updater transaction recovery state by @MFSGA

### 🐛 Bug Fixes

- **macos:** Include DNS proxy extension resources by @MFSGA

- **macos:** Authorize system DNS override by @MFSGA

- **macos:** Authorize core before enabling TUN by @MFSGA

- **macos:** Prepare Chimera Client sidecar by @MFSGA

- **macos:** Grant core permissions for TUN by @MFSGA

- **runtime:** Pin DNS guard service revision by @MFSGA

- Harden update cleanup and chimera client platform mapping by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.25.1...v0.25.3

## [0.25.2] - 2026-10-02 19:13:22

### ✨ Features

- **macos:** Add DNS proxy lifecycle by @MFSGA

- Persist updater transaction recovery state by @MFSGA

### 🐛 Bug Fixes

- **macos:** Authorize system DNS override by @MFSGA

- **macos:** Authorize core before enabling TUN by @MFSGA

- **macos:** Prepare Chimera Client sidecar by @MFSGA

- **macos:** Grant core permissions for TUN by @MFSGA

- **runtime:** Pin DNS guard service revision by @MFSGA

- Harden update cleanup and chimera client platform mapping by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.25.1...v0.25.2

## [0.25.1] - 2026-09-30 10:55:11

### ✨ Features

- **hotkeys:** Route registration through effect retries by @MFSGA

- **hotkeys:** Add settings IPC and manager by @MFSGA

- **hotkeys:** Add desktop registration foundation by @MFSGA

### 🐛 Bug Fixes

- **hotkeys:** Normalize meta and plus accelerators by @MFSGA

- **hotkeys:** Report post-commit reconcile failures by @MFSGA

- Handle profile migration and service compatibility by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.25.0...v0.25.1

## [0.25.0] - 2026-09-28 16:56:51

### ✅ Testing

- **profiles:** Align fixtures with Profile IPC by @MFSGA

- **profiles:** Port reference client regressions by @MFSGA

- **utils:** Align Chimera process coverage with ref by @MFSGA

### ✨ Features

- **core:** Refresh service API websocket binding by @MFSGA

- **core:** Consume service IPC events by @MFSGA

- **core:** Route service reconcile through IPC v2 by @MFSGA

- **core:** Use service IPC v2 for stop and API binding by @MFSGA

- **core:** Add IPC v2 service control endpoint by @MFSGA

- **core:** Add portable runtime intent builder by @MFSGA

- **core:** Add local control endpoint adapter by @MFSGA

- **core:** Preserve Chimera Client manager support by @MFSGA

- **core:** Migrate reference manager foundation by @MFSGA

- **ipc:** Add classified service error metadata by @MFSGA

- **profile:** Migrate typed profiles client by @MFSGA

- **profile:** Migrate reference profile actor foundation by @MFSGA

- **profile:** Wire profile file reads by @MFSGA

- **profile:** Add reference effects actor by @MFSGA

- **profile:** Add reference effect status ports by @MFSGA

- **profile:** Add reference effect plan by @MFSGA

- **profile:** Add profile file service by @MFSGA

- **profile:** Add profile state ports by @MFSGA

- **profile:** Migrate profile state and runtime persistence by @MFSGA

- **profiles:** Retry deferred runtime targets by @MFSGA

- **profiles:** Align workflow receipts with ref by @MFSGA

- **profiles:** Serialize mutations with lifecycle by @MFSGA

- **profiles:** Track runtime mutation settlement by @MFSGA

- **profiles:** Align Profile workflows with ref by @MFSGA

- **ref-alignment:** Port utility modules and regression coverage by @MFSGA

- **state:** Align transaction persistence by @MFSGA

- **tauri:** Route local core lifecycle through CoreControl by @MFSGA

### 🐛 Bug Fixes

- **build:** Verify service sidecar checksum by @MFSGA

- **core:** Confirm applied runtime revision by @MFSGA

- **profile:** Wire profile snapshot read path by @MFSGA

- **profiles:** Retain runtime attempts through rollback by @MFSGA

- **profiles:** Align transform scripts with ref by @MFSGA

- **updater:** Preserve core restart mode by @MFSGA

### 📚 Documentation

- **profiles:** Record participant migration evidence by @MFSGA

- **ref-alignment:** Record typed core IPC client by @MFSGA

- **ref-alignment:** Record core IPC v2 schema by @MFSGA

### 🔨 Refactor

- **core:** Bind clash api to active core lifecycle by @MFSGA

- **core:** Harden lifecycle recovery and service probes by @MFSGA

- **core:** Unify core and service lifecycle ownership by @MFSGA

- **core:** Centralize lifecycle state and client boundaries by @MFSGA

- **core:** Serialize core lifecycle workflows by @MFSGA

- **profiles:** Align IPC queries with ref by @MFSGA

- **profiles:** Align mutation participant with ref by @MFSGA

- **profiles:** Align client facade with ref by @MFSGA

- **runtime:** Retire legacy enhance pipeline by @MFSGA

- **runtime:** Align Chimera Client TUN in shared executor by @MFSGA

- **utils:** Move shared helpers into Chimera Utils by @MFSGA

- **utils:** Delegate macOS network helpers to Chimera Utils by @MFSGA

### 🧹 Miscellaneous Tasks

- **deps:** Align filesize with ref by @MFSGA

- **submodule:** Pin Chimera Service IPC v2 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.24.1...v0.25.0

## [0.24.1] - 2026-09-23 11:08:19

### ✅ Testing

- **e2e:** Cover legacy subscription onboarding by @MFSGA

### ✨ Features

- **legacy:** Add best-effort subscription onboarding by @MFSGA

- **subscription:** Add direct import and shared network probe by @MFSGA

### 🐛 Bug Fixes

- **e2e:** Follow effective clash controller during startup by @MFSGA

- Sync prepare check with upstream by @MFSGA

### 📚 Documentation

- **alignment:** Record subscription onboarding by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.24.0...v0.24.1

## [0.24.0] - 2026-09-16 10:06:41

### ⚡ Performance Improvements

- **sparkline:** Reduce chart runtime dependencies by @MFSGA

### ✨ Features

- **ipc:** Align runtime read projections by @MFSGA

- **runtime:** Expose applied runtime keys by @MFSGA

- **runtime:** Expose ref-aligned runtime inspection by @MFSGA

### 🐛 Bug Fixes

- **deps:** Update dependency @inlang/paraglide-js to v2.25.2 by @renovate-bot

- **legacy-ui:** Stabilize connections row measurement by @MFSGA

- **runtime:** Fall back safely for legacy profiles by @MFSGA

### 📚 Documentation

- **ref:** Record profile runtime migration by @MFSGA

### 🔨 Refactor

- **client:** Align UI event sink contract by @MFSGA

- **client:** Align core lifecycle directory boundary by @MFSGA

- **config:** Align application and clash contracts by @MFSGA

- **config:** Add ref-aligned profile runtime domains by @MFSGA

- **runtime:** Align session port resolution by @MFSGA

- **runtime:** Align snapshot construction by @MFSGA

- **runtime:** Route standard cores through ref executor by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.23.4...v0.24.0

## [0.23.4] - 2026-09-15 04:38:02

### ✅ Testing

- **e2e:** Align TUN readiness expectation by @MFSGA

- **e2e:** Cover agent network toggles by @MFSGA

- **e2e:** Stabilize connections empty state by @MFSGA

- **e2e:** Fix providers route readiness by @MFSGA

- **e2e:** Wait for active providers route by @MFSGA

- **e2e:** Scope providers layout to active route by @MFSGA

- **e2e:** Use keyboard settings interactions by @MFSGA

- **e2e:** Stabilize settings route readiness by @MFSGA

- **e2e:** Stabilize settings main lifecycle by @MFSGA

- **e2e:** Recover stale main route sessions by @MFSGA

- **e2e:** Stabilize main route isolation by @MFSGA

- **e2e:** Reset window state between specs by @MFSGA

- **e2e:** Isolate Chimera settings layout by @MFSGA

- **e2e:** Isolate debug settings window state by @MFSGA

- **e2e:** Isolate custom css editor window by @MFSGA

- **e2e:** Isolate main window restore state by @MFSGA

- **e2e:** Select active profile edit trigger by @MFSGA

- **e2e:** Stabilize main navigation selectors by @MFSGA

- **tun:** Add Windows host smoke verifier by @MFSGA

### ✨ Features

- **agent:** Observe applied TUN runtime state by @MFSGA

- **agent:** Expose network toggle actions by @MFSGA

- **agent:** Add TUN and system proxy actions by @MFSGA

- **agent:** Persist proposal audit outcomes by @MFSGA

- **agent:** Register audit history module by @MFSGA

- **agent:** Add persistent audit history store by @MFSGA

- **agent:** Hash proposal audit identifiers by @MFSGA

- **agent:** Disclose proposal confirmation details by @MFSGA

- **agent:** Version tool input schemas by @MFSGA

- **agent:** Unify readonly tool dispatch by @MFSGA

- **agent:** Register safe network probe by @MFSGA

- **agent:** Add closed intent resolver by @MFSGA

- **agent:** Parameterize safe network probe by @MFSGA

- **agent:** Expose safe network probe by @MFSGA

- **agent:** Add safe network probe by @MFSGA

- **agent:** Add privacy-safe issue guidance by @MFSGA

- **agent:** Guard diagnostic context copying by @MFSGA

- **runtime:** Align TUN config with selected core by @MFSGA

### 🐛 Bug Fixes

- **agent:** Verify applied TUN host state by @MFSGA

- **agent:** Gate and verify TUN actions by @MFSGA

- **agent:** Preserve evolution history action codes by @MFSGA

- **deps:** Update rust crate windows-core to 0.100 (#367) by @MFSGA in [#367](https://github.com/MFSGA/Chimera/pull/367)

- **deps:** Update rust crate serde_with to v3.23.0 (#365) by @MFSGA in [#365](https://github.com/MFSGA/Chimera/pull/365)

- **deps:** Update dependency monaco-editor to v0.56.0 (#374) by @MFSGA in [#374](https://github.com/MFSGA/Chimera/pull/374)

- **deps:** Update rust crate rquickjs to 0.13.0 (#364) by @MFSGA in [#364](https://github.com/MFSGA/Chimera/pull/364)

- **deps:** Update rust crate ractor to 0.16 (#375) by @MFSGA in [#375](https://github.com/MFSGA/Chimera/pull/375)

- **deps:** Update rust crate convert_case to 0.12.0 (#363) by @MFSGA in [#363](https://github.com/MFSGA/Chimera/pull/363)

- **deps:** Refresh syn lock reference by @MFSGA

- **deps:** Update dependency zod to v4.5.4 (#362) by @MFSGA in [#362](https://github.com/MFSGA/Chimera/pull/362)

- **deps:** Update dependency motion to v13 (#369) by @MFSGA in [#369](https://github.com/MFSGA/Chimera/pull/369)

- **deps:** Update rust crate struct-patch to 0.14 (#366) by @MFSGA in [#366](https://github.com/MFSGA/Chimera/pull/366)

- **deps:** Update tauri packages (#358) by @MFSGA in [#358](https://github.com/MFSGA/Chimera/pull/358)

- **deps:** Update dependency @tanstack/react-virtual to v3.14.11 (#357) by @MFSGA in [#357](https://github.com/MFSGA/Chimera/pull/357)

- **deps:** Update dependency react-error-boundary to v6.1.5 (#325) by @MFSGA in [#325](https://github.com/MFSGA/Chimera/pull/325)

- **deps:** Update dependency ahooks to v3.10.0 (#350) by @MFSGA in [#350](https://github.com/MFSGA/Chimera/pull/350)

- **deps:** Update dependency less to v4.9.1 (#338) by @MFSGA in [#338](https://github.com/MFSGA/Chimera/pull/338)

- **deps:** Update dependency @tanstack/react-table to v9 (#342) by @MFSGA in [#342](https://github.com/MFSGA/Chimera/pull/342)

- **deps:** Update dependency virtua to v0.51.1 (#339) by @MFSGA in [#339](https://github.com/MFSGA/Chimera/pull/339)

- **deps:** Update dependency @inlang/paraglide-js to v2.25.0 (#337) by @MFSGA in [#337](https://github.com/MFSGA/Chimera/pull/337)

- **deps:** Update radix-ui-primitives monorepo (#326) by @MFSGA in [#326](https://github.com/MFSGA/Chimera/pull/326)

- **deps:** Update material-ui monorepo by @renovate-bot in [#280](https://github.com/MFSGA/Chimera/pull/280)

- **deps:** Update dependency @tanstack/react-query to v5.102.8 by @renovate-bot in [#289](https://github.com/MFSGA/Chimera/pull/289)

- **e2e:** Resolve chainable element type mismatch by @MFSGA

- **main:** Stabilize routed table views by @MFSGA

- **renovate:** Skip unsupported artifact status writes by @MFSGA

- **renovate:** Initialize runtime submodule by @MFSGA

- **renovate:** Avoid minimum release age status writes by @MFSGA

- **router:** Narrow boundary errors by @MFSGA

- **service:** Serialize core host convergence by @MFSGA

- **tooling:** Use npm registry for lix packages by @MFSGA

- **ui:** Forward native button disabled state by @MFSGA

- **ui:** Explain TUN service readiness requirement by @MFSGA

- **ui:** Guard TUN toggle by service readiness by @MFSGA

### 💅 Styling

- **agent:** Format audit history quarantine path by @MFSGA

### 📚 Documentation

- **testing:** Add E2E testing standard by @MFSGA

### 🔨 Refactor

- **agent:** Decouple audit history persistence codes by @MFSGA

- **agent:** Keep history persistence model private by @MFSGA

- **agent:** Type proposal audit outcomes by @MFSGA

- **agent:** Drive timeouts from tool registry by @MFSGA

- **legacy:** Replace rules and connections ui stack by @MFSGA

- **legacy-ui:** Replace local storage hook dependency by @MFSGA

- **legacy-ui:** Reduce frontend dependencies by @MFSGA

- **service:** Remove obsolete host wrappers by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.23.3...v0.23.4

## [0.23.3] - 2026-09-08 07:17:49

### ✅ Testing

- **e2e:** Stabilize desktop coverage and document suites by @MFSGA

- **e2e:** Align settings routes and selectors by @MFSGA

### ✨ Features

- **deep-link:** Add proxy and language controls by @MFSGA

### 🐛 Bug Fixes

- **client:** Reconcile legacy runtime side effects by @MFSGA

- **config:** Apply legacy mirrors atomically by @MFSGA

- **deep-link:** Preserve pending links until claimed by @MFSGA

- **installer:** Clean Chimera data on uninstall by @MFSGA

- **migration:** Migrate legacy profile shapes by @MFSGA

- **migration:** Repair typed clash config state by @MFSGA

### 📚 Documentation

- **governance:** Document ref alignment and E2E boundaries by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.23.2...v0.23.3

## [0.23.2] - 2026-09-06 04:19:19

### ✅ Testing

- **e2e:** Cover controller port fallback by @MFSGA

- **e2e:** Wait for Clash runtime API readiness by @MFSGA

### ✨ Features

- **editor:** Add custom CSS editor and window state persistence by @MFSGA

- **profile:** Support scoped transforms on remote updates by @MFSGA

- **proxy:** Interrupt connections by proxy group by @MFSGA

### 🐛 Bug Fixes

- **core:** Use effective runtime controller info by @MFSGA

- **deeplink:** Handle pending profile imports by @MFSGA

- **deps:** Update dependency jotai to v2.20.3 by @renovate-bot in [#344](https://github.com/MFSGA/Chimera/pull/344)

- **network:** Flush DNS cache on Linux by @MFSGA

- **updater:** Validate release manifests by @MFSGA

- **window:** Preserve legacy geometry during migration by @MFSGA

### 💅 Styling

- **ui:** Refine sidebar navigation by @MFSGA

### 📚 Documentation

- Remove duplicate protocol matrix by @MFSGA

- Highlight Chimera proxy ecosystem by @MFSGA

- Highlight Chimera proxy ecosystem by @MFSGA

### 🔨 Refactor

- **runtime:** Centralize app services and deep links by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.23.1...v0.23.2

## [0.23.1] - 2026-09-05 04:27:00

### ✨ Features

- **agent:** Add guided readonly network assistant by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.23.0...v0.23.1

## [0.22.3] - 2026-09-03 10:26:37

### ✨ Features

- **config:** Add typed clash config crate by @MFSGA

- **system:** Share DNS cache flush action by @MFSGA

### 🔨 Refactor

- **backend:** Pass typed clash snapshot through runtime rebuild by @MFSGA in [#348](https://github.com/MFSGA/Chimera/pull/348)

- **backend:** Build runtime from typed clash config by @MFSGA

- **backend:** Read port strategy from typed clash config by @MFSGA

- **backend:** Split legacy verge patch by config domain by @MFSGA

- **backend:** Move tun runtime handling to clash client by @MFSGA

- **backend:** Bridge typed clash config to legacy state by @MFSGA

- **backend:** Add clash config client boundary by @MFSGA

- **backend:** Move verge mutation into application client by @MFSGA

- **backend:** Add application client boundary by @MFSGA

- **backend:** Split client orchestration by ref domains by @MFSGA

- **backend:** Align port resolution boundary with ref by @MFSGA

- **backend:** Align profile client boundary with ref by @MFSGA

- **backend:** Split client boundaries like ref by @MFSGA

- **backend:** Align client module boundary with ref by @MFSGA

- **ui:** Align window controls with ref by @MFSGA

- **ui:** Rename internal nyanpasu symbols by @MFSGA

- **ui:** Align main shell with ref by @MFSGA

- **ui:** Align settings module tree with ref by @MFSGA

- **ui:** Align chimera settings with ref by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.22.2...v0.22.3

## [0.22.2] - 2026-09-03 05:09:55

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.22.1...v0.22.2

## [0.22.1] - 2026-09-03 03:37:04

### ✅ Testing

- **e2e:** Stabilize hermetic profile coverage by @MFSGA in [#345](https://github.com/MFSGA/Chimera/pull/345)

### ✨ Features

- **service:** Expose daemon compatibility status by @MFSGA

- **service:** Gate incompatible daemon versions by @MFSGA

### 🐛 Bug Fixes

- **service:** Keep probing ineligible daemons by @MFSGA

### 🔨 Refactor

- **interface:** Use generated updater contract by @MFSGA

- **interface:** Remove duplicate settings contract by @MFSGA

- **interface:** Route tauri calls through generated ipc by @MFSGA

- **legacy:** Use shared system service state by @MFSGA

- **legacy:** Adapt updater to main provider by @MFSGA

- **service:** Align runtime module structure by @MFSGA

- **service:** Remove duplicate frontend ipc wrappers by @MFSGA

- **service:** Remove legacy nyanpasu daemon path by @MFSGA

- **service:** Unify frontend service contracts by @MFSGA

- **service:** Harden health eligibility transitions by @MFSGA

- **service:** Pin runtime through submodule by @MFSGA

- **ui:** Share clash base settings actions by @MFSGA

- **ui:** Share tun stack actions by @MFSGA

- **ui:** Share proxy toggle actions by @MFSGA

- **ui:** Share dashboard proxy status by @MFSGA

- **ui:** Share system service display model by @MFSGA

- **ui:** Share system service mode state by @MFSGA

- **ui:** Share core service status model by @MFSGA

- **ui:** Share system service actions by @MFSGA

- **ui:** Share window close lifecycle by @MFSGA

- **ui:** Unify interface switching by @MFSGA

- **ui:** Share support actions across interfaces by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.22.0...v0.22.1

## [0.22.0] - 2026-08-23 15:03:29

### ✅ Testing

- **e2e:** Add profile and storage contract coverage by @MFSGA

- **e2e:** Add isolated Tauri WebDriver harness by @MFSGA

- **e2e:** Cover storage event recovery by @MFSGA

- **e2e:** Cover app mutation helpers by @MFSGA

- **e2e:** Cover global transform diagnostics by @MFSGA

- **e2e:** Cover transform diagnostics across runtimes by @MFSGA

- **e2e:** Update selectors and navigation flows by @MFSGA

### ✨ Features

- **enhance:** Expose runtime transform diagnostics by @MFSGA

- **profile-ui:** Show transform failures in profile editor by @MFSGA

- **profile-ui:** Diagnose merge transform failures by @MFSGA

- **profile-ui:** Surface transform runtime failures by @MFSGA

- **profile-ui:** Clarify transform diagnostic states by @MFSGA

- **profile-ui:** Show applied transform diagnostics by @MFSGA

### 🐛 Bug Fixes

- **core:** Clean runtime candidates before promotion by @MFSGA

- **enhance:** Bound transform runtime logs by @MFSGA

- **interface:** Invalidate clash data after profile mutations by @MFSGA

- **profile-ui:** Refresh transform diagnostics on rebuild failure by @MFSGA

- **profile-ui:** Refresh transform diagnostics on runtime updates by @MFSGA

### 🔨 Refactor

- **ui:** Rebuild dropdown menu and settings selectors by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.21.4...v0.22.0

## [0.21.4] - 2026-08-21 20:06:45

### ✅ Testing

- **e2e:** Cover javascript transform runtime by @MFSGA

- **e2e:** Cover lua transform runtime by @MFSGA

- **e2e:** Prune isolated runtime artifacts by @MFSGA

### ✨ Features

- **enhance:** Execute javascript transform profiles by @MFSGA

- **enhance:** Add javascript sandbox runner by @MFSGA

- **enhance:** Execute lua transform profiles by @MFSGA

- **profile:** Migrate transform chain foundation by @MFSGA

### 🐛 Bug Fixes

- **ci:** Stabilize tauri e2e smoke coverage by @MFSGA

- **e2e:** Use stable sidebar navigation selector by @MFSGA

- Add retry handling for downloads by @MFSGA

### 🔨 Refactor

- **agent:** Read core status through NyanpasuClient by @MFSGA

- **enhance:** Define script runner contract by @MFSGA

- **ipc:** Route core restarts through NyanpasuClient by @MFSGA

- **runtime:** Remove obsolete core lifecycle facades by @MFSGA

- **runtime:** Route config lifecycle through NyanpasuClient by @MFSGA

- **runtime:** Separate rebuild from profile side effects by @MFSGA

- **runtime:** Stop core through NyanpasuClient on shutdown by @MFSGA

- **service:** Route IPC transitions through NyanpasuClient by @MFSGA

- **updater:** Inject core lifecycle through NyanpasuClient by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.21.3...v0.21.4

## [0.21.3] - 2026-08-16 15:20:19

### ✅ Testing

- **e2e:** Cover cleanup and runtime isolation by @MFSGA

### ✨ Features

- **profile:** Support merge and script profiles by @MFSGA

- **profile-ui:** Manage transform profiles by @MFSGA

### 📚 Documentation

- **ipc:** Source generated binding comments by @MFSGA

### 🔨 Refactor

- **bindings:** Scope normalization helpers to export builds by @MFSGA

- **profile:** Remove obsolete metadata setter facade by @MFSGA

- **profile:** Move profile state persistence off async workers by @MFSGA

- **profile:** Resolve managed profile paths off async workers by @MFSGA

- **profile:** Move profile filesystem work off async workers by @MFSGA

- **profile:** Route profile patching through write port by @MFSGA

- **profile:** Commit creation materialization through client by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.21.2...v0.21.3

## [0.21.2] - 2026-08-16 13:48:50

### ✨ Features

- **ipc:** Expose outcome-aware profile mutations by @MFSGA

- **ui:** Surface degraded profile mutations by @MFSGA

### 🔨 Refactor

- **agent:** Remove unreachable unknown core states by @MFSGA

- **profile:** Route remote refresh IO through client port by @MFSGA

- **profile:** Introduce serialized profile commit machinery by @MFSGA

- **profile:** Read profile state through NyanpasuClient by @MFSGA

- **profile:** Route profile reordering through NyanpasuClient by @MFSGA

- **profile:** Centralize profile mutations in NyanpasuClient by @MFSGA

- **profile:** Move profile file IO behind NyanpasuClient by @MFSGA

- **runtime:** Drop dormant rebuild coordinator ownership by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.21.1...v0.21.2

## [0.21.1] - 2026-08-16 13:23:06

### 🐛 Bug Fixes

- **settings:** Report app log level failures and verify persistence by @MFSGA

- **settings:** Improve system proxy and service mode feedback by @MFSGA

### 🔨 Refactor

- **runtime:** Route core changes through the lifecycle lease by @MFSGA

- **runtime:** Guard core lifecycle mutations with an exclusive lease by @MFSGA

- **runtime:** Read core status through NyanpasuClient by @MFSGA

- **runtime:** Serialize runtime patches inside NyanpasuClient by @MFSGA

- **runtime:** Introduce NyanpasuClient as the lifecycle boundary by @MFSGA

- **ui:** Standardize dropdown primitives across navigation and settings by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.21.0...v0.21.1

## [0.21.0] - 2026-08-15 19:20:32

### ✅ Testing

- **profile:** Reproduce premature profile persistence during creation by @MFSGA

- **profile:** Reproduce materialized file loss before transaction commit by @MFSGA

### ✨ Features

- **runtime:** Integrate ref runtime lifecycle by @MFSGA

### 🐛 Bug Fixes

- **main:** Restore legacy ui switch action by @MFSGA

- **profile:** Commit subscription metadata after file replacement by @MFSGA

- **profile:** Commit profile creation atomically and reconcile stale reservations by @MFSGA

- **profile:** Preserve materialized files until profile transactions commit by @MFSGA

- **profile:** Contain managed profile files by @MFSGA

### 🔨 Refactor

- **profiles:** Align profile navigation with ref by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.20.3...v0.21.0

## [0.20.3] - 2026-08-09 07:50:32

### ✅ Testing

- **e2e:** Cover remaining main ui alignment by @MFSGA

- **main:** Reproduce debug path grid mismatch by @MFSGA

- **main:** Reproduce dropdown menu open failure by @MFSGA

- **main:** Lock about ref css contract by @MFSGA

- **main:** Lock connections ref css contract by @MFSGA

- **ui:** Reproduce agent scrollbar bug by @MFSGA

### 🐛 Bug Fixes

- **e2e:** Stabilize main dropdown contract by @MFSGA

- **main:** Restore legacy navbar export by @MFSGA

- **main:** Align debug path grid with ref by @MFSGA

- **ui:** Show agent scrollbar thumb by @MFSGA in [#317](https://github.com/MFSGA/Chimera/pull/317)

- **ui:** Show settings scrollbar with shadow by @MFSGA

### 🔨 Refactor

- **main:** Align dropdown and header actions by @MFSGA

- **settings:** Align settings navigation follow-up by @MFSGA

- **settings:** Finish nyanpasu user interface and web ui by @MFSGA

- **settings:** Add system tools by @MFSGA

- **settings:** Finish clash alignment by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.20.2...v0.20.3

## [0.20.2] - 2026-08-09 06:57:27

### ✅ Testing

- **main:** Stabilize logs layout state by @MFSGA

- **main:** Reproduce proxies empty-state route by @MFSGA

- **main:** Cover rules proxy icon rendering by @MFSGA

### 🐛 Bug Fixes

- **main:** Open profiles from proxies empty state by @MFSGA

### 🔨 Refactor

- **main:** Align proxy node cards with ref by @MFSGA in [#316](https://github.com/MFSGA/Chimera/pull/316)

- **main:** Align rules tooltip with ref by @MFSGA

- **main:** Align modal primitive with ref by @MFSGA

- **main:** Align tooltip surface with ref by @MFSGA

- **main:** Align input primitive with ref by @MFSGA

- **main:** Align cached proxy icons with ref by @MFSGA

- **main:** Finish providers visual alignment by @MFSGA

- **main:** Align debug settings with ref by @MFSGA

- **main:** Align settings navigation with ref by @MFSGA

- **main:** Align settings content layout with ref by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.20.1...v0.20.2

## [0.20.1] - 2026-08-09 05:31:29

### ✅ Testing

- **e2e:** Cover main profile import action by @MFSGA

### 🐛 Bug Fixes

- **main:** Restore legacy ui switch button by @MFSGA in [#315](https://github.com/MFSGA/Chimera/pull/315)

### 🔨 Refactor

- **connections:** Align connections page by @MFSGA

- **main:** Align global css baseline with ref by @MFSGA

- **main:** Align logs with ref by @MFSGA

- **main:** Align rules with ref by @MFSGA in [#314](https://github.com/MFSGA/Chimera/pull/314)

- **main:** Align dashboard shortcuts with ref by @MFSGA

- **main:** Align proxies with ref by @MFSGA

- **main:** Align providers with ref by @MFSGA

- **profiles:** Finish profile alignment by @MFSGA

- **profiles:** Align profile import flow by @MFSGA

- **settings:** Align web ui settings by @MFSGA in [#312](https://github.com/MFSGA/Chimera/pull/312)

- **settings:** Align user interface settings by @MFSGA

- **settings:** Align nyanpasu settings by @MFSGA

- **settings:** Align system settings by @MFSGA

- **settings:** Align debug settings by @MFSGA

- **settings:** Align clash settings by @MFSGA

- **settings:** Align settings navigation by @MFSGA

- **settings:** Add settings primitives by @MFSGA

- **ui:** Add highlight text and tooltip primitives by @MFSGA

- **ui:** Align card and sidebar primitives by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.20.0...v0.20.1

## [0.20.0] - 2026-08-09 04:30:29

### ✅ Testing

- **e2e:** Isolate auto launch settings by @MFSGA in [#311](https://github.com/MFSGA/Chimera/pull/311)

- **proxies:** Reproduce legacy localization bug by @MFSGA

### 🐛 Bug Fixes

- **proxies:** Localize legacy proxy controls by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.19.3...v0.20.0

## [0.19.3] - 2026-08-06 15:21:12

### 🐛 Bug Fixes

- **emoji:** Add the css file to show more emoji by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.19.2...v0.19.3

## [0.19.2] - 2026-08-06 13:44:21

### ✅ Testing

- **config:** Cover typed runtime overrides by @MFSGA

- **config:** Assert runtime patch outcomes by @MFSGA

- **config:** Cover runtime patch compensation by @MFSGA

- **e2e:** Cover runtime and UI setting persistence by @MFSGA

- **e2e:** Cover profile draft validation by @MFSGA

- **ui:** Expose stable controls for settings e2e by @MFSGA

### ✨ Features

- **config:** Expose runtime patch outcomes by @MFSGA

- **config:** Coordinate runtime patch compensation by @MFSGA

### 🔨 Refactor

- **config:** Separate runtime state from overrides by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.19.1...v0.19.2

## [0.19.1] - 2026-08-06 09:13:37

### ✅ Testing

- **e2e:** Cover auto-update preference persistence by @MFSGA

- **e2e:** Cover storage event resynchronization by @MFSGA

### ✨ Features

- **storage:** Align frontend kv event contract by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.19.0...v0.19.1

## [0.19.0] - 2026-08-06 01:47:37

### ✅ Testing

- **e2e:** Cover Allow LAN persistence by @MFSGA

- **e2e:** Add minimal Tauri desktop smoke test runner by @MFSGA

### ✨ Features

- **config:** Align Allow LAN state with core IPC by @MFSGA

- **e2e:** Add isolated embedded WebDriver build support by @MFSGA

### 🐛 Bug Fixes

- **frontend:** Resolve hook dependency warnings by @MFSGA

- **interface:** Normalize flattened profile Specta bindings by @MFSGA

- **windows:** Register system shutdown cleanup hook by @MFSGA

- **windows:** Embed common controls manifest in test artifacts by @MFSGA

### 🔨 Refactor

- **core:** Synchronize runtime resource lifecycle by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.18.2...v0.19.0

## [0.18.2] - 2026-08-01 06:51:25

### 🐛 Bug Fixes

- **scripts:** Pin service sidecars to IPC versions by @MFSGA

### 🔨 Refactor

- **interface:** Migrate shared queries to React Query by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.18.1...v0.18.2

## [0.18.1] - 2026-07-31 10:22:11

### ✨ Features

- **profiles:** Complete profile editor window by @MFSGA

### 🐛 Bug Fixes

- **profiles:** Save profile files atomically by @MFSGA

- For overflow by @MFSGA

### 🔨 Refactor

- **profiles:** Expose typed profile IPC by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.18.0...v0.18.1

## [0.18.0] - 2026-07-23 10:20:47

### ✨ Features

- **agent:** Add network diagnostics backend by @MFSGA

- **backend:** Mount ref clash websocket connector by @MFSGA

- **backend:** Add ref clash websocket actor by @MFSGA

- **backend:** Add ref clash websocket shared state by @MFSGA

- **backend:** Add ref clash websocket models by @MFSGA

- **frontend:** Align dashboard sparkline cards with ref by @MFSGA

- **frontend:** Align dashboard drag overlay with ref by @MFSGA

- **frontend:** Align dashboard context menu with ref by @MFSGA

- **frontend:** Mount ref context menu provider by @MFSGA

- **frontend:** Add ref context menu provider by @MFSGA

- **frontend:** Add ref context menu primitives by @MFSGA

- **frontend:** Align about version flow with ref by @MFSGA

- **frontend:** Add ref animated logo behavior by @MFSGA

- **frontend:** Show ref update action in header by @MFSGA

- **frontend:** Add ref update action to about route by @MFSGA

- **frontend:** Mount chimera update provider by @MFSGA

- **frontend:** Add chimera update provider by @MFSGA

- **frontend:** Align navbar target routes and labels by @MFSGA

- **frontend:** Open first proxy group from navbar by @MFSGA

- **frontend:** Align responsive navbar with ref by @MFSGA

- **interface:** Expose network agent APIs by @MFSGA

- **interface:** Align connection deletion with ref by @MFSGA

- **interface:** Expose ref clash websocket commands by @MFSGA

- **ui:** Add network assistant workspace by @MFSGA

- **ui:** Add animated tabs component by @MFSGA

### 🐛 Bug Fixes

- **dev:** Restore dev:diff startup by @MFSGA

- **frontend:** Align dashboard save action with ref by @MFSGA

- **frontend:** Align dashboard grid spacing with ref by @MFSGA

- **frontend:** Normalize remote profile options by @MFSGA

### 🔨 Refactor

- **frontend:** Align dashboard utils imports with ref by @MFSGA

- **frontend:** Align update provider with ref flow by @MFSGA

- **frontend:** Align appimage hook with ref interface by @MFSGA

- **frontend:** Align header action modules with ref by @MFSGA

- **frontend:** Map ref utils to chimera utils by @MFSGA

- **interface:** Use ref clash websocket context by @MFSGA

- **interface:** Align clash connections hook with ref by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.17.2...v0.18.0

## [0.17.2] - 2026-07-16 11:15:41

### ✨ Features

- **header:** Add settings actions menu by @MFSGA

- **profiles:** Add profile detail and editor pages by @MFSGA

- **profiles:** Add profile editing IPC by @MFSGA

- **profiles:** Build profile list management page by @MFSGA

- **profiles:** Add profile management IPC by @MFSGA

- **ui:** Add profile form controls by @MFSGA

- Use menu by @MFSGA

- Use header by @MFSGA

- Add the correct route by @MFSGA

### 🐛 Bug Fixes

- Revert the update by @MFSGA

### 💅 Styling

- Fix prettier formatting by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.17.1...v0.17.2

## [0.17.1] - 2026-07-02 07:55:35

### 🐛 Bug Fixes

- **deps:** Update the typescript deps by @MFSGA

- **scss:** For better css settings by @MFSGA

- **shiki:** For better call shiki by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.17.0...v0.17.1

## [0.17.0] - 2026-06-28 15:11:44

### 🐛 Bug Fixes

- **bindings:** Update fmt for bindings by @MFSGA

- Update the utils version by @MFSGA

- Update the use-profile hook by @MFSGA

- Update the translation by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.16.3...v0.17.0

## [0.16.3] - 2026-06-28 13:24:39

### ✨ Features

- **download:** Use new download mod by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.16.2...v0.16.3

## [0.16.2] - 2026-06-23 13:56:42

### ✨ Features

- **interface:** Add provider IPC hooks and HTTP API methods by @MFSGA

- **providers:** Add main providers page with sidebar navigation by @MFSGA

- **providers:** Add proxy and rule provider detail pages by @MFSGA

- **providers:** Add internal module helpers by @MFSGA

- **ui:** Add Card and LinearProgress UI components by @MFSGA

### 🐛 Bug Fixes

- **deps:** Update rust crate nanoid to 0.5.0 by @renovate-bot

- **deps:** Update tauri packages by @renovate-bot

- **deps:** Update dependency react-use to v17.6.1 by @renovate-bot

- **deps:** Update tanstack-query monorepo to v5.101.0 by @renovate-bot

- **start:** Get the correct config when start gui in service mode by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.16.1...v0.16.2

## [0.16.1] - 2026-06-19 06:56:59

### 🐛 Bug Fixes

- Test for publish by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.16.0...v0.16.1

## [0.16.0] - 2026-06-19 06:00:49

### ✨ Features

- **clash_api:** For better type safe by @MFSGA

- **i18n:** Update entry points to use inlang/paraglide by @MFSGA

- **lintstaged:** Optimize lintstage by @MFSGA

- **main:** Wire new main UI routes by @MFSGA

- **main:** Add settings navigation layout by @MFSGA

- **main:** Add profiles proxies and rules pages by @MFSGA

- **main:** Add connections and logs pages by @MFSGA

- **main:** Add dashboard widget grid by @MFSGA

- **navbar:** Support navigate to legacy ui by @MFSGA

- **outlet:** Keep align with ref by @MFSGA

- **oxlint:** Use oxlint instead of eslint by @MFSGA

- **providers:** Add the Sidebar in Layout by @MFSGA

- **providers:** Prepare for rule providers by @MFSGA

- **providers:** Add the route and show basic text by @MFSGA

### 🐛 Bug Fixes

- **ci:** Used the incorrect repository name by @MFSGA

- **deps:** Update radix-ui-primitives monorepo by @renovate-bot

- **frontend:** Adapt UI to generated interface types by @MFSGA

- **frontend:** Adapt monaco-editor imports for v0.55.1 by @MFSGA

- **i18n:** Validate the new plan inlang by @MFSGA

- **theme:** Solve the theme issue by @MFSGA

### 🔨 Refactor

- **i18n:** Migrate baseDialog in @chimera/ui from react-i18next to hardcoded strings by @MFSGA

- **i18n:** Migrate page files from react-i18next to inlang/paraglide by @MFSGA

- **i18n:** Migrate remaining components from react-i18next to inlang/paraglide by @MFSGA

- **i18n:** Migrate setting components from react-i18next to inlang/paraglide by @MFSGA

- **i18n:** Migrate logs components from react-i18next to inlang/paraglide by @MFSGA

- **i18n:** Migrate profiles components from react-i18next to inlang/paraglide by @MFSGA

- **i18n:** Migrate dashboard components from react-i18next to inlang/paraglide by @MFSGA

- **i18n:** Migrate connections components from react-i18next to inlang/paraglide by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.15.4...v0.16.0

## [0.15.4] - 2026-06-05 18:25:08

### ✨ Features

- **ci:** To support alpha workflow by @MFSGA

- **nightly:** Use deno script by @MFSGA

- **prepare-nightly:** Add the script and used in the workflow by @MFSGA

- **updater:** Add deno compilerOptions and use semver by @MFSGA

- **workflow:** Fix for nsis by @MFSGA

### 🐛 Bug Fixes

- **ci:** Skip fixed webview updater when not built by @MFSGA

- **renovate:** Update the renovate settings and workflow by @MFSGA

- For deno by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.15.3...v0.15.4

## [0.15.3] - 2026-06-04 09:48:24

### ✨ Features

- Optimize animation effect by @MFSGA

- Update the react version and router version and vite config by @MFSGA

### 🐛 Bug Fixes

- **maximum:** Solve the constant maximum depth issue by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.15.2...v0.15.3

## [0.15.2] - 2026-06-03 17:12:30

### 🐛 Bug Fixes

- **build:** Update the pnpm process by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.15.1...v0.15.2

## [0.15.1] - 2026-06-03 16:44:17

### 🐛 Bug Fixes

- **ci:** For workflow by @MFSGA

- **ci:** Stabilize generated frontend lint by @MFSGA

- **ci:** Ignore generated paraglide output by @MFSGA

- **daily:** Support the version by @MFSGA

- **style:** Fix the style error by @MFSGA

- **tun:** For linux tun mode by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.15.0...v0.15.1

## [0.15.0] - 2026-06-02 02:45:44

### ✨ Features

- **LanguageProvider:** Use inlang as new i18n method by @MFSGA

- **css:** Add CustomCssProvider by @MFSGA

- **root:** Add BlockTaskProvider component by @MFSGA

- **storage:** Complete command clear_storage and support event StorageValueChangedEvent by @MFSGA

- **storage:** Complete command get_all_storage_items by @MFSGA

- **theme:** Add ExperimentalThemeProvider by @MFSGA

- **ui:** For simple main window ui by @MFSGA

- **ui:** Support create main window command but not work well by @MFSGA

- **ui:** Prepare for new main ui by @MFSGA

### 🐛 Bug Fixes

- **lint:** Delete a rule for deno by @MFSGA

- **main:** Support for exiting from a window by @MFSGA

- **tun:** Allow for setting custom fake-ip-range by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.14.1...v0.15.0

## [0.14.1] - 2026-05-21 08:32:19

### ✨ Features

- **HealthPanel:** Support in DashBoard by @MFSGA

### 🐛 Bug Fixes

- **tun:** Do mot support gateway in tun mod by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.14.0...v0.14.1

## [0.14.0] - 2026-05-18 03:50:20

### ✨ Features

- **proxies:** Keep align with legacy by @MFSGA

- **proxies:** Support lighten_animation_effects field by @MFSGA

- **proxies:** Optimize the display by @MFSGA

- **settings:** Support ProxiesSelectorMode in tray menu by @MFSGA

- **web_ui_list:** Add web_ui_list display by @MFSGA

### 🐛 Bug Fixes

- **clash-web:** Fix the import issue by @MFSGA

- **render:** Recover by @MFSGA

- **type:** Solve type problem by @MFSGA

- Add the clash field support by @MFSGA

- Optimize for type by @MFSGA

- Stabilize legacy route transitions by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.13.3...v0.14.0

## [0.13.3] - 2026-05-12 06:33:19

### 🐛 Bug Fixes

- **config-check:** Solve the permission issue in linux by @MFSGA

- **notice:** Add a basic permission for notification by @MFSGA

- **transition:** For react render maximum depth issue by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.13.2...v0.13.3

## [0.13.2] - 2026-05-09 09:02:07

### 🐛 Bug Fixes

- **connection:** Optimize the unmount process by @MFSGA

- **route:** Help unmount the stale route by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.13.1...v0.13.2

## [0.13.1] - 2026-05-08 09:03:08

### 🐛 Bug Fixes

- **Connection:** Recover FloatingButton by @MFSGA

- **Connection:** Recover mountTable logic by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.13.0...v0.13.1

## [0.13.0] - 2026-05-08 07:38:15

### ✨ Features

- **LogPage:** Optimize relay selector operation about loglevel by @MFSGA

- **LogPage:** Keep align with ref legacy LogPage by @MFSGA

- **Setting:** Add a new GithubIcon by @MFSGA

- **collect_envs:** Support feedback icon by @MFSGA

- **collect_envs:** Support collect_envs by @MFSGA

- Support bug report by @MFSGA

- Upgrade mui to 9.x by @MFSGA

- Upgrade vite to 8.x by @MFSGA

### 🐛 Bug Fixes

- Upgrade pnpm to 11 for build by @MFSGA

- For workflow build in macos by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.12.0...v0.13.0

## [0.12.0] - 2026-05-03 10:15:32

### ✨ Features

- **chimera:** Add ref ui button infrastructure by @MFSGA

- **settings:** Reorganize legacy setting cards by @MFSGA

- **settings:** Align system proxy card by @MFSGA

- Support collect_logs and set_custom_app_dir get_custom_app_dir by @MFSGA

- Support for random port by @MFSGA

### 🐛 Bug Fixes

- **chimera:** Type proxy mode switch values by @MFSGA

- **interface:** Align proxy mode guard with ref by @MFSGA

- Correct the translation by @MFSGA

- Correct the translate by @MFSGA

- Help greener to use by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.11.3...v0.12.0

## [0.11.3] - 2026-04-26 11:23:32

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.11.2...v0.11.3

## [0.11.2] - 2026-04-24 08:59:26

### 🐛 Bug Fixes

- For linux compile by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.11.1...v0.11.2

## [0.11.1] - 2026-04-24 07:44:03

### ✨ Features

- Support auto-launch by @MFSGA

### 🐛 Bug Fixes

- For correct url api interface by @MFSGA

- For correct config by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.11.0...v0.11.1

## [0.11.0] - 2026-04-17 04:37:22

### 🐛 Bug Fixes

- Set the right order for release by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.10.3...v0.11.0

## [0.10.2] - 2026-04-17 03:12:17

### 🐛 Bug Fixes

- **release:** For workflow by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.10.1...v0.10.2

## [0.10.1] - 2026-04-17 02:42:33

### ✨ Features

- **service:** Support service mode for linux user by @MFSGA

### 🐛 Bug Fixes

- **display:** Fix some word issue by @MFSGA

- **release:** Set for auto release by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.10.0...v0.10.1

## [0.10.0] - 2026-04-15 07:12:52

### ✨ Features

- **script:** Set for macos by @MFSGA

- **workflow:** Support macos release by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.9.8...v0.10.0

## [0.9.3] - 2026-04-08 12:15:46

### 🐛 Bug Fixes

- Workflow by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.9.2...v0.9.3

## [0.9.2] - 2026-04-08 12:08:25

### ✨ Features

- **ProxyItem:** Support more option in proxies page by @MFSGA

- **workflow:** Support auto release by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.9.1...v0.9.2

## [0.9.1] - 2026-04-08 11:13:10

### ✨ Features

- **app:** Migrate the MutationProvider by @MFSGA

- **deeplink:** Support the frontend for profile by @MFSGA

- **deeplink:** Support the backend by @MFSGA

- **docs:** Optimize the readme by @MFSGA

- **layout:** Refactor root component by @MFSGA

- **layout:** Use the latest layout by @MFSGA

- **mutation:** Add the comp in interface by @MFSGA

- **notice:** Prepare to support deeplink by @MFSGA

- **profile:** Keep align with ref and mainly use clipboard plugin by @MFSGA

- **profile:** Keeo align with the remote by @MFSGA

- **profile:** Optimize for quick-iimport by @MFSGA

- **profile:** Support update patch create delete profile by @MFSGA

- **profile:** Add the basic chain support: just the ui by @MFSGA

- **profile:** Add new profile button by @MFSGA

- **service:** Replace ipc by @MFSGA

- **service:** Prepare for service by @MFSGA

- **settings:** Support to change to legacy ui by @MFSGA

- **tun:** Optimize for dns by @MFSGA

- **ui:** Support breakpoint by @MFSGA

### 🐛 Bug Fixes

- Support macos by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.9.0...v0.9.1

## [0.9.0] - 2026-04-01 02:23:37

### ✨ Features

- **check:** Prepare the resources by @MFSGA

- **replace_core:** For the later update in ubuntu by @MFSGA

- **setting:** Support base by @MFSGA

- **tray:** Refactor the menu logic by @MFSGA

- **tray:** Optimize the exit process by @MFSGA

- **tray:** Support i18n by @MFSGA

- **tray:** Support basic tray operation by @MFSGA

- **tun:** Adapter for chimera_client tun conf by @MFSGA

- **update:** Support update by @MFSGA

### 🐛 Bug Fixes

- Solve the update error by @MFSGA

- Solve the comiple error by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.8.4...v0.9.0

## [0.8.4] - 2026-03-17 01:29:50

### 🐛 Bug Fixes

- Add the linux platform support by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.8.3...v0.8.4

## [0.8.3] - 2026-03-16 15:17:29

### ✨ Features

- **config:** Patch config by @MFSGA

### 🐛 Bug Fixes

- **config:** For IClashTemp patch_config save_config optimized to guaranted non Null by @MFSGA

- **resources:** For first time load resources by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.8.2...v0.8.3

## [0.8.2] - 2026-03-16 09:08:56

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.8.1...v0.8.2

## [0.8.1] - 2026-03-16 03:09:16

### 🐛 Bug Fixes

- **resource:** For pnpm check script by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.8.0...v0.8.1

## [0.8.0] - 2026-03-15 13:17:59

### ✨ Features

- **ConnectionDetailDialog:** Add the detail dialog by @MFSGA

- **CoreState:** Add a new component ServiceShortcuts by @MFSGA

- **LogPage:** Optimize the log item by @MFSGA

- **LogPage:** Optimize the log item by @MFSGA

- **LogPage:** Support logpage by @MFSGA

- **PageTransition:** Fix the x-scroll bug by @MFSGA

- **ProxyShortcuts:** Support ProxyShortcuts display by @MFSGA

- **Sysopt:** Reset sysopt successfully by @MFSGA

- **check:** Add a new core type by @MFSGA

- **connections:** Add the ClashWSProvider as the data provider 3 by @MFSGA

- **connections:** Complete the front main page view 2 by @MFSGA

- **connections:** Add the backend storage support 1 by @MFSGA

- **interface:** Expose window state ipc bindings by @MFSGA

- **profiles:** Add the runtime diff viewer 24 by @MFSGA

- **profiles:** Add the runtime icon 23 by @MFSGA

- **profiles:** Complete the main features of ProfileDialog for view the configuration 22 by @MFSGA

- **profiles:** Add the cmd read_profile_file save_profile_file 21 by @MFSGA

- **profiles:** Add the cmd update_profile 20 by @MFSGA

- **rule:** Optimize rule item by @MFSGA

- **rule:** Support rule page by @MFSGA

- **service:** Keep with the original impl by @MFSGA

- **service:** Support commands and codes support by @MFSGA

- **service:** Optimize ServerManualPromptDialog by @MFSGA

- **service:** Add the ServerManualPromptDialogWrapper and ServiceStatusControl by @MFSGA

- **service:** Add the service frontend view by @MFSGA

- **service:** Support a new binary file for service by @MFSGA

- **service:** Prepare the bin file by @MFSGA

- **tauri:** Add managed legacy window lifecycle by @MFSGA

- **tun:** Optimize the process for tun settings by @MFSGA

- **tun:** Add tun support by @MFSGA

- **utils:** Add a new utils crate by @MFSGA

- Support full operation of LayoutControl by @MFSGA

- Optimize the deps in install by @MFSGA

- Add ref project by @MFSGA

- Beautify the style for grouplist by @MFSGA

### 🐛 Bug Fixes

- **ClashWSProvider:** Optimize the provider by @MFSGA

- **Sysopt:** Sysopt initialized correctly by @MFSGA

- **check:** Changed the clash-rs-alpha name by @MFSGA

- **deps:** Update dependency @tauri-apps/plugin-dialog to v2.6.0 by @renovate-bot

- **deps:** Update dependency @tauri-apps/plugin-opener to v2.5.3 by @renovate-bot

- **deps:** Update material-ui monorepo to v7.3.7 by @renovate-bot

- **deps:** Update dependency i18next to v25.8.0 by @renovate-bot

- **deps:** Update dependency @tanstack/react-query to v5.90.16 by @renovate-bot

- **deps:** Update dependency react-i18next to v16 by @renovate-bot

- **deps:** Update dependency jotai to v2.16.1 by @renovate-bot

- **import:** Solve the updated field bug when import remote file by @MFSGA

- **workflow:** Update the version by @MFSGA

- Add the vite-tsconfig-paths to fix vite alias error by @MFSGA

### 📚 Documentation

- Add project agent guidance by @MFSGA

---

## New Contributors

- @github-actions[bot] made their first contribution

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.7.0...v0.8.0

## [0.7.0] - 2025-12-24 09:07:29

### ✨ Features

- **change_clash_core:** Support the change_clash_core cmd 3 by @MFSGA

- **change_clash_core:** Support the change_clash_core cmd 1 by @MFSGA

- **prxoies_page:** Optimize the view for the page by @MFSGA

- **resolve_core_version:** Support the resolve_core_version cmd 2 by @MFSGA

- **window:** Support right size fow window by @MFSGA

### 🐛 Bug Fixes

- **deps:** Update dependency i18next to v25.7.3 by @renovate-bot

- **deps:** Update material-ui monorepo to v7.3.6 by @renovate-bot

- **deps:** Update react monorepo to v19.2.3 by @renovate-bot

- **deps:** Update dependency @tanstack/react-query to v5.90.12 by @renovate-bot

- **deps:** Update react monorepo by @renovate-bot

- **deps:** Update dependency jotai to v2.15.2 by @renovate-bot

- **deps:** Update react monorepo by @renovate-bot

- **prettier:** Fix the dep problem in prettier by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.6.2...v0.7.0

## [0.6.2] - 2025-11-10 12:08:35

### ✨ Features

- **css:** Support CssBaseline by @MFSGA

- **i18n:** Validate the change changeLanguage function by @MFSGA

- Prepare for clash-rs core by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.6.1...v0.6.2

## [0.6.1] - 2025-11-10 02:40:39

### ✨ Features

- **i18n:** Prepare to change lanuage 2 by @MFSGA

- **theme:** Add the ThemeModeProvider for frontend 1 by @MFSGA

- Support language in Iverge and user interface by @MFSGA

### 🐛 Bug Fixes

- **deps:** Update dependency @tanstack/react-query to v5.90.7 by @renovate-bot

- **deps:** Update dependency jotai to v2.15.1 by @renovate-bot

- **theme:** Fix the heme.vars.palette error 2 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.6.0...v0.6.1

## [0.6.0] - 2025-11-02 17:33:16

### ✨ Features

- **ProxyPage:** Complete the select_proxy command 7 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.5.4...v0.6.0

## [0.5.4] - 2025-11-02 08:17:44

### ✨ Features

- **ProxyPage:** Complete the NodeList component for frontend 6 by @MFSGA

- **ProxyPage:** Complete the GroupList component for frontend 5 by @MFSGA

- **ProxyPage:** Complete the SidePage component for frontend 4 by @MFSGA

- **ProxyPage:** Complete the get_proxies command 3 by @MFSGA

- **ProxyPage:** Add get_proxies select_proxy commands and useClashProxies 2 by @MFSGA

- **ProxyPage:** Add the patch_clash_config command and relative interface in the frontend 1 by @MFSGA

### 🐛 Bug Fixes

- **deps:** Update dependency ofetch to v1.5.1 by @renovate-bot

- **deps:** Update tailwindcss monorepo to v4.1.16 by @renovate-bot

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.5.3...v0.5.4

## [0.5.3] - 2025-11-01 10:09:56

### ✨ Features

- **check_update:** Can open the update dialog repeatly and support release notes 7 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.5.2...v0.5.3

## [0.5.2] - 2025-11-01 09:13:35

### ✨ Features

- **check_update:** Update the style for UpdaterDialog 6 by @MFSGA

- **cleanup_processes:** Complete the frontend component 7 by @MFSGA

- **cleanup_processes:** Complete the command 6 by @MFSGA

### 🐛 Bug Fixes

- **deps:** Update dependency i18next to v25.6.0 by @renovate-bot

- **deps:** Update dependency dayjs to v1.11.19 by @renovate-bot

- **deps:** Update dependency @tauri-apps/plugin-process to v2.3.1 by @renovate-bot

- **deps:** Update dependency ahooks to v3.9.6 by @renovate-bot

- **deps:** Update material-ui monorepo to v7.3.4 by @renovate-bot

- **deps:** Update dependency react-i18next to v15.7.4 by @renovate-bot

- **deps:** Update dependency @tauri-apps/plugin-opener to v2.5.2 by @renovate-bot

- **deps:** Update dependency @tauri-apps/plugin-dialog to v2.4.2 by @renovate-bot

- **deps:** Update dependency @tanstack/react-query to v5.90.5 by @renovate-bot

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.5.1...v0.5.2

## [0.5.1] - 2025-10-31 13:31:15

### 🐛 Bug Fixes

- **deps:** Update dependency jotai to v2.15.0 by @renovate-bot

- **deps:** Update dependency ofetch to v1.5.0 by @renovate-bot

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.5.0...v0.5.1

## [0.5.0] - 2025-10-31 10:36:09

### ✨ Features

- **check_update:** Complete the frontend 5 by @MFSGA

- **check_update:** Complete the backend command 2 by @MFSGA

- **check_update:** Prepare for the command 1 by @MFSGA

- **is_appimage:** Add the command for check_update 3 by @MFSGA

- **open_that:** Add the command for check_update 4 by @MFSGA

### 🐛 Bug Fixes

- **deps:** Update react monorepo by @renovate-bot

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.4.0...v0.5.0

## [0.4.0] - 2025-10-31 07:45:19

### ✨ Features

- **AppHandle:** Handle the RunEvent by @MFSGA

### 🐛 Bug Fixes

- **deps:** Pin dependencies by @renovate-bot

- **renovate:** Indicate the specific version by @MFSGA

---

## New Contributors

- @renovate-bot made their first contribution

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.3.0...v0.4.0

## [0.3.0] - 2025-10-30 14:52:38

### ✨ Features

- **patch_verge_config:** Optimize enhance and patch_profiles_config for changing profile 26 by @MFSGA

### 🐛 Bug Fixes

- **renovate:** Fix the renovate settings by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.2.4...v0.3.0

## [0.2.4] - 2025-10-28 15:23:01

### ✨ Features

- **patch_verge_config:** Patch_verge -> update_core_config completed 25 by @MFSGA

- **patch_verge_config:** Optimize the workflow 24 by @MFSGA

- **patch_verge_config:** Backend patch_verge -> update_core_config completed 23 by @MFSGA

- **patch_verge_config:** Frontend ProfileItem -> handleSelect completed 22 by @MFSGA

- **patch_verge_config:** Add frontend ProfileItem components 21 by @MFSGA

- **patch_verge_config:** Set the permission for notification.ts 19 by @MFSGA

- **patch_verge_config:** Import_profile -> patch_profiles_config 18 by @MFSGA

- **patch_verge_config:** Optimize user_agent in RemoteProfileOptions ipc::patch_profiles_config 17 by @MFSGA

- **resolve_setup:** Init_config launch core 1 by @MFSGA

### 🐛 Bug Fixes

- **i18n:** Use the t for i18n by @MFSGA

- **i18n:** Use the t for i18n by @MFSGA

- **patch_verge_config:** Fix macos compiler error because of feat 14 by @MFSGA

- Fix the lint and build workflow by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.2.3...v0.2.4

## [0.2.3] - 2025-10-23 15:58:10

### ✨ Features

- **patch_verge_config:** Optimize patch_verge and enable system_proxy feature completed 16 by @MFSGA

- **patch_verge_config:** Patch_verge -> run_core and patch_verge completed 15 by @MFSGA

- **patch_verge_config:** Patch_verge -> run_core completed 14 by @MFSGA

- **patch_verge_config:** Config::generate completed 13 by @MFSGA

- **patch_verge_config:** Enhance enhance merge_profiles merge_profiles completed 12 by @MFSGA

- **patch_verge_config:** Enhance -> process_chain completed 11 by @MFSGA

- **patch_verge_config:** Enhance -> convert_uids_to_scripts completed 10 by @MFSGA

- **patch_verge_config:** Enhance -> convert_uids_to_scripts completed 9 by @MFSGA

- **patch_verge_config:** Enhance -> current_mappings completed 8 by @MFSGA

- **patch_verge_config:** Optimize enhance 7 by @MFSGA

- **patch_verge_config:** Generate -> enhance add IClashTemp to be used for the core 6 by @MFSGA

- **patch_verge_config:** Prepare to support enhance 5 by @MFSGA

- **patch_verge_config:** Support enable_service_mode 4 by @MFSGA

- **patch_verge_config:** Use CoreManager and RunType to provide same abstract interface 3 by @MFSGA

- **patch_verge_config:** Patch_verge -> get_ipc_state finished 2 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.2.2...v0.2.3

## [0.2.2] - 2025-10-22 12:13:23

### ✨ Features

- **get_verge_config:** Completed the backend cmd 1 by @MFSGA

- **patch_verge_config:** Completed the VergePatch macro 1 by @MFSGA

- **specta:** Support TypeScript binding by @MFSGA

### 🐛 Bug Fixes

- Add the member in IVerge for patch_verge_config by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.2.1...v0.2.2

## [0.2.1] - 2025-10-22 07:50:31

### ✨ Features

- **settings:** Optimize the BasePage component 5 by @MFSGA

- **settings:** Completed the SystemProxyButton 4 by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.2.0...v0.2.1

## [0.2.0] - 2025-10-21

### ✨ Features

- **ProfilePage:** Add the const profiles hook 4 by @MFSGA

- **ProfilePage:** Add the RootProvider for useProfile hook 3 by @MFSGA

- **ProfilePage:** QuickImport component -> useProfile hook -> create completed by @MFSGA

- **ProfilePage:** Add QuickImport component by @MFSGA

- **SidePage:** Add BaseErrorBoundary component and react-error-boundary package 2 by @MFSGA

- **check:** Download clash-meta successfully 6 by @MFSGA

- **check:** Add download support 5 by @MFSGA

- **get_profiles:** Complete the command 3 by @MFSGA

- **get_profiles:** Add the relative deps and basic member 2 by @MFSGA

- **import_profile:** Completed app_config_dir 19 by @MFSGA

- **import_profile:** Completed get_app_dir 18 by @MFSGA

- **import_profile:** Completed the import_profile and get the content 17 by @MFSGA

- **import_profile:** Commit the profile 16 by @MFSGA

- **import_profile:** Get the profile_id 15 by @MFSGA

- **import_profile:** Fn build_no_blocking write down the content to the specific path 14 by @MFSGA

- **import_profile:** Fn build_no_blocking get the RemoteProfile from url 13 by @MFSGA

- **import_profile:** Fn subscribe_url completed parse the resp to get opts and content 12 by @MFSGA

- **import_profile:** Fn subscribe_url parse the resp to get filename 11 by @MFSGA

- **import_profile:** Fn subscribe_url parse the resp to get extra 10 by @MFSGA

- **import_profile:** Fn subscribe_url get the client and send the req to get the resp 9 by @MFSGA

- **import_profile:** Fn subscribe_url set the user_agent info 8 by @MFSGA

- **import_profile:** Add the reqwest client 7 by @MFSGA

- **import_profile:** Prepare the fn subscribe_url 6 by @MFSGA

- **import_profile:** Fn build_no_blocking -> add generate_uid support 5 by @MFSGA

- **import_profile:** Add the BuilderUpdate macro for builder pattern 4 by @MFSGA

- **import_profile:** Deal with builder pattern and relative error 3 by @MFSGA

- **import_profile:** Deal with error 2 by @MFSGA

- **import_profile:** Know more about builder pattern 1 by @MFSGA

- **init:** Init::init_config() completed and try to use clash temp config 6 by @MFSGA

- **init:** Logging::init completed and begin to use IVerge config 5 by @MFSGA

- **init:** Logging::init make the all codes compiled 4 by @MFSGA

- **init:** Implement the logging mod add the Channel and spawn a thread 3 by @MFSGA

- **init:** Implement the logging mod 2 by @MFSGA

- **init:** Implement the logging mod 1 by @MFSGA

- **publish:** Add the publish script and workflow by @MFSGA

- **settings:** Completed the TunModeButton 3 by @MFSGA

- **settings:** Optimize the SettingSystemProxy BaseCard component 2 by @MFSGA

- **settings:** Support basic settings page frame 1 by @MFSGA

- **specta_builder:** Add the demo command get_profiles 1 by @MFSGA

- **updater:** Completed the updater process by @MFSGA

- **view_profile:** Completed the command and use the vscode to open the file defaultly 2 by @MFSGA

- **view_profile:** Backend get the file 1 by @MFSGA

- Test the log mod operation and renamed by @MFSGA

- Add the react scan tools by @MFSGA

- Add the basic release workflow by @MFSGA

- Add the basic feature for build by @MFSGA

- Changed the public key by @MFSGA

- Add the updater script by @MFSGA

### 🐛 Bug Fixes

- **build:** Fix the script pnpm -r build error by @MFSGA

- **lintstage:** Add the vital devdep -- @emotion/react to solve build error by @MFSGA

- Fix the workflow for build release in windows by @MFSGA

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.0.2...v0.2.0

## [0.2.1] - 2025-10-21

---

**Full Changelog**: https://github.com/MFSGA/Chimera/compare/v0.2.0...v0.2.1
