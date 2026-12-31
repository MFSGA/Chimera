//! RuntimeBuilder: pure assembly from domain snapshots to the runtime pipeline
//! executor (PR-3 T06, design §8 + §19). No globals, no IO — port resolution
//! happens at the caller and file reads/script runs arrive via executor ports.
//! Must be called from a blocking context (the script adapter blocks on its
//! own runtime); the facade wraps the whole build in spawn_blocking (T07).

use std::sync::Arc;

use chimera_config::runtime::executor::PartialArtifact;
use chimera_config::runtime::policy::{
    FinalArtifactPolicy, FinalArtifactViolation, validate_final_artifact,
};
use serde::Serialize;
use snafu::{IntoError, ResultExt, Snafu};

use chimera_config::{
    application::{ChimeraAppConfig, ClashCore},
    clash::{
        config::{
            ClashConfig, TransparentProxyMode, TransparentProxyValidationError,
            dns::{RenderedTable, render_hosts},
            tun_stack::SelectedTunStack,
        },
        features::{DnsFeatures, FieldSupport, TunFeatures, UnsupportedConfigValue},
    },
    profile::{ProfileValidationError, Profiles, ScriptRuntime},
    runtime::executor::{
        BuiltinTransform, DnsParams, ExecutionTarget, GuardInputs, PortError, ProfileContentSource,
        ResolvedPortBindings, RuntimeArtifact, RuntimePipelineError, RuntimePipelineInputs,
        ScriptRunner, StepLogEntry, TransformFailure, TunFlavor, TunParams, TunStackWrite, execute,
    },
};

#[derive(Debug, Clone, Serialize, serde::Deserialize, specta::Type)]
pub struct RuntimeBuildLog {
    pub tag: chimera_config::runtime::snapshot::OperatorTag,
    pub entries: Vec<StepLogEntry>,
}

/// A failure of building a runtime candidate from source config.
#[derive(Debug, Snafu, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[snafu(visibility(pub))]
pub enum RuntimeBuildError {
    #[snafu(display("could not start the script runner"))]
    StartScriptRunner {
        #[serde(skip)]
        source: PortError,
    },
    #[snafu(display("profiles snapshot failed validation: {errors:?}"))]
    ValidateProfiles { errors: Vec<ProfileValidationError> },
    #[snafu(display("transparent proxy settings are invalid: {source}"))]
    ValidateTransparentProxy {
        source: TransparentProxyValidationError,
    },
    #[snafu(display("transparent capture requires service mode"))]
    TransparentProxyRequiresServiceMode,
    #[snafu(display("could not run the runtime pipeline: {source}"))]
    RunPipeline { source: RuntimePipelineError },
    #[snafu(display("runtime candidate contains failed transforms: {failures:?}"))]
    TransformsFailed {
        failures: Vec<TransformFailure>,
        logs: Vec<RuntimeBuildLog>,
    },
    /// The final rendered config violated host security or storage policy.
    #[snafu(display("the final runtime config violated host policy: {violations:?}"))]
    PolicyViolation {
        violations: Vec<FinalArtifactViolation>,
    },

    // Chimera retains failures owned by its blocking build and snapshot projection.
    #[snafu(display("runtime build task did not complete: {source}"))]
    BuildWorker {
        #[serde(skip)]
        source: tokio::task::JoinError,
    },
    #[snafu(display("could not project the runtime artifact: {source}"))]
    ProjectArtifact {
        #[serde(skip)]
        source: anyhow::Error,
    },
    #[snafu(display("DNS/Hosts takeover is not yet supported for the selected core: {core:?}"))]
    UnsupportedDnsCore {
        #[specta(type = String)]
        core: ClashCore,
    },
    #[snafu(display("could not serialize the final config"))]
    SerializeFinalConfig {
        #[serde(skip)]
        source: serde_yaml::Error,
    },
    #[snafu(display("the final config is not a mapping"))]
    ConfigNotMapping,
    /// The profiles or transforms wrote values the selected core rejects.
    #[snafu(display("the selected core does not support {values:?}"))]
    UnsupportedConfigValues { values: Vec<UnsupportedConfigValue> },
}

/// A failed build, with the candidate it had produced when the failure came
/// after the pipeline recorded any step.
#[derive(Debug)]
pub struct BuildFailure {
    pub error: RuntimeBuildError,
    pub candidate: Option<BuildCandidate>,
}

/// What a failed build had produced.
#[derive(Debug)]
pub enum BuildCandidate {
    /// The pipeline finished and a later check refused its result.
    Complete(Box<RuntimeArtifact>),
    /// The pipeline stopped; these are the steps before the one that failed.
    Partial(Box<PartialArtifact>),
}

impl From<RuntimeBuildError> for BuildFailure {
    fn from(error: RuntimeBuildError) -> Self {
        Self {
            error,
            candidate: None,
        }
    }
}

impl BuildFailure {
    /// A failure of the finished `artifact`.
    pub fn complete(error: RuntimeBuildError, artifact: RuntimeArtifact) -> Self {
        Self {
            error,
            candidate: Some(BuildCandidate::Complete(Box::new(artifact))),
        }
    }
}

pub struct RuntimeBuildInput {
    pub profiles: Arc<Profiles>,
    pub clash: ClashConfig,
    pub app: ChimeraAppConfig,
    pub resolved_ports: ResolvedPortBindings,
}

const MIHOMO_FAMILY: &[ClashCore] = &[
    ClashCore::Mihomo,
    ClashCore::MihomoAlpha,
    ClashCore::ChimeraClient,
    ClashCore::ChimeraClientAlpha,
];
const ALL_CORES: &[ClashCore] = &[
    ClashCore::ClashPremium,
    ClashCore::ClashRs,
    ClashCore::Mihomo,
    ClashCore::MihomoAlpha,
    ClashCore::ClashRsAlpha,
    ClashCore::ChimeraClient,
    ClashCore::ChimeraClientAlpha,
];
const CLASH_RS_ONLY: &[ClashCore] = &[ClashCore::ClashRs];

/// Builtin transform table kept in ref order.
pub fn builtin_transforms_for(core: ClashCore) -> Vec<BuiltinTransform> {
    let table: [(&[ClashCore], &str, ScriptRuntime, &str); 4] = [
        (
            MIHOMO_FAMILY,
            "verge_hy_alpn",
            ScriptRuntime::JavaScript,
            include_str!("./builtin/meta_hy_alpn.js"),
        ),
        (
            MIHOMO_FAMILY,
            "verge_meta_guard",
            ScriptRuntime::JavaScript,
            include_str!("./builtin/meta_guard.js"),
        ),
        (
            ALL_CORES,
            "config_fixer",
            ScriptRuntime::JavaScript,
            include_str!("./builtin/config_fixer.js"),
        ),
        (
            CLASH_RS_ONLY,
            "clash_rs_comp",
            ScriptRuntime::Lua,
            include_str!("./builtin/clash_rs_comp.lua"),
        ),
    ];
    table
        .into_iter()
        .filter(|(gate, ..)| gate.contains(&core))
        .map(|(_, name, runtime, source)| BuiltinTransform {
            name: name.to_string(),
            runtime,
            source: source.to_string(),
        })
        .collect()
}

/// Only `ClashRs` (not Alpha) takes the ClashRs branch, a legacy quirk
/// (enhance/tun.rs:47). The stack and its options follow the core's config
/// features.
pub fn derive_tun_flavor(core: ClashCore, selected: SelectedTunStack<'_>) -> TunFlavor {
    if core == ClashCore::ClashRs {
        return TunFlavor::ClashRs;
    }
    if matches!(
        core,
        ClashCore::ChimeraClient | ClashCore::ChimeraClientAlpha
    ) {
        return TunFlavor::ChimeraClient;
    }
    let features = core.config_features().tun;
    let stack = match features.stack {
        FieldSupport::Ignored => TunStackWrite::Omitted,
        support if support.supports(&selected.stack()) => TunStackWrite::Selected(selected.stack()),
        FieldSupport::Values(_) => TunStackWrite::Downgraded {
            selected: selected.stack(),
            written: TunFeatures::FALLBACK_STACK,
        },
    };
    // A downgraded stack drops the options of the stack that was selected.
    let congestion_controller = match (stack, selected) {
        (TunStackWrite::Selected(_), SelectedTunStack::Mips(mips)) => mips
            .congestion_controller
            .filter(|controller| features.congestion_controller.supports(controller)),
        _ => None,
    };
    TunFlavor::Standard {
        stack,
        congestion_controller,
    }
}

/// The `dns` and `hosts` tables Chimera writes, rendered for the core's
/// `features`. A core without a `dns` table gets neither.
fn derive_dns_params(clash: &ClashConfig, features: &DnsFeatures) -> DnsParams {
    let dns = clash.managed_dns().and_then(|dns| dns.render(features));
    let hosts = clash
        .managed_hosts()
        .and_then(|hosts| render_hosts(hosts, features));
    let mut warnings = Vec::new();
    let mut take = |rendered: Option<RenderedTable>| {
        rendered.map(|rendered| {
            warnings.extend(rendered.warnings);
            rendered.table
        })
    };
    DnsParams {
        dns: take(dns),
        hosts: take(hosts),
        warnings,
    }
}

pub struct RuntimeBuilder;

impl RuntimeBuilder {
    /// Retain diagnostics from the rejected candidate, which is never published.
    pub fn validate_transforms(artifact: &RuntimeArtifact) -> Result<(), RuntimeBuildError> {
        if artifact.transform_failures.is_empty() {
            return Ok(());
        }
        let logs = artifact
            .step_logs
            .iter()
            .map(|log| RuntimeBuildLog {
                tag: artifact
                    .graph
                    .nodes
                    .iter()
                    .find(|node| node.tag.node_key() == log.key)
                    .expect("executor logs must belong to a snapshot node")
                    .tag
                    .clone(),
                entries: log.entries.clone(),
            })
            .collect();
        Err(RuntimeBuildError::TransformsFailed {
            failures: artifact.transform_failures.clone(),
            logs,
        })
    }

    pub fn build(
        input: &RuntimeBuildInput,
        content: &dyn ProfileContentSource,
        scripts: &dyn ScriptRunner,
    ) -> Result<RuntimeArtifact, RuntimeBuildError> {
        Self::build_with_policy(input, content, scripts, &FinalArtifactPolicy::default())
            .map_err(|failure| failure.error)
    }

    pub fn build_with_policy(
        input: &RuntimeBuildInput,
        content: &dyn ProfileContentSource,
        scripts: &dyn ScriptRunner,
        policy: &FinalArtifactPolicy,
    ) -> Result<RuntimeArtifact, BuildFailure> {
        let builtin_transforms = if input.app.enable_builtin_enhanced {
            builtin_transforms_for(input.app.core)
        } else {
            Vec::new()
        };
        Self::build_with_builtins_and_policy(input, &builtin_transforms, content, scripts, policy)
    }

    /// Explicit table injection for compatibility and deterministic fixtures.
    pub fn build_with_builtins(
        input: &RuntimeBuildInput,
        builtin_transforms: &[BuiltinTransform],
        content: &dyn ProfileContentSource,
        scripts: &dyn ScriptRunner,
    ) -> Result<RuntimeArtifact, RuntimeBuildError> {
        Self::build_with_builtins_and_policy(
            input,
            builtin_transforms,
            content,
            scripts,
            &FinalArtifactPolicy::default(),
        )
        .map_err(|failure| failure.error)
    }

    fn build_with_builtins_and_policy(
        input: &RuntimeBuildInput,
        builtin_transforms: &[BuiltinTransform],
        content: &dyn ProfileContentSource,
        scripts: &dyn ScriptRunner,
        policy: &FinalArtifactPolicy,
    ) -> Result<RuntimeArtifact, BuildFailure> {
        if let Err(errors) = input.profiles.validate() {
            return ValidateProfilesSnafu { errors }.fail().map_err(Into::into);
        }
        if policy.forbid_external_profiles {
            let external = input.profiles.external_profiles_in_graph(None);
            if !external.is_empty() {
                let errors: Vec<_> = external
                    .into_iter()
                    .map(|profile| ProfileValidationError::ExternalProfileDisabled { profile })
                    .collect();
                return ValidateProfilesSnafu { errors }.fail().map_err(Into::into);
            }
        }
        if input.clash.transparent_proxy.mode != TransparentProxyMode::Disabled
            && !input.app.enable_service_mode
        {
            return TransparentProxyRequiresServiceModeSnafu
                .fail()
                .map_err(Into::into);
        }
        input
            .clash
            .validate_transparent_proxy(input.app.core, cfg!(target_os = "linux"))
            .context(ValidateTransparentProxySnafu)?;

        let dns_features = input.app.core.dns_features();
        if dns_features.keys.is_ignored()
            && (input.clash.managed_dns().is_some() || input.clash.managed_hosts().is_some())
        {
            return UnsupportedDnsCoreSnafu {
                core: input.app.core,
            }
            .fail()
            .map_err(Into::into);
        }

        let target = match &input.profiles.current {
            Some(uid) => ExecutionTarget::Selected(uid.clone()),
            None => ExecutionTarget::Bare,
        };
        let features = input.app.core.config_features();
        let inputs = RuntimePipelineInputs {
            profiles: &input.profiles,
            target,
            guard: GuardInputs {
                overrides: &input.clash.overrides,
                ports: input.resolved_ports.clone(),
                routing_mark: (cfg!(target_os = "linux")
                    && input.clash.transparent_proxy.mode != TransparentProxyMode::Disabled)
                    .then_some(0x20000),
            },
            whitelist_enabled: input.clash.enable_clash_fields,
            core_supports_mmdb: matches!(
                input.app.core,
                ClashCore::ChimeraClient | ClashCore::ChimeraClientAlpha
            ),
            tun: TunParams {
                enable: input.clash.enable_tun_mode,
                overrides: input.clash.tun,
                flavor: derive_tun_flavor(input.app.core, input.clash.selected_tun_stack()),
                windows_fake_ip_filter: cfg!(windows),
            },
            dns: derive_dns_params(&input.clash, &dns_features),
            expand_include_all: input.clash.expand_include_all,
            builtin_transforms,
        };
        let artifact = execute(&inputs, content, scripts).map_err(|failure| BuildFailure {
            error: RunPipelineSnafu.into_error(failure.error),
            candidate: failure.partial.map(BuildCandidate::Partial),
        })?;

        // F12 guard: reject non-mapping final documents (e.g. YAML sequence, scalar, or null).
        if artifact.final_config.as_object_arc().is_none() {
            return Err(BuildFailure::complete(
                ConfigNotMappingSnafu.build(),
                artifact,
            ));
        }

        // The core parses these keys whether TUN is on or not, and rejects the
        // whole config on a value it does not know.
        let values = features.unsupported_values(&artifact.final_config);
        if !values.is_empty() {
            return Err(BuildFailure::complete(
                UnsupportedConfigValuesSnafu { values }.build(),
                artifact,
            ));
        }

        if let Err(violations) = validate_final_artifact(&artifact.final_config, policy) {
            return Err(BuildFailure::complete(
                PolicyViolationSnafu { violations }.build(),
                artifact,
            ));
        }

        Ok(artifact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_config::{
        clash::config::{
            overrides::ManageableField,
            tun_stack::{MipsConfig, TunCongestionController, TunStack},
        },
        profile::{
            ConfigDefinition, FileConfig, LocalBinding, ManagedProfilePath, MaterializedFile,
            ProfileDefinition, ProfileId, ProfileItem, ProfileMetadata, ProfileSource,
            ScriptRuntime,
        },
        runtime::{
            executor::{PortError, StepLogEntry, StepLogLevel},
            value::ConfigValue,
        },
    };

    #[test]
    fn build_errors_preserve_upstream_wire_shape_and_do_not_serialize_host_causes() {
        let error = RuntimeBuildError::StartScriptRunner {
            source: "private script diagnostic".into(),
        };
        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            serde_json::json!({"kind": "start_script_runner"})
        );
        assert!(std::error::Error::source(&error).is_some());
        assert_eq!(
            serde_json::to_value(RuntimeBuildError::ValidateProfiles { errors: vec![] }).unwrap(),
            serde_json::json!({"kind": "validate_profiles", "errors": []})
        );
        assert_eq!(
            serde_json::to_value(RuntimeBuildError::RunPipeline {
                source: RuntimePipelineError::SelectedProfileNotFound {
                    profile: ProfileId("missing".into())
                },
            })
            .unwrap(),
            serde_json::json!({"kind": "run_pipeline", "source": {"kind": "selected_profile_not_found", "profile": "missing"}})
        );
        assert_eq!(
            serde_json::to_value(RuntimeBuildError::ProjectArtifact {
                source: anyhow::anyhow!("private artifact diagnostic"),
            })
            .unwrap(),
            serde_json::json!({"kind": "project_artifact"})
        );
        assert_eq!(
            serde_json::to_value(RuntimeBuildError::ConfigNotMapping).unwrap(),
            serde_json::json!({"kind": "config_not_mapping"})
        );
    }

    /// 极小 fakes(executor 的 support.rs 是 crate 内部,tauri 不可 import)
    struct EmptyContent;
    impl ProfileContentSource for EmptyContent {
        fn read(&self, path: &ManagedProfilePath) -> Result<String, PortError> {
            Err(format!("no content for {path}").into())
        }
    }
    struct EchoRunner;
    impl ScriptRunner for EchoRunner {
        fn run(
            &self,
            _: ScriptRuntime,
            _: &str,
            config: &ConfigValue,
            _: &mut Vec<StepLogEntry>,
        ) -> Result<ConfigValue, PortError> {
            Ok(config.clone())
        }
        fn eval_item_predicate(&self, _: &str, _: &ConfigValue) -> Result<bool, PortError> {
            Ok(true)
        }
        fn eval_item_expr(&self, _: &str, item: &ConfigValue) -> Result<ConfigValue, PortError> {
            Ok(item.clone())
        }
    }

    fn base_input() -> RuntimeBuildInput {
        RuntimeBuildInput {
            profiles: Arc::new(Profiles::default()),
            clash: ClashConfig::default(),
            app: ChimeraAppConfig {
                core: ClashCore::Mihomo,
                ..Default::default()
            },
            resolved_ports: ResolvedPortBindings {
                mixed_port: 7890,
                ..Default::default()
            },
        }
    }

    #[test]
    fn builtin_gating_matches_legacy_table() {
        let names = |core: ClashCore| -> Vec<String> {
            builtin_transforms_for(core)
                .into_iter()
                .map(|b| b.name)
                .collect()
        };
        assert_eq!(
            names(ClashCore::Mihomo),
            vec!["verge_hy_alpn", "verge_meta_guard", "config_fixer"]
        );
        assert_eq!(
            names(ClashCore::ClashRs),
            vec!["config_fixer", "clash_rs_comp"]
        );
        // legacy 怪癖忠实移植:Alpha 不吃 clash_rs_comp(chain.rs:174)
        assert_eq!(names(ClashCore::ClashRsAlpha), vec!["config_fixer"]);
        // Chimera Client retains the Mihomo-compatible transforms.
        assert_eq!(names(ClashCore::ChimeraClient), names(ClashCore::Mihomo));
    }

    /// Serves one profile file whatever path is asked for.
    struct OneFile(&'static str);
    impl ProfileContentSource for OneFile {
        fn read(&self, _: &ManagedProfilePath) -> Result<String, PortError> {
            Ok(self.0.to_owned())
        }
    }

    /// `base_input` with one selected config profile and no builtin
    /// transforms.
    #[test]
    fn openwrt_final_artifact_policy_blocks_dangerous_fields_even_after_keep_inherited() {
        let yaml = r#"
external-ui: /etc
profile:
  store-fake-ip: true
proxy-providers:
  leak:
    type: file
    path: /etc/shadow
"#;
        let mut input = profile_input(ClashCore::Mihomo);
        // Even if a profile/user enables `external-ui` and `profile` in valid fields,
        // the final-artifact deep policy must still reject the rendered document.
        let profiles = Arc::make_mut(&mut input.profiles);
        profiles.valid.push("external-ui".into());
        profiles.valid.push("profile".into());

        // Desktop default policy still succeeds.
        assert!(RuntimeBuilder::build(&input, &OneFile(yaml), &EchoRunner).is_ok());

        // OpenWrt strict policy rejects all three violations at the final artifact boundary.
        let err = RuntimeBuilder::build_with_policy(
            &input,
            &OneFile(yaml),
            &EchoRunner,
            &FinalArtifactPolicy::openwrt_strict(),
        )
        .unwrap_err()
        .error;
        assert!(
            matches!(err, RuntimeBuildError::PolicyViolation { ref violations } if violations.len() >= 3),
            "expected PolicyViolation with >=3 violations, got {err:?}"
        );
    }

    fn profile_input(core: ClashCore) -> RuntimeBuildInput {
        let uid = ProfileId("p".into());
        let item = ProfileItem {
            uid: uid.clone(),
            metadata: ProfileMetadata {
                name: "p".into(),
                desc: None,
                custom_name: true,
            },
            definition: ProfileDefinition::Config {
                config: ConfigDefinition::File(FileConfig {
                    source: ProfileSource::Local {
                        binding: LocalBinding::Managed {
                            materialized: MaterializedFile {
                                file: ManagedProfilePath::new("p.yaml").unwrap(),
                                updated_at: None,
                            },
                        },
                    },
                    transforms: Vec::new(),
                }),
            },
        };
        let mut profiles = Profiles::default();
        profiles.items.insert(uid.clone(), item);
        profiles.current = Some(uid);

        let mut input = base_input();
        input.profiles = Arc::new(profiles);
        input.app.core = core;
        input.app.enable_builtin_enhanced = false;
        input
    }

    #[test]
    fn tun_flavor_follows_the_core_features() {
        let standard = |stack, congestion_controller| TunFlavor::Standard {
            stack,
            congestion_controller,
        };
        assert_eq!(
            derive_tun_flavor(ClashCore::ClashRs, SelectedTunStack::Mixed),
            TunFlavor::ClashRs
        );
        // Alpha keeps the Standard branch (tun.rs:47 legacy quirk), without a
        // stack it does not read.
        for core in [ClashCore::ClashRsAlpha] {
            assert_eq!(
                derive_tun_flavor(core, SelectedTunStack::Mixed),
                standard(TunStackWrite::Omitted, None),
                "{core}"
            );
        }
        assert_eq!(
            derive_tun_flavor(ClashCore::Mihomo, SelectedTunStack::System),
            standard(TunStackWrite::Selected(TunStack::System), None)
        );

        let mips = MipsConfig {
            congestion_controller: Some(TunCongestionController::Bbr),
        };
        assert_eq!(
            derive_tun_flavor(ClashCore::MihomoAlpha, SelectedTunStack::Mips(&mips)),
            standard(
                TunStackWrite::Selected(TunStack::Mips),
                Some(TunCongestionController::Bbr)
            )
        );
    }

    #[test]
    fn chimera_client_retains_its_distinct_tun_flavor() {
        for core in [ClashCore::ChimeraClient, ClashCore::ChimeraClientAlpha] {
            assert_eq!(
                derive_tun_flavor(core, SelectedTunStack::Mixed),
                TunFlavor::ChimeraClient
            );
        }
    }

    #[test]
    fn mips_options_reach_the_runtime_only_while_mips_is_selected() {
        let mut input = profile_input(ClashCore::Mihomo);
        input.clash.enable_tun_mode = true;
        input.clash.tun_mips.congestion_controller = Some(TunCongestionController::Bbr3);
        for (stack, expected) in [(TunStack::Mips, Some("bbr3")), (TunStack::Gvisor, None)] {
            input.clash.tun_stack = stack;
            let config = RuntimeBuilder::build(&input, &OneFile("proxies: []\n"), &EchoRunner)
                .unwrap()
                .final_config
                .to_json();
            assert_eq!(
                config["tun"].get("congestion-controller"),
                expected.map(serde_json::Value::from).as_ref(),
                "{stack:?}"
            );
        }
    }

    /// Kept settings have no effect while the profiles control DNS; once
    /// Chimera does, the table is rendered for the selected core.
    #[test]
    fn dns_settings_reach_the_runtime_only_while_controlled() {
        use chimera_config::clash::config::dns::{ControlSource, OneOrMany};

        let profile =
            OneFile("dns: { enable: true, nameserver: [1.1.1.1] }\nhosts: { a.lan: 10.0.0.1 }\n");
        let mut input = profile_input(ClashCore::ClashRs);
        input.clash.dns.prefer_h3 = true;
        input.clash.hosts =
            indexmap::IndexMap::from([("b.lan".to_owned(), OneOrMany::One("10.0.0.2".into()))]);

        let config = RuntimeBuilder::build(&input, &profile, &EchoRunner)
            .unwrap()
            .final_config
            .to_json();
        assert_eq!(
            config["dns"],
            serde_json::json!({ "enable": true, "nameserver": ["1.1.1.1"] })
        );

        input.clash.dns_control = ControlSource::Chimera;
        input.clash.hosts_control = ControlSource::Chimera;
        let artifact = RuntimeBuilder::build(&input, &profile, &EchoRunner).unwrap();
        let config = artifact.final_config.to_json();
        assert_eq!(
            config["dns"]["nameserver"],
            serde_json::json!(input.clash.dns.nameserver)
        );
        assert!(
            config["dns"].get("prefer-h3").is_none(),
            "clash-rs does not read it"
        );
        assert_eq!(config["hosts"], serde_json::json!({ "b.lan": "10.0.0.2" }));
        let warnings: Vec<_> = artifact
            .step_logs
            .iter()
            .flat_map(|log| &log.entries)
            .filter(|entry| entry.level == StepLogLevel::Warn)
            .map(|entry| entry.message.as_str())
            .collect();
        assert_eq!(
            warnings,
            vec!["the selected core does not read `dns.prefer-h3`; it is not written"]
        );
    }

    #[test]
    fn the_selected_stack_overrides_the_profile_stack_while_tun_is_on() {
        let mut input = profile_input(ClashCore::Mihomo);
        input.clash.enable_tun_mode = true;
        input.clash.tun_stack = TunStack::System;
        let artifact = RuntimeBuilder::build(
            &input,
            &OneFile(
                "tun: { stack: mixed }
",
            ),
            &EchoRunner,
        )
        .unwrap();
        assert_eq!(
            artifact.final_config.to_json()["tun"]["stack"],
            serde_json::json!("system")
        );
        let warnings: Vec<_> = artifact
            .step_logs
            .iter()
            .flat_map(|log| &log.entries)
            .filter(|entry| entry.level == StepLogLevel::Warn)
            .collect();
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn bare_build_produces_artifact_with_guarded_ports() {
        let mut input = base_input(); // current = None → Bare
        input.app.enable_builtin_enhanced = false; // EchoRunner 下 builtin 无意义
        let artifact =
            RuntimeBuilder::build(&input, &EmptyContent, &EchoRunner).expect("bare build");
        let yaml = serde_yaml::to_value(artifact.final_config.to_json()).expect("artifact to yaml");
        assert_eq!(yaml["mixed-port"], serde_yaml::Value::from(7890));
    }

    #[test]
    fn tun_auto_route_policy_reaches_the_runtime_without_releasing_tun_enable() {
        for auto_route in [
            ManageableField::Managed(true),
            ManageableField::Managed(false),
            ManageableField::Unmanaged,
        ] {
            for enabled in [false, true] {
                let mut input = base_input();
                input.app.enable_builtin_enhanced = false;
                input.app.core = ClashCore::Mihomo;
                input.clash.enable_tun_mode = enabled;
                input.clash.tun.auto_route = auto_route;
                let config = RuntimeBuilder::build(&input, &EmptyContent, &EchoRunner)
                    .unwrap()
                    .final_config
                    .to_json();
                if enabled {
                    assert_eq!(config["tun"]["enable"], serde_json::json!(true));
                    match auto_route {
                        ManageableField::Managed(value) => {
                            assert_eq!(config["tun"]["auto-route"], serde_json::json!(value))
                        }
                        ManageableField::Unmanaged => {
                            assert!(config["tun"].get("auto-route").is_none())
                        }
                    }
                } else {
                    assert!(config.get("tun").is_none());
                }
            }
        }
    }

    #[test]
    fn invalid_profiles_rejected_before_executor() {
        let mut input = base_input();
        let mut profiles = Profiles::default();
        profiles.set_current(Some(ProfileId("ghost".into())));
        input.profiles = Arc::new(profiles);
        assert!(matches!(
            RuntimeBuilder::build(&input, &EmptyContent, &EchoRunner),
            Err(RuntimeBuildError::ValidateProfiles { .. })
        ));
    }

    #[test]
    fn transparent_capture_requires_service_mode_during_runtime_build() {
        let mut input = base_input();
        input.clash.transparent_proxy.mode = TransparentProxyMode::Tproxy;

        assert!(matches!(
            RuntimeBuilder::build(&input, &EmptyContent, &EchoRunner),
            Err(RuntimeBuildError::TransparentProxyRequiresServiceMode)
        ));
    }

    #[test]
    fn builtin_disabled_flag_empties_the_list() {
        let mut input = base_input();
        input.app.enable_builtin_enhanced = false;
        input.app.core = ClashCore::Mihomo;
        let artifact = RuntimeBuilder::build(&input, &EmptyContent, &EchoRunner).unwrap();
        let debug = format!("{:?}", artifact.graph);
        assert!(!debug.contains("verge_hy_alpn"));
    }
}
