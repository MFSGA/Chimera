//! Synchronous ScriptRunner adapter. Construct, use and drop it on the
//! blocking build worker, not a Tokio async worker.

use std::sync::Arc;

#[cfg(feature = "lua")]
use crate::lua::{create_environment, create_sandbox, install_limits, ordered_map};
use chimera_config::{
    profile::ScriptRuntime,
    runtime::{
        executor::{
            PortError, ScriptExecutionError, ScriptOperation, ScriptRunner, StepLogEntry,
            StepLogLevel,
        },
        value::ConfigValue,
    },
};
#[cfg(feature = "lua")]
use mlua::{Lua, Table, chunk::ChunkMode};

use super::runner::{RunnerManager, ScriptRunRequest};
use crate::{
    extensions::{SandboxedExtensions, ScriptExtensionFactory},
    runner::ScriptRunOutput,
};
use chimera_profile_transform::LogSpan;

pub struct EnhanceScriptRunner {
    #[cfg(feature = "boa")]
    dirs: Option<crate::ScriptDirs>,
    runtime: tokio::runtime::Runtime,
    extensions: Arc<dyn ScriptExtensionFactory>,
}

impl EnhanceScriptRunner {
    pub fn new() -> anyhow::Result<Self> {
        Self::with_extensions(Arc::new(SandboxedExtensions))
    }

    #[cfg(feature = "boa")]
    pub fn with_dirs(
        dirs: crate::ScriptDirs,
        extensions: Arc<dyn ScriptExtensionFactory>,
    ) -> anyhow::Result<Self> {
        let mut runner = Self::with_extensions(extensions)?;
        runner.dirs = Some(dirs);
        Ok(runner)
    }

    pub fn with_extensions(extensions: Arc<dyn ScriptExtensionFactory>) -> anyhow::Result<Self> {
        Ok(Self {
            #[cfg(feature = "boa")]
            dirs: None,
            extensions,
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?,
        })
    }
}

fn to_step_logs(logs: Vec<(LogSpan, String)>) -> Vec<StepLogEntry> {
    logs.into_iter()
        .map(|(span, message)| {
            let level = match span {
                LogSpan::Log => StepLogLevel::Log,
                LogSpan::Info => StepLogLevel::Info,
                LogSpan::Warn => StepLogLevel::Warn,
                LogSpan::Error => StepLogLevel::Error,
            };
            StepLogEntry::new(level, message)
        })
        .collect()
}

fn config_to_mapping(config: &ConfigValue) -> Result<serde_yaml::Mapping, PortError> {
    serde_yaml::to_value(config.to_json())
        .map_err(|error| format!("config to yaml: {error}").into())
        .and_then(|value| {
            value
                .as_mapping()
                .cloned()
                .ok_or_else(|| "config is not a mapping".into())
        })
}

fn mapping_to_config(mapping: serde_yaml::Mapping) -> Result<ConfigValue, PortError> {
    let text =
        serde_yaml::to_string(&mapping).map_err(|error| format!("mapping to yaml: {error}"))?;
    let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(text.as_str())
        .map_err(|error| format!("yaml to runtime value: {error}"))?;
    ConfigValue::try_from(value).map_err(|error| format!("yaml to config: {error:?}").into())
}

fn run_legacy_script(
    runtime: &tokio::runtime::Runtime,
    script_runtime: ScriptRuntime,
    source: &str,
    config: &ConfigValue,
    extensions: Arc<dyn ScriptExtensionFactory>,
) -> Result<ScriptRunOutput, PortError> {
    let mapping = config_to_mapping(config)?;
    runtime
        .block_on(async {
            RunnerManager::with_extensions(extensions)
                .run(
                    script_runtime,
                    ScriptRunRequest {
                        uid: "runtime".into(),
                        source: source.into(),
                        config: mapping,
                    },
                )
                .await
        })
        .map_err(|error| match error.downcast::<ScriptExecutionError>() {
            Ok(error) => Box::new(error) as PortError,
            Err(error) => error.to_string().into(),
        })
}

impl ScriptRunner for EnhanceScriptRunner {
    fn run(
        &self,
        runtime: ScriptRuntime,
        source: &str,
        config: &ConfigValue,
        logs: &mut Vec<StepLogEntry>,
    ) -> Result<ConfigValue, PortError> {
        self.run_with_context(runtime, source, config, &Default::default(), logs)
    }

    fn run_with_context(
        &self,
        runtime: ScriptRuntime,
        source: &str,
        config: &ConfigValue,
        _context: &chimera_config::script_storage::ScriptExecutionContext,
        logs: &mut Vec<StepLogEntry>,
    ) -> Result<ConfigValue, PortError> {
        let enabled = match runtime {
            ScriptRuntime::JavaScript => cfg!(feature = "javascript"),
            ScriptRuntime::Lua => cfg!(feature = "lua"),
        };
        if !enabled || !self.extensions.allows(runtime) {
            return Err(ScriptExecutionError::StartEngine {
                runtime,
                operation: ScriptOperation::Transform,
            }
            .into());
        }
        #[cfg(feature = "boa")]
        if let (ScriptRuntime::JavaScript, Some(dirs)) = (runtime, &self.dirs) {
            use crate::runner::Runner;
            let runner = crate::js::JSRunner::new(dirs, self.extensions.clone())?;
            let mapping = self.runtime.block_on(runner.process_honey_with_context(
                config_to_mapping(config)?,
                source,
                _context,
                logs,
            ))?;
            return mapping_to_config(mapping);
        }
        #[cfg(feature = "lua")]
        if runtime == ScriptRuntime::Lua {
            let request = ScriptRunRequest {
                uid: "runtime".into(),
                source: source.into(),
                config: config_to_mapping(config)?,
            };
            let output =
                crate::lua::run_script(request, self.extensions.script_storage(), _context)?;
            logs.extend(to_step_logs(output.logs));
            return mapping_to_config(output.config);
        }
        let output = run_legacy_script(
            &self.runtime,
            runtime,
            source,
            config,
            self.extensions.clone(),
        )?;
        logs.extend(to_step_logs(output.logs));
        mapping_to_config(output.config)
    }

    #[cfg(feature = "boa")]
    fn extract_manifest(
        &self,
        runtime: ScriptRuntime,
        source: &str,
    ) -> Result<Option<chimera_config::script_transform::ScriptManifest>, PortError> {
        let (ScriptRuntime::JavaScript, Some(dirs)) = (runtime, &self.dirs) else {
            return Ok(None);
        };
        if !self.extensions.allows(runtime) {
            return Err(ScriptExecutionError::StartEngine {
                runtime,
                operation: ScriptOperation::Transform,
            }
            .into());
        }
        std::fs::create_dir_all(&dirs.scripts)?;
        let scripts_dir = dunce::canonicalize(&dirs.scripts)?;
        let ext = self
            .extensions
            .javascript(&scripts_dir)
            .map_err(|e| e.to_string())?
            .ok_or(ScriptExecutionError::StartEngine {
                runtime,
                operation: ScriptOperation::Transform,
            })?;
        if let Some(limits) = ext.sandbox
            && let Some(helper) = &limits.subprocess_helper
        {
            let result = self.runtime.block_on(crate::js::run_in_subprocess(
                helper,
                &scripts_dir,
                source,
                Default::default(),
                &limits,
                &mut Vec::new(),
                None,
            ))?;
            return Ok(serde_json::from_value(result)?);
        }
        crate::js_manifest::extract_js_manifest(source)
    }

    #[cfg(feature = "lua")]
    fn eval_item_predicate(&self, expr: &str, item: &ConfigValue) -> Result<bool, PortError> {
        if !self.extensions.allows(ScriptRuntime::Lua) {
            return Err(ScriptExecutionError::StartEngine {
                runtime: ScriptRuntime::Lua,
                operation: ScriptOperation::ItemPredicate,
            }
            .into());
        }
        let lua = create_eval_lua("predicate")?;
        let environment = eval_environment(&lua, "predicate", item)?;
        lua.load(expr)
            .set_name("=predicate")
            .set_mode(ChunkMode::Text)
            .set_environment(environment)
            .eval::<bool>()
            .map_err(|error| format!("predicate eval: {error}").into())
    }

    #[cfg(feature = "lua")]
    fn eval_item_expr(&self, expr: &str, item: &ConfigValue) -> Result<ConfigValue, PortError> {
        if !self.extensions.allows(ScriptRuntime::Lua) {
            return Err(ScriptExecutionError::StartEngine {
                runtime: ScriptRuntime::Lua,
                operation: ScriptOperation::ItemExpression,
            }
            .into());
        }
        let lua = create_eval_lua("expression")?;
        let environment = eval_environment(&lua, "expression", item)?;
        let value = lua
            .load(expr)
            .set_name("=expression")
            .set_mode(ChunkMode::Text)
            .set_environment(environment)
            .eval::<mlua::Value>()
            .map_err(|error| format!("expr eval: {error}"))?;
        let yaml =
            ordered_map::from_lua(&lua, value).map_err(|error| format!("lua to yaml: {error}"))?;
        let text =
            serde_yaml::to_string(&yaml).map_err(|error| format!("value to yaml: {error}"))?;
        let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(&text)
            .map_err(|error| format!("yaml to runtime value: {error}"))?;
        ConfigValue::try_from(yaml).map_err(|error| format!("yaml to config: {error:?}").into())
    }
    #[cfg(not(feature = "lua"))]
    fn eval_item_predicate(&self, _: &str, _: &ConfigValue) -> Result<bool, PortError> {
        Err(ScriptExecutionError::StartEngine {
            runtime: ScriptRuntime::Lua,
            operation: ScriptOperation::ItemPredicate,
        }
        .into())
    }

    #[cfg(not(feature = "lua"))]
    fn eval_item_expr(&self, _: &str, _: &ConfigValue) -> Result<ConfigValue, PortError> {
        Err(ScriptExecutionError::StartEngine {
            runtime: ScriptRuntime::Lua,
            operation: ScriptOperation::ItemExpression,
        }
        .into())
    }
}

#[cfg(feature = "lua")]
fn create_eval_lua(name: &str) -> Result<Lua, PortError> {
    let lua = create_sandbox(name).map_err(|error| format!("lua context: {error}"))?;
    install_limits(&lua, name).map_err(|error| format!("lua limits: {error}"))?;
    Ok(lua)
}

#[cfg(feature = "lua")]
fn eval_environment(lua: &Lua, name: &str, item: &ConfigValue) -> Result<Table, PortError> {
    let environment =
        create_environment(lua, name).map_err(|error| format!("lua environment: {error}"))?;
    let item_yaml =
        serde_yaml::to_value(item.to_json()).map_err(|error| format!("item to yaml: {error}"))?;
    let lua_item =
        ordered_map::to_lua(lua, &item_yaml).map_err(|error| format!("item to lua: {error}"))?;
    environment
        .set("item", lua_item)
        .map_err(|error| format!("set item: {error}"))?;
    Ok(environment)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(yaml: &str) -> ConfigValue {
        let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(yaml).unwrap();
        ConfigValue::try_from(value).unwrap()
    }

    #[cfg(any(feature = "javascript", feature = "lua"))]
    fn to_yaml(config: &ConfigValue) -> serde_yaml_ng::Value {
        serde_yaml_ng::to_value(config.to_json()).unwrap()
    }

    #[cfg(feature = "javascript")]
    #[test]
    fn runs_javascript_transform_and_captures_logs() {
        let runner = EnhanceScriptRunner::new().unwrap();
        let script = r#"
function main(config) {
  console.log("hello from js");
  config["mode"] = "rule";
  return config;
}
"#;
        let mut logs = Vec::new();
        let result = runner
            .run(
                ScriptRuntime::JavaScript,
                script,
                &value("mixed-port: 7890\n"),
                &mut logs,
            )
            .expect("script should succeed");
        assert_eq!(to_yaml(&result)["mode"], serde_yaml_ng::Value::from("rule"));
        assert!(!logs.is_empty(), "console.log must surface as step log");
    }

    // A controlled HTTP module is served entirely by FixtureSource. Async ESM
    // rejects accidental routing through the legacy synchronous runner.
    #[cfg(feature = "boa")]
    #[test]
    fn boa_adapter_runs_imports_and_keeps_logs() {
        use crate::{
            extensions::{JavaScriptExtensions, JsSandboxLimits},
            test_extensions::TestExtensions,
        };
        struct DesktopFixture;
        impl ScriptExtensionFactory for DesktopFixture {
            fn allows(&self, runtime: ScriptRuntime) -> bool {
                runtime == ScriptRuntime::JavaScript
            }
            fn javascript(
                &self,
                dir: &std::path::Path,
            ) -> boa_engine::JsResult<Option<JavaScriptExtensions>> {
                Ok(TestExtensions
                    .javascript(dir)?
                    .map(|ext| ext.with_sandbox(JsSandboxLimits::strict())))
            }
        }
        let root = tempfile::tempdir().unwrap();
        let runner = EnhanceScriptRunner::with_dirs(
            crate::ScriptDirs::under(root.path()),
            Arc::new(DesktopFixture),
        )
        .unwrap();
        let mut logs = Vec::new();
        let result = runner
            .run(
                ScriptRuntime::JavaScript,
                r#"
            import fromAsync from "https://esm.run/array-from-async@3.0.0";
            export default async function main(config) {
                console.log("boa-import");
                const [mode] = await fromAsync([Promise.resolve("rule")]);
                return {...config, mode};
            }
        "#,
                &value("mixed-port: 7890\n"),
                &mut logs,
            )
            .unwrap();
        assert_eq!(to_yaml(&result)["mode"], serde_yaml_ng::Value::from("rule"));
        assert_eq!(logs.len(), 1);
    }

    #[cfg(feature = "javascript")]
    #[test]
    fn failing_script_returns_error() {
        let runner = EnhanceScriptRunner::new().unwrap();
        let result = runner.run(
            ScriptRuntime::JavaScript,
            "not valid js ][",
            &value("a: 1\n"),
            &mut Vec::new(),
        );
        assert!(result.is_err());
    }

    #[cfg(feature = "lua")]
    #[test]
    fn lua_ordered_map_keeps_dns_policy_order_through_runtime_adapter() {
        let runner = EnhanceScriptRunner::new().unwrap();
        let result = runner
            .run(
                ScriptRuntime::Lua,
                r#"OrderedMap.insert(config.dns["nameserver-policy"], 1, "p0", "z")
return config"#,
                &value("dns:\n  nameserver-policy:\n    p1: a\n    p2: b\n"),
                &mut Vec::new(),
            )
            .unwrap();
        let json = result.to_json();
        let policy = json["dns"]["nameserver-policy"].as_object().unwrap();
        assert_eq!(
            policy.keys().map(String::as_str).collect::<Vec<_>>(),
            ["p0", "p1", "p2"]
        );
    }

    #[cfg(feature = "lua")]
    #[test]
    fn eval_item_errors_name_the_expression() {
        let runner = EnhanceScriptRunner::new().unwrap();
        let item = value("name: test-node\n");
        let error = runner
            .eval_item_predicate("item.missing.field", &item)
            .unwrap_err()
            .to_string();
        assert!(error.contains("predicate:1:"), "{error}");
        assert!(!error.contains(".rs:"), "{error}");
        let error = runner
            .eval_item_expr("item.missing.field", &item)
            .unwrap_err()
            .to_string();
        assert!(error.contains("expression:1:"), "{error}");
        assert!(!error.contains(".rs:"), "{error}");
    }

    #[cfg(feature = "lua")]
    #[test]
    fn eval_item_expr_keeps_the_item_key_order() {
        let runner = EnhanceScriptRunner::new().unwrap();
        let item = value("name: node\ntype: ss\nserver: example.com\nport: 443\n");
        let renamed = runner
            .eval_item_expr(
                r#"(function() item.name = "renamed"; return item end)()"#,
                &item,
            )
            .unwrap();
        assert_eq!(
            serde_yaml_ng::to_string(&to_yaml(&renamed)).unwrap(),
            "name: renamed\ntype: ss\nserver: example.com\nport: 443\n"
        );
    }

    #[cfg(feature = "lua")]
    #[test]
    fn item_evaluation_uses_the_same_sandbox_limits_as_transforms() {
        let runner = EnhanceScriptRunner::new().unwrap();
        let item = value("a: 1\nb: 2\n");
        assert!(runner.eval_item_predicate("io == nil and os == nil and package == nil and load == nil and pcall == nil and debug == nil and coroutine == nil", &item).unwrap());
        assert!(
            runner
                .eval_item_predicate(
                    "(function() local k = next(item); return k == 'a' end)()",
                    &item
                )
                .unwrap()
        );
        for error in [
            runner
                .eval_item_predicate("while true do end", &item)
                .unwrap_err(),
            runner
                .eval_item_expr("while true do end", &item)
                .unwrap_err(),
        ] {
            let error = error.to_string();
            assert!(
                error.contains("instruction limit") || error.contains("execution time limit"),
                "{error}"
            );
        }
        let error = runner
            .eval_item_expr("return string.rep('x', 33554433)", &item)
            .unwrap_err();
        assert!(
            error.to_string().to_lowercase().contains("memory"),
            "{error}"
        );
        let error = runner
            .eval_item_expr("item.self = item; return item", &item)
            .unwrap_err();
        assert!(error.to_string().contains("recursive table"), "{error}");
    }

    #[cfg(feature = "lua")]
    #[test]
    fn item_expression_preserves_nested_order_and_scalar_results() {
        let runner = EnhanceScriptRunner::new().unwrap();
        let item = value("z: 1\ndns:\n  nameserver-policy:\n    p1: a\n    p2: b\na: 2\n");
        let result = runner
            .eval_item_expr(
                "OrderedMap.insert(item.dns['nameserver-policy'], 1, 'p0', 'z'); return item",
                &item,
            )
            .unwrap();
        assert_eq!(
            serde_yaml_ng::to_string(&to_yaml(&result)).unwrap(),
            "z: 1\ndns:\n  nameserver-policy:\n    p0: z\n    p1: a\n    p2: b\na: 2\n"
        );
        assert_eq!(
            runner.eval_item_expr("return item.z", &item).unwrap(),
            value("1")
        );
        assert_eq!(
            runner.eval_item_expr("return {1,2}", &item).unwrap(),
            value("[1,2]")
        );
        assert_eq!(
            runner.eval_item_expr("return nil", &item).unwrap(),
            value("null")
        );
        assert!(
            runner
                .eval_item_expr("return OrderedMap.new({{1, 'not a string key'}})", &item)
                .is_err()
        );
    }

    #[cfg(feature = "lua")]
    #[test]
    fn eval_item_predicate_and_expr_use_lua_item_global() {
        let runner = EnhanceScriptRunner::new().unwrap();
        let item = value("name: test-node\ntype: ss\n");
        assert!(
            runner
                .eval_item_predicate(r#"item.name == "test-node""#, &item)
                .unwrap()
        );
        assert!(
            !runner
                .eval_item_predicate(r#"item.name == "other""#, &item)
                .unwrap()
        );
        let replaced = runner
            .eval_item_expr(
                r#"(function() item.name = "renamed"; return item end)()"#,
                &item,
            )
            .unwrap();
        assert_eq!(
            to_yaml(&replaced)["name"],
            serde_yaml_ng::Value::from("renamed")
        );
    }

    fn runner() -> EnhanceScriptRunner {
        EnhanceScriptRunner::new().unwrap()
    }

    fn assert_start_engine(error: PortError, runtime: ScriptRuntime, operation: ScriptOperation) {
        assert!(
            matches!(
                error.downcast_ref::<ScriptExecutionError>(),
                Some(ScriptExecutionError::StartEngine {
                    runtime: actual_runtime,
                    operation: actual_operation,
                }) if *actual_runtime == runtime && *actual_operation == operation
            ),
            "{error:?}"
        );
    }

    struct DecliningExtensions;

    impl ScriptExtensionFactory for DecliningExtensions {
        fn allows(&self, _: ScriptRuntime) -> bool {
            false
        }
    }

    #[test]
    fn declined_engine_returns_start_engine_error() {
        let runner = EnhanceScriptRunner::with_extensions(Arc::new(DecliningExtensions)).unwrap();
        for runtime in [ScriptRuntime::JavaScript, ScriptRuntime::Lua] {
            let mut logs = Vec::new();
            assert_start_engine(
                runner
                    .run(runtime, "invalid ][", &value("{}"), &mut logs)
                    .unwrap_err(),
                runtime,
                ScriptOperation::Transform,
            );
            assert!(logs.is_empty(), "a declined engine must not run a script");
        }
    }

    #[test]
    fn declined_lua_predicate_returns_start_engine_error() {
        let runner = EnhanceScriptRunner::with_extensions(Arc::new(DecliningExtensions)).unwrap();
        assert_start_engine(
            runner
                .eval_item_predicate("invalid ][", &value("[]"))
                .unwrap_err(),
            ScriptRuntime::Lua,
            ScriptOperation::ItemPredicate,
        );
    }

    #[test]
    fn declined_lua_expression_returns_start_engine_error() {
        let runner = EnhanceScriptRunner::with_extensions(Arc::new(DecliningExtensions)).unwrap();
        assert_start_engine(
            runner
                .eval_item_expr("invalid ][", &value("[]"))
                .unwrap_err(),
            ScriptRuntime::Lua,
            ScriptOperation::ItemExpression,
        );
    }

    #[cfg(not(feature = "javascript"))]
    #[test]
    fn javascript_disabled_returns_start_engine_error() {
        // A non-mapping input would fail conversion if capability admission ran too late.
        let runner = runner();
        let error = runner
            .run(
                ScriptRuntime::JavaScript,
                "invalid",
                &value("[]"),
                &mut vec![],
            )
            .unwrap_err();
        assert_start_engine(error, ScriptRuntime::JavaScript, ScriptOperation::Transform);
    }

    #[cfg(not(feature = "lua"))]
    #[test]
    fn lua_disabled_returns_start_engine_error() {
        let runner = runner();
        let error = runner
            .run(ScriptRuntime::Lua, "invalid", &value("[]"), &mut vec![])
            .unwrap_err();
        assert_start_engine(error, ScriptRuntime::Lua, ScriptOperation::Transform);
    }

    #[cfg(not(feature = "lua"))]
    #[test]
    fn lua_disabled_predicate_returns_start_engine_error() {
        let runner = runner();
        assert_start_engine(
            runner
                .eval_item_predicate("invalid", &value("[]"))
                .unwrap_err(),
            ScriptRuntime::Lua,
            ScriptOperation::ItemPredicate,
        );
    }

    #[cfg(not(feature = "lua"))]
    #[test]
    fn lua_disabled_expression_returns_start_engine_error() {
        let runner = runner();
        assert_start_engine(
            runner.eval_item_expr("invalid", &value("[]")).unwrap_err(),
            ScriptRuntime::Lua,
            ScriptOperation::ItemExpression,
        );
    }

    #[cfg(any(feature = "javascript", feature = "lua"))]
    #[test]
    fn enabled_engine_errors_are_not_misclassified_as_unavailable() {
        let runner = runner();
        for runtime in [ScriptRuntime::JavaScript, ScriptRuntime::Lua] {
            let enabled = match runtime {
                ScriptRuntime::JavaScript => cfg!(feature = "javascript"),
                ScriptRuntime::Lua => cfg!(feature = "lua"),
            };
            if enabled {
                let error = runner
                    .run(runtime, "invalid ][", &value("{}"), &mut vec![])
                    .unwrap_err();
                assert!(
                    error.downcast_ref::<ScriptExecutionError>().is_none(),
                    "{error:?}"
                );
            }
        }
        #[cfg(feature = "lua")]
        {
            assert!(
                runner
                    .eval_item_predicate("invalid ][", &value("{}"))
                    .unwrap_err()
                    .downcast_ref::<ScriptExecutionError>()
                    .is_none()
            );
            assert!(
                runner
                    .eval_item_expr("invalid ][", &value("{}"))
                    .unwrap_err()
                    .downcast_ref::<ScriptExecutionError>()
                    .is_none()
            );
        }
    }
}
