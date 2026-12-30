//! Desktop composition of capabilities available to profile scripts.
use std::sync::Arc;
use std::{path::Path, rc::Rc};

use chimera_config::script_storage::ScriptStoragePort;

use boa_engine::{JsResult, module::SimpleModuleLoader};
use boa_utils::module::{
    builtin::BuiltinModuleLoader,
    combine::CombineModuleLoader,
    http::{HttpModuleLoader, HttpModuleSource},
};
use chimera_scripts::ConsoleSink;
use chimera_scripts::extensions::JavaScriptExtensions;

use chimera_scripts::extensions::ScriptExtensionFactory;

pub(crate) mod http;

pub(crate) struct DesktopScriptExtensions {
    cache_dir: std::path::PathBuf,
    script_storage: Option<Arc<dyn ScriptStoragePort>>,
}

impl DesktopScriptExtensions {
    pub(crate) fn new(
        cache_dir: std::path::PathBuf,
        script_storage: Option<Arc<dyn ScriptStoragePort>>,
    ) -> Self {
        Self {
            cache_dir,
            script_storage,
        }
    }
}

impl ScriptExtensionFactory for DesktopScriptExtensions {
    fn allows(&self, _: chimera_config::profile::ScriptRuntime) -> bool {
        true
    }
    fn script_storage(&self) -> Option<Arc<dyn ScriptStoragePort>> {
        self.script_storage.clone()
    }

    fn javascript(&self, scripts_dir: &Path) -> JsResult<Option<JavaScriptExtensions>> {
        let mut limits = chimera_scripts::extensions::JsSandboxLimits::strict();
        #[cfg(desktop)]
        {
            let executable = std::env::current_exe()
                .map_err(|e| boa_engine::JsNativeError::error().with_message(e.to_string()))?;
            let cache = self.cache_dir.to_str().ok_or_else(|| {
                boa_engine::JsNativeError::error().with_message("invalid cache path")
            })?;
            limits.max_duration = std::time::Duration::from_millis(750);
            // Desktop has a Rust heap budget in the helper. A Linux GUI executable
            // already maps more than the server's total address-space budget.
            limits.max_memory_bytes = 0;
            limits =
                limits.with_subprocess_helper(chimera_scripts::extensions::JsSubprocessHelper {
                    executable,
                    args: vec!["--internal-js-sandbox".into(), cache.to_owned()],
                });
        }
        // The desktop child owns the HTTP client. The parent only inspects
        // admission and subprocess limits, and never imports script modules.
        Ok(Some(
            JavaScriptExtensions::new_without_http(scripts_dir, ConsoleSink::register_javascript)?
                .with_sandbox(limits),
        ))
    }
}

fn module_extensions(
    scripts_dir: &Path,
    source: Arc<dyn HttpModuleSource>,
) -> JsResult<JavaScriptExtensions> {
    let loader = Rc::new(CombineModuleLoader::new(
        SimpleModuleLoader::new(scripts_dir)?,
        HttpModuleLoader::new(source),
        BuiltinModuleLoader,
    ));
    Ok(JavaScriptExtensions::new(
        loader,
        ConsoleSink::register_javascript,
    ))
}

#[cfg(desktop)]
pub fn run_script_child() -> std::process::ExitCode {
    use std::time::{Duration, SystemTime};
    fn execute() -> anyhow::Result<()> {
        let cache = std::env::args_os()
            .nth(2)
            .ok_or_else(|| anyhow::anyhow!("missing cache path"))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()?;
        let source = http::CachedHttpModuleSource::new(
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::limited(5))
                .build()?,
            cache.into(),
            Duration::from_secs(60 * 60 * 24 * 30),
            Arc::new(SystemTime::now),
            runtime.handle().clone(),
        );
        chimera_scripts::js::run_sandboxed_js_stdio_with(|dir| {
            module_extensions(dir, Arc::new(source))
        })
    }
    match execute() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(_) => std::process::ExitCode::FAILURE,
    }
}
