# Desktop bundle and Tauri builder

L2 on `aa5c91d7`, clean `ref@beddab47874580f81b70664d37dd92d0a626d428`, runtime `9267c866`. Preserve the existing feeds, platform keys, signatures, plugin access, primary claim, and Main, Legacy, Agent and E2E entry points.

- In `backend/tauri/src/bundle.rs`, direct comparison of `resolve` and `compiled_metadata` matches ref after mapping the product environment names. Preserve the installed versus portable recovery decision and the original fixed-runtime flag.
- `setup` and `adapters/app_update.rs` use one endpoint selector with the bundle metadata and the requested channel. Standard builds use the upstream endpoint entry point. Chimera's release scripts select fixed assets in a separate manifest, so `updater_target` pins the standard key on fixed builds. Keep this difference until published manifests support ref's suffixed platform keys. No channel or release changes.
- In `lib.rs::run`, register the shared Tauri plugins in ref order and install the same page-load cancellation hook. Keep WebDriver first only in E2E builds. The opener plugin remains until `open_http_webui` no longer uses it. Plugin initialization precedes the app setup callback. Deliver the initial link, serve secondary launches, then register schemes. On startup failure retain the existing shutdown drain while partial owners stop. Keep the reported startup errors and verified backup context.

## Evidence and rollback

From `backend` with temporary application roots on macOS, all seven selected tests passed.

```sh
cargo test --offline --locked -p chimera --lib -- resolves_portable_and_fixed_webview_independently setup_injects_runtime_and_channel_feeds release_channel_selects_feeds_without_changing_fixed_target portable_incomplete_runtime_never_uses_system_webview installed_webview_fallback_configures_runtime_and_selects_fixed_update_package rpc_failure_uses_the_same_dialog_and_exit_boundary early_requests_are_coalesced_without_dropping_or_reordering_links
```

The updater fixture uses a local loopback manifest with a mock Tauri runtime. It checks package selection without installing anything. Neither real Windows WebView2, remote signatures, a live launch during setup nor desktop E2E was exercised. Revert this unit together to restore the previous initialization sequence. No data migration.
