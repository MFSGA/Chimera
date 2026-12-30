//! Exercise actual desktop child dispatch with disposable input only.
//! Legacy main must yield no manifest. The same adapter must then execute
//! scoped options/storage, contain a heap failure, and work on the next call.
#![cfg(all(desktop, feature = "script-javascript"))]

use chimera_config::{
    profile::{ProfileId, ScriptRuntime},
    runtime::{
        executor::{ScriptExecutionContext, ScriptRunner},
        value::ConfigValue,
    },
    script_storage::{
        MemoryScriptStorage, ScriptStoragePort, ScriptStorageScope, StorageAccessMode,
    },
};
use chimera_scripts::{
    ConsoleSink, EnhanceScriptRunner, ScriptDirs,
    extensions::{
        JavaScriptExtensions, JsSandboxLimits, JsSubprocessHelper, ScriptExtensionFactory,
    },
};
use serde_json::json;
use std::{path::Path, sync::Arc, time::Duration};

struct Host(Arc<MemoryScriptStorage>);
impl ScriptExtensionFactory for Host {
    fn allows(&self, r: ScriptRuntime) -> bool {
        r == ScriptRuntime::JavaScript
    }
    fn script_storage(&self) -> Option<Arc<dyn ScriptStoragePort>> {
        Some(self.0.clone())
    }
    fn javascript(&self, dir: &Path) -> boa_engine::JsResult<Option<JavaScriptExtensions>> {
        let mut limits = JsSandboxLimits::strict();
        limits.max_memory_bytes = 0;
        limits.max_duration = Duration::from_millis(750);
        let helper = JsSubprocessHelper {
            executable: env!("CARGO_BIN_EXE_chimera").into(),
            args: vec!["--internal-js-sandbox".into(), dir.to_str().unwrap().into()],
        };
        Ok(Some(
            JavaScriptExtensions::new_without_http(dir, ConsoleSink::register_javascript)?
                .with_sandbox(limits.with_subprocess_helper(helper)),
        ))
    }
}

#[test]
fn desktop_child_isolates_legacy_and_scoped_scripts() {
    let temp = tempfile::tempdir().unwrap();
    let id = ProfileId("fixture".into());
    let storage = Arc::new(MemoryScriptStorage::new());
    storage
        .set(
            &id,
            &ScriptStorageScope::Script,
            "key",
            &json!("stored"),
            StorageAccessMode::ReadWrite,
        )
        .unwrap();
    let runner =
        EnhanceScriptRunner::with_dirs(ScriptDirs::under(temp.path()), Arc::new(Host(storage)))
            .unwrap();
    let js = ScriptRuntime::JavaScript;
    assert!(
        runner
            .extract_manifest(js, "function main(config){return config}")
            .unwrap()
            .is_none()
    );
    let script = r#"import {defineTransform} from 'nyan:sdk';
      export default defineTransform({schema:{type:'object',properties:{mode:{type:'string',title:'Mode',default:'rule'}}},
      transform(ctx){return {mode:ctx.options.mode,item:ctx.storage.get('key')}}})"#;
    assert!(runner.extract_manifest(js, script).unwrap().is_some());
    let ctx = ScriptExecutionContext::transform_readonly(id, None)
        .with_options([("mode".into(), json!("global"))].into());
    let config =
        ConfigValue::try_from(serde_yaml_ng::from_str::<serde_yaml_ng::Value>("{}").unwrap())
            .unwrap();
    let run = |s: &str| runner.run_with_context(js, s, &config, &ctx, &mut vec![]);
    let error = run("function main(config){return {size:new Uint8Array(48*1024*1024).length}}")
        .unwrap_err();
    assert!(error.to_string().contains("heap budget"), "{error}");
    // A local listener accepts TCP but never responds. A detached interpreter
    // or unbounded wait would keep this call alive beyond the execution budget.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let stalled = format!(
        "import data from 'http://{}/held'; export default function main(config){{ return data; }}",
        listener.local_addr().unwrap()
    );
    let timeout = run(&stalled).unwrap_err();
    assert!(timeout.to_string().contains("timed out"), "{timeout}");
    assert_eq!(
        run(script).unwrap().to_json(),
        json!({"mode":"global","item":"stored"})
    );
}
