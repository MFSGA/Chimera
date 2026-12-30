use std::sync::Arc;

use anyhow::Result;
use async_trait::async_trait;
use serde_yaml::Mapping;

use crate::extensions::{SandboxedExtensions, ScriptExtensionFactory};
use chimera_config::{
    profile::ScriptRuntime,
    runtime::executor::{ScriptExecutionError, ScriptOperation},
};
use chimera_profile_transform::Logs;

#[derive(Debug, Clone)]
pub struct ScriptRunRequest {
    pub uid: String,
    pub source: String,
    pub config: Mapping,
}

#[derive(Debug, Clone, Default)]
pub struct ScriptRunOutput {
    pub config: Mapping,
    pub logs: Logs,
}

#[async_trait]
pub trait ScriptRunner: Send + Sync {
    async fn run(&self, request: ScriptRunRequest) -> Result<ScriptRunOutput>;
}

pub struct RunnerManager {
    extensions: Arc<dyn ScriptExtensionFactory>,
    javascript: std::sync::OnceLock<Arc<dyn ScriptRunner>>,
    lua: std::sync::OnceLock<Arc<dyn ScriptRunner>>,
}

impl Default for RunnerManager {
    fn default() -> Self {
        Self::with_extensions(Arc::new(SandboxedExtensions))
    }
}

impl RunnerManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_extensions(extensions: Arc<dyn ScriptExtensionFactory>) -> Self {
        Self {
            extensions,
            javascript: Default::default(),
            lua: Default::default(),
        }
    }

    // Like ref, construct an engine adapter only after admission.
    fn get_or_init_runner(&self, runtime: ScriptRuntime) -> Result<&dyn ScriptRunner> {
        if !self.extensions.allows(runtime) {
            return Err(ScriptExecutionError::StartEngine {
                runtime,
                operation: ScriptOperation::Transform,
            }
            .into());
        }
        match runtime {
            ScriptRuntime::JavaScript => {
                if let Some(runner) = self.javascript.get() {
                    return Ok(runner.as_ref());
                }
                #[cfg(feature = "javascript")]
                {
                    Ok(self
                        .javascript
                        .get_or_init(|| Arc::new(crate::quickjs::JSRunner::new()))
                        .as_ref())
                }
                #[cfg(not(feature = "javascript"))]
                {
                    Err(ScriptExecutionError::StartEngine {
                        runtime,
                        operation: ScriptOperation::Transform,
                    }
                    .into())
                }
            }
            ScriptRuntime::Lua => {
                if let Some(runner) = self.lua.get() {
                    return Ok(runner.as_ref());
                }
                #[cfg(feature = "lua")]
                {
                    Ok(self
                        .lua
                        .get_or_init(|| Arc::new(crate::lua::LuaRunner::new()))
                        .as_ref())
                }
                #[cfg(not(feature = "lua"))]
                {
                    Err(ScriptExecutionError::StartEngine {
                        runtime,
                        operation: ScriptOperation::Transform,
                    }
                    .into())
                }
            }
        }
    }

    pub async fn run(
        &self,
        runtime: ScriptRuntime,
        request: ScriptRunRequest,
    ) -> Result<ScriptRunOutput> {
        let runner = self.get_or_init_runner(runtime)?;
        runner.run(request).await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn with_runner(self, runtime: ScriptRuntime, runner: Arc<dyn ScriptRunner>) -> Self {
        let target = match runtime {
            ScriptRuntime::JavaScript => &self.javascript,
            ScriptRuntime::Lua => &self.lua,
        };
        assert!(
            target.set(runner).is_ok(),
            "test runner already initialized"
        );
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Denied;
    impl ScriptExtensionFactory for Denied {
        fn allows(&self, _: ScriptRuntime) -> bool {
            false
        }
    }

    #[tokio::test]
    async fn denied_runtime_fails_with_typed_error() {
        let manager = RunnerManager::with_extensions(Arc::new(Denied));
        let error = manager
            .run(
                ScriptRuntime::JavaScript,
                ScriptRunRequest {
                    uid: "sj-missing".into(),
                    source: "export default (config) => config".into(),
                    config: Mapping::new(),
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(
            error.downcast_ref::<ScriptExecutionError>(),
            Some(ScriptExecutionError::StartEngine {
                runtime: ScriptRuntime::JavaScript,
                operation: ScriptOperation::Transform,
            })
        ));
    }
}

#[cfg(feature = "boa")]
mod boa {
    use super::*;
    use chimera_config::runtime::executor::{ScriptExecutionContext, StepLogEntry};
    use std::path::{Path, PathBuf};
    /// Where the JavaScript runner keeps the modules it runs and the modules it
    /// downloads.
    #[derive(Debug, Clone)]
    pub struct ScriptDirs {
        /// Module root the script's relative imports resolve against. The script
        /// itself runs from memory; nothing is written here.
        pub scripts: PathBuf,
        /// Cache of the modules scripts import over HTTP.
        pub cache: PathBuf,
    }

    impl ScriptDirs {
        /// Uses the supplied module root and HTTP module cache paths.
        pub fn new(scripts: PathBuf, cache: PathBuf) -> Self {
            Self { scripts, cache }
        }

        /// Places the module root and cache in separate directories under `root`.
        pub fn under(root: &Path) -> Self {
            Self {
                scripts: root.join("scripts"),
                cache: root.join("cache"),
            }
        }
    }

    /// Everything a script logs goes to `logs`, including what it logged before
    /// failing.
    #[cfg(any(feature = "javascript", feature = "lua"))]
    #[async_trait]
    pub trait Runner: Send + Sync {
        #[allow(dead_code)]
        /// Process profiles by script file path
        async fn process(
            &self,
            mapping: Mapping,
            path: &str,
            logs: &mut Vec<StepLogEntry>,
        ) -> anyhow::Result<Mapping>;

        /// Honey replacement - use in memory code str to load module and exec it!
        /// It might not be implemented - due to some embeded engine is not support.
        async fn process_honey(
            &self,
            mapping: Mapping,
            script: &str,
            logs: &mut Vec<StepLogEntry>,
        ) -> anyhow::Result<Mapping> {
            self.process_honey_with_context(
                mapping,
                script,
                &ScriptExecutionContext::default(),
                logs,
            )
            .await
        }

        async fn process_honey_with_context(
            &self,
            mapping: Mapping,
            script: &str,
            _context: &ScriptExecutionContext,
            _logs: &mut Vec<StepLogEntry>,
        ) -> anyhow::Result<Mapping>;
    }
}
#[cfg(feature = "boa")]
pub use boa::{Runner, ScriptDirs};

#[cfg(any(feature = "lua", feature = "boa"))]
mod sink {
    use chimera_config::runtime::executor::{StepLogEntry, StepLogLevel};
    use std::{cell::RefCell, rc::Rc};
    /// Collects the console output of one run. The engine's console callbacks
    /// hold clones; the runner drains it into the caller's logs once the run
    /// ends, whether the script succeeded or not.
    #[derive(Debug, Clone, Default)]
    pub struct ConsoleSink(Rc<RefCell<Vec<StepLogEntry>>>);

    impl ConsoleSink {
        /// Appends an entry to this execution's console output.
        pub fn push(&self, level: StepLogLevel, message: String) {
            use crate::console::{
                SCRIPT_LOG_ENTRY_LIMIT, SCRIPT_LOG_LIMIT_WARNING, truncate_script_log_message,
            };
            let mut logs = self.0.borrow_mut();
            if logs.len() >= SCRIPT_LOG_ENTRY_LIMIT {
                return;
            }
            if logs.len() == SCRIPT_LOG_ENTRY_LIMIT - 1 {
                logs.push(StepLogEntry::new(
                    StepLogLevel::Warn,
                    SCRIPT_LOG_LIMIT_WARNING,
                ));
            } else {
                logs.push(StepLogEntry::new(
                    level,
                    truncate_script_log_message(message),
                ));
            }
        }

        /// Drains the collected entries in their original order.
        pub fn take(&self) -> Vec<StepLogEntry> {
            std::mem::take(&mut self.0.borrow_mut())
        }
    }
}
#[cfg(any(feature = "lua", feature = "boa"))]
pub use sink::ConsoleSink;
