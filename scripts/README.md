# Chimera repository scripts

The `prepare:check` command verifies and prepares the binaries required for the desktop build. From the repository root, use `pnpm run prepare:check` (Node.js 24). It may download resources or replace sidecars; do not run it against a live installation merely to execute unit tests.

The other available verification tasks are `pnpm run typecheck:prepare`, `pnpm run test:prepare:node`, and `pnpm run test:manifest`. The existing Deno test catalog is retained during the remaining scripts migration.

`pnpm test:manifest` and `pnpm test:release-preflight` use the frozen Deno lock in `scripts/src/ci/`. Keep the config away from `scripts/package.json` so pnpm owns the npm dependencies. After a deliberate JSR import change, regenerate the test lock with `deno install --lockfile-only --frozen=false --config scripts/src/ci/deno.jsonc --entrypoint scripts/src/ci/release-preflight_test.ts scripts/github-api_test.ts` and run both commands. The packaging tools in `scripts/deno/` keep their separate configuration.

## CI changed-path classification: Node.js upstream alignment

The Changes job runs `pnpm run check:changed-parts "$BASE"`. As in `ref/scripts/src/ci/changed-parts.ts` at `beddab478`, the pnpm lockfile and workspace configuration select frontend and script checks. Dependency manifests and the lockfile also select the independent credits check. A change to the root package selects all parts by default because both Tauri and the CLI embed its version. The classifier compares committed Git blobs and narrows this rule only for JS dependency edits that leave the Tauri CLI, scripts, version and package metadata unchanged. Missing or invalid inputs retain backend coverage. Changes to bindings, Rust, runtime pins or other backend inputs still select the backend, including in a mixed diff.

Chimera keeps `tauri-e2e/**` in the frontend and checks the self-hosted Renovate configuration with the scripts suite. Run `pnpm test:changed-parts`, `pnpm test:ci-workflows`, and `pnpm typecheck:ci`. The tests cover real temporary Git histories, fallback to all parts, exact `GITHUB_OUTPUT`, workflow expressions and a local Renovate report fixture. The scripts matrix runs on three platforms. Windows desktop E2E is independent of path classification.

The Rust bindings check invokes Prettier. Changing its configuration, formatter or plugins retains the backend checks. Reverting the CI and Renovate changes restores the previous classification and scheduling policy. Recover any manually edited dependency branch separately from its backup.

## Data-slot generator: Node.js upstream migration

**Reference:** `ref/scripts/src/generate/extract-data-slots.ts` at `ref@a01c6e3e8`. **Risk:** L1 for the script migration; regenerating production output is a separate behavior-changing action.

- The public `pnpm run generate:data-slots` task now invokes Node.js 24. The implementation now lives at `scripts/src/generate/extract-data-slots.ts`; the root task name stays unchanged.
- Use upstream `node:fs/promises`, `node:path` and `shared/repo-paths.ts`. The only implementation substitution is Node 24's built-in `glob` instead of upstream `globby`, avoiding a new dependency and changes to the pre-existing dirty lockfile.
- Preserve the Chimera-specific `frontend/chimera/src/**/*.tsx` scan scope, exact double-quoted `data-slot` match, sort/deduplication, output path and generated source banner. Do **not** silently widen to the upstream `frontend/*/src/**/*.tsx` glob or `frontend/nyanpasu/` output path.
- `pnpm run test:data-slots` uses disposable fixture directories to verify the filtering, deduplication, ordering and byte-exact generator output. `pnpm run typecheck:data-slots` checks the Node entry and tests; both are included in the cross-platform `test_prepare` scripts matrix.
- **Existing generated file is intentionally not rewritten:** `frontend/chimera/src/generated/data-slots.gen.ts` contains roughly 22 entries, while the current TSX sources already contain roughly 446 distinct double-quoted slots. This apparent pre-existing stale generated artifact needs an independent impact review because the generated list affects custom CSS and Monaco suggestions. Tests use temporary directories; no production artifact was regenerated.

**Rollback:** revert the generator, its Node tests and scoped TS config, root scripts and corresponding CI test steps. Preserve unrelated worktree changes, including `pnpm-lock.yaml`, `ref/` and the current generated TS file.

## Manifest resolver and generator: Node.js upstream alignment

**Reference:** `ref/scripts/src/manifest/manifest.ts` and `ref/scripts/src/manifest/generate-latest-version.ts` at `ref@a01c6e3e8`. **Risk:** L2 for version/asset selection and L3 for associated CI maintenance workflow.

- The root `pnpm run generate:manifest:latest-version` task now invokes Node 24. The implementation now lives in `scripts/src/manifest/`; `manifest.ts` uses the already migrated shared logger and `process.env`, and the generator uses upstream Node filesystem APIs and `WORKSPACE_ROOT`.
- Preserve all **seven** existing resolver names, the complete Chimera/Clash/Mihomo architecture mapping, `manifest_version: 1`, and the JSON output contract. `ref`'s Meow resolver and reduced platform matrix are not suitable for Chimera's releases.
- Preserve the previous no-op behavior: if current versions and asset mappings are unchanged after removing `updated_at`, do not write the file. On resolver rejection, the existing manifest stays untouched. The injectable resolver and temporary `workspaceRoot` parameters in the generator exist solely for offline verification of the same production path.
- `pnpm run test:manifest:node` checks seven names, architecture mappings, successful writes, byte-stable unchanged content, timestamp updates only when needed, failure recovery, and branded Client/Alpha release metadata using mocked HTTP. `pnpm run typecheck:manifest` validates the Node 24 graph; both are wired into the cross-platform `test_prepare` CI job when scripts change.
- In `.github/workflows/daily.yml`, only the `master` job drops obsolete Deno setup; the `dev` job keeps its Deno environment because it checks out a different branch that may still run the old script. No permissions, tokens, checkout refs, push destinations, commit logic, or release behavior were changed.
- **Non-goals:** no live GitHub release fetch, no writing `manifest/version.json` during this migration, no automated update or publishing, and no replacement of Chimera Client/Service with ref's asset names.

**Rollback:** restore the two scripts, root command, scoped Node tests/tsconfig, and related CI checks. If needed, restore the `master` daily-job Deno setup. Do not reset the pre-existing `pnpm-lock.yaml`, `ref/`, or generated frontend slots.

## Nightly preparation, signing and updater manifests

The delivery scripts follow `ref@beddab47874580f81b70664d37dd92d0a626d428`. Changes to signing and publication are L3. The application, legacy UI and agent continue to use the existing application update API.

1. `pnpm prepare:nightly` records `<base>-alpha+<seven hex digits>` in the root and UI packages. The root version becomes `CHIMERA_VERSION`. NSIS keeps its numeric version, Linux keeps the RPM/DEB version, and macOS uses the application version. The CLI flags, WebView2 path and separate fixed-WebView endpoints remain available.
2. After packaging, `pnpm run sign:nightly-updater` uses the repository Tauri CLI and the prepared root version for `--app-version`. The Windows x64 and ARM64 jobs and the Linux x64 job check the resulting signature metadata. On macOS, `pnpm run check:nightly-updater:macos` inspects the renamed archive and leaves its original signature intact. All five update targets check the prepared version against the workflow commit and nightly version before uploading artifacts. Linux ARM64 produces RPM and DEB only. Stable packages keep their original signatures.
3. `pnpm updater:nightly` calls `collectUpdaterPlatforms` before changing the updater release. Each selected installer needs a nonempty signature with exactly one matching version, including the build hash. Both feeds use the same signatures. An optional leading `v` in a version is accepted. The updater still verifies signatures with the public key. Checking metadata during publication cannot establish authenticity.

The corresponding upstream files are `src/release/sign-nightly-updater.ts`, `src/updater/updater-platforms.ts`, `src/updater/updater-nightly.ts` and the Windows NSIS, Linux and macOS build workflows. Chimera uses Node 24 globbing and its existing package commands. Its Tauri v2 installers are `-setup.exe` and `.AppImage`. `matchStableUpdaterAsset` keeps the existing aliases, macOS archive names and separate fixed-WebView feed. Keep this adapter until both asset formats and endpoints converge. The strict version requirement applies to newly generated nightly manifests. Historical stable releases retain the stable publisher.

Upstream pauses legacy archive uploads with `ARCHIVE_UPLOAD_ENABLED`. Chimera enables that switch only for a configured nightly mirror. Keep the Deno adapter until the storage endpoint and its upload contract migrate together. Upstream `src/artifacts/file-server.ts` also divides by elapsed milliseconds, so recheck the zero-duration guard when migrating.

Run `pnpm test:nightly-build`, `pnpm test:updater:nightly:node`, `pnpm test:updater-manifest` and `pnpm test:ci-workflows` for offline regression coverage. The signer tests generate disposable keys. The workflow tests evaluate the checked-in expressions and invoke the credential guard with synthetic values. A production build, external mirror transfer and in-app installation require separate verification.

To roll back, revert the affected scripts, tests, package commands and workflow steps together. Verify the next candidate before replacing any published asset.

---

# Prepare resource check: Node.js upstream alignment

**Reference:** local `ref@` `5a2e2baba3bdf2c3db3b9ffe1c941ac45dfa9ba5` (unmodified).
**Base:** `master@` `e07255bb`. **Risk:** L2 (resource downloads, integrity, and sidecar placement).

## Objective and ref mapping

- Align `scripts/src/prepare/check.ts`, `download.ts`, `binaries.ts`, `progress.ts`, and `resources.ts` to upstream Node.js entrypoints and Node filesystem/process APIs while preserving Chimera-specific resource contracts.
- Reuse `ref/scripts/src/shared/` source for `command.ts`, `repo-paths.ts`, `logger.ts`, `path-exists.ts`, and `errors.ts`.
- Keep root `pnpm run prepare:check` as the public task, now invoking Node directly; add the targeted `typecheck:prepare` and `test:prepare:node` tasks.
- Keep source ownership, install destinations and existing Core/Service architecture unchanged. No updates to `ref/` or any existing `pnpm-lock.yaml` modifications.

## Necessary Chimera divergences

- Preserve `chimera-client`, `chimera-client-alpha`, `chimera-service` asset naming, release endpoints, manifest schemas, checksum URLs, and source-based version lookup. Do not copy upstream Meow or Nyanpasu Service asset list.
- Preserve `tasks.ts` and `retry.ts` specialized retry policy, including rolling Alpha 404 and bounded 408/429/5xx delays; retain Wintun verification and existing country.mmdb/geoip/geosite resources.
- Port the existing Chimera atomic sidecar installer from `scripts/deno/utils/sidecar-integrity.ts` into `scripts/src/prepare/sidecar-integrity.ts` using Node streams/filesystem; preserve checksum validation **before** installing and version-stamp write after successful installation.
- Preserve the sidecar cache policy. Unlike upstream, a version-managed Chimera target must have a valid installed binary _and_ matching version stamp. Failed download, unpack or checksum must not replace the previous installed file.
- Keep the existing Deno test suite temporarily for migration cross-checks. Node-specific tests use `node:test` and `scripts/tsconfig.prepare.json`, scoped to the migrated module graph, until the remaining scripts and tests are migrated.

## Verification and limits

- `pnpm run typecheck:prepare` checks Node 24 type-stripping compatibility of the executable modules.
- `pnpm run test:prepare:node` validates Node module entry, streamed file output, ZIP/gzip extraction, interrupted download cache preservation, checksum rejection, version-stamp success and cache reuse.
- `pnpm run test:manifest` confirms all 33 existing prepare/manifest tests still pass on Deno.
- Run `pnpm exec prettier --check` and `git diff --check` for the touched files.
- **Live CDN fetching, privileged system changes, bundled Windows/Mac/Linux application E2E and actual installer launches have not been run.** Fixtures and unit tests do not substitute for those checks.
- Rollback this task's `scripts/src/prepare/` Node adapter files, `scripts/src/shared/`, `scripts/tsconfig.prepare.json`, root package task entries and this document only. Preserve any unrelated `pnpm-lock.yaml` and `ref/` work.
