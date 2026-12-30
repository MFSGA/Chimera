# Desktop transport and binding export

L2 on `8da84409` against clean `ref@beddab47874580f81b70664d37dd92d0a626d428`. Runtime `9267c866` unchanged.

After `init_config`, preserve the migrated log level and the earlier panic hook. Port the separation in `backend/tauri/src/lib.rs::run` and `specta_export.rs`. The transport builder mounts desktop events and registers only `unified_rpc::native::call_rpc`. The schema builder is used for debug generation and tests. Both builders use the same desktop event list. The local tauri-specta rc.25 constructor used by `collect_commands!` supplies the schema collector until ref's rc.29 API is available.

Main, Legacy, Agent and E2E still consume typed commands from `frontend/interface/src/ipc/bindings.ts`. Retain one command list for those handlers and the combined schema. Route only the exact transport name to the native RPC handler. The E2E wrapper stays outside both paths. Keep the staged export and existing permissions. Retire the compatibility handler when every direct caller has migrated. Separate query and RPC package generation remains outside this port. Preserve the existing fixed-WebView distribution feeds, startup diagnostics and post-setup shutdown draining.

Run the selected tests in isolated roots from `backend`.

```sh
cargo test --offline --locked -p chimera --lib -- specta_export::tests::
```

The transport test inspects the collected commands and deep-link event without starting Tauri. The other checks compare formatted output with the checked-in interface and exercise failed formatting. Leave the ignored binding writer disabled. These checks do not exercise live IPC or native windows. Revert the Rust changes together to restore the combined builder. No persisted changes.
