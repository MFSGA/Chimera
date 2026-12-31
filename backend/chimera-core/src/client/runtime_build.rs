//! Application orchestration for content capture, blocking builds, and runtime publication.

use std::{collections::BTreeMap, sync::Arc};

use super::{
    candidate_inspection::{CandidateStore, TempCandidateFiles},
    reconciler::ports::RuntimeBuildFailure,
};
use crate::client::core_spec::CoreSpecError;
use crate::client::reconciler::ports::ScriptRunnerFactory;
use async_trait::async_trait;
use chimera_config::runtime::executor::{PortError, ProfileContentSource, ScriptRunner};
use chimera_config::runtime::policy::FinalArtifactPolicy;
use chimera_contracts::publish::PublishRuntimeError;
use chimera_profile_transform::BuildFailure;
use chimera_profile_transform::StartScriptRunnerSnafu;
pub use chimera_profile_transform::{
    RuntimeBuildError, RuntimeBuildInput, RuntimeBuildLog, RuntimeBuilder, builtin_transforms_for,
    derive_tun_flavor,
};
use snafu::ResultExt as _;
#[cfg(test)]
mod build_tests;

use crate::client::{
    artifact_snapshot::runtime_snapshot_data_from_artifact,
    reconciler::{inputs, ports::RuntimeBuildPort},
    runtime,
};

/// Resolves the process specification for the selected core using shell-provided paths.
pub type CoreSpecResolver = crate::client::core_spec::CoreSpecResolver;

/// Builds application runtime snapshots using injected content and script execution ports.
pub struct RuntimeBuildService {
    content: Arc<dyn ProfileContentSource + Send + Sync>,
    core_specs: Arc<crate::actor_v2::local_host::CoreSpecResolver>,
    pub(crate) candidates: Arc<CandidateStore>,
    paths: runtime::RuntimePaths,
    scripts: Arc<ScriptRunnerFactory>,
    final_artifact_policy: FinalArtifactPolicy,
}

/// Report the rejected candidate without replacing the last applied runtime.
pub fn publish_transform_failure(
    lifecycle: &runtime::RuntimeLifecycle,
    error: &RuntimeBuildError,
    profiles: &chimera_config::profile::Profiles,
    attempt_revision: runtime::RuntimeRevision,
) {
    use chimera_config::{
        profile::{ProfileDefinition, ScriptRuntime, TransformDefinition},
        runtime::{
            executor::{StepLogLevel, TransformFailure},
            snapshot::OperatorTag,
        },
    };
    let RuntimeBuildError::TransformsFailed { failures, logs } = error else {
        return;
    };
    let Some(transform_uid) = failures.iter().find_map(|failure| match failure {
        TransformFailure::Profile { id } => Some(id),
        TransformFailure::Builtin { .. } => None,
    }) else {
        return;
    };
    let Some(log) = logs
        .iter()
        .filter(|log| transform_uid_of(&log.tag) == Some(transform_uid.as_str()))
        .max_by_key(|log| {
            log.entries
                .iter()
                .any(|entry| matches!(entry.level, StepLogLevel::Error))
        })
    else {
        return;
    };
    let scope_uid = match &log.tag {
        OperatorTag::ScopedTransform {
            host_profile_id, ..
        } => Some(host_profile_id.0.clone()),
        OperatorTag::GlobalTransform { .. } => None,
        _ => return,
    };
    let script_type = profiles
        .items
        .values()
        .find(|item| item.uid.0 == *transform_uid)
        .and_then(|item| match &item.definition {
            ProfileDefinition::Transform {
                transform: TransformDefinition::Script(script),
            } => Some(match script.runtime {
                ScriptRuntime::JavaScript => runtime::ScriptType::JavaScript,
                ScriptRuntime::Lua => runtime::ScriptType::Lua,
            }),
            _ => None,
        });
    let message = log
        .entries
        .iter()
        .rev()
        .find(|entry| matches!(entry.level, StepLogLevel::Error | StepLogLevel::Warn))
        .map(|entry| entry.message.clone())
        .unwrap_or_else(|| format!("transform {transform_uid} failed"));
    lifecycle.publish_transform_failure(runtime::RuntimeTransformFailure {
        attempt_revision,
        transform_uid: transform_uid.clone(),
        scope_uid,
        script_type,
        message,
    });
}

fn transform_uid_of(tag: &chimera_config::runtime::snapshot::OperatorTag) -> Option<&str> {
    use chimera_config::runtime::snapshot::OperatorTag;
    match tag {
        OperatorTag::ScopedTransform {
            transform_profile_id,
            ..
        }
        | OperatorTag::GlobalTransform {
            transform_profile_id,
            ..
        } => Some(transform_profile_id.0.as_str()),
        _ => None,
    }
}

impl RuntimeBuildService {
    #[must_use]
    pub fn with_core_resolver(
        mut self,
        resolver: Arc<crate::actor_v2::local_host::CoreSpecResolver>,
    ) -> Self {
        self.core_specs = resolver;
        self
    }

    pub fn content_source(&self) -> Arc<dyn ProfileContentSource + Send + Sync> {
        self.content.clone()
    }

    pub async fn build_staged(
        &self,
        revision: runtime::RuntimeRevision,
        input: RuntimeBuildInput,
        staged: BTreeMap<String, String>,
    ) -> Result<Arc<runtime::RuntimeSnapshot>, chimera_runtime_values::runtime_error::RuntimeError>
    {
        match Self::build_from_source_with_policy(
            revision,
            input,
            self.content.clone(),
            staged,
            self.scripts.clone(),
            true,
            self.final_artifact_policy.clone(),
        )
        .await
        {
            Ok(snapshot) => Ok(snapshot),
            Err(failure) => Err(self.retain_failure(failure).await),
        }
    }

    /// Injects content capture, publication paths, core resolution and a blocking runner factory.
    pub fn new(
        content: Arc<dyn ProfileContentSource + Send + Sync>,
        core_specs: Arc<CoreSpecResolver>,
        paths: runtime::RuntimePaths,
        scripts: Arc<ScriptRunnerFactory>,
    ) -> Self {
        let candidates = Arc::new(CandidateStore::new(Arc::new(TempCandidateFiles::new(
            &paths.inspection_cache,
        ))));
        Self {
            content,
            core_specs: Arc::new(move |core| Box::pin(std::future::ready(core_specs(core)))),
            candidates,
            paths,
            scripts,
            final_artifact_policy: FinalArtifactPolicy::default(),
        }
    }

    #[must_use]
    pub fn with_final_artifact_policy(mut self, policy: FinalArtifactPolicy) -> Self {
        self.final_artifact_policy = policy;
        self
    }

    /// Freeze typed source bytes before building the exact runtime snapshot.
    /// This path has no product publication or runtime ownership.
    pub async fn build_from_source(
        revision: runtime::RuntimeRevision,
        input: RuntimeBuildInput,
        source: Arc<dyn ProfileContentSource + Send + Sync>,
        staged_content: BTreeMap<String, String>,
        scripts: Arc<ScriptRunnerFactory>,
        strict_transforms: bool,
    ) -> Result<Arc<runtime::RuntimeSnapshot>, RuntimeBuildError> {
        Self::build_from_source_with_policy(
            revision,
            input,
            source,
            staged_content,
            scripts,
            strict_transforms,
            FinalArtifactPolicy::default(),
        )
        .await
        .map_err(|failure| failure.error)
    }

    async fn build_from_source_with_policy(
        revision: runtime::RuntimeRevision,
        input: RuntimeBuildInput,
        source: Arc<dyn ProfileContentSource + Send + Sync>,
        staged_content: BTreeMap<String, String>,
        scripts: Arc<ScriptRunnerFactory>,
        strict_transforms: bool,
        policy: FinalArtifactPolicy,
    ) -> Result<Arc<runtime::RuntimeSnapshot>, RuntimeBuildFailure> {
        let built = tokio::task::spawn_blocking(move || {
            let content = inputs::FrozenProfileContent::capture_with_policy(
                &input.profiles,
                source.as_ref(),
                staged_content,
                policy.forbid_external_profiles,
            );
            Self::build_snapshot(
                revision,
                input,
                &content,
                || scripts(),
                strict_transforms,
                &policy,
            )
        });
        chimera_owner_support::blocking::join(built.await)
    }

    fn build_snapshot(
        revision: runtime::RuntimeRevision,
        input: RuntimeBuildInput,
        content: &dyn ProfileContentSource,
        make_scripts: impl FnOnce() -> Result<Box<dyn ScriptRunner>, PortError>,
        strict_transforms: bool,
        policy: &FinalArtifactPolicy,
    ) -> Result<Arc<runtime::RuntimeSnapshot>, RuntimeBuildFailure> {
        let core = input.app.core;
        let builtin_enabled = input.app.enable_builtin_enhanced;
        let scripts = make_scripts().context(StartScriptRunnerSnafu)?;
        let artifact = RuntimeBuilder::build_with_policy(&input, content, scripts.as_ref(), policy)
            .map_err(|failure| RuntimeBuildFailure::of_build(revision, core, failure))?;
        if strict_transforms && let Err(error) = RuntimeBuilder::validate_transforms(&artifact) {
            return Err(RuntimeBuildFailure::of_build(
                revision,
                core,
                BuildFailure::complete(error, artifact),
            ));
        }
        let data =
            runtime_snapshot_data_from_artifact(artifact, &input.profiles, core, builtin_enabled)
                .map_err(|failure| RuntimeBuildFailure::of_build(revision, core, failure))?;
        Ok(Arc::new(runtime::RuntimeSnapshot::from_data(
            revision, core, data,
        )))
    }
}

#[async_trait]
impl RuntimeBuildPort for RuntimeBuildService {
    fn candidates(&self) -> Option<Arc<CandidateStore>> {
        Some(self.candidates.clone())
    }
    async fn capture_content(
        &self,
        profiles: &chimera_config::profile::Profiles,
    ) -> inputs::FrozenProfileContent {
        inputs::FrozenProfileContent::capture_with_policy(
            profiles,
            self.content.as_ref(),
            BTreeMap::new(),
            self.final_artifact_policy.forbid_external_profiles,
        )
    }

    async fn core_spec(
        &self,
        core: &chimera_config::application::ClashCore,
    ) -> Result<chimera_core_manager::CoreSpec, CoreSpecError> {
        (self.core_specs)(core).await
    }

    async fn build(
        &self,
        revision: runtime::RuntimeRevision,
        inputs: inputs::RuntimeInputs,
        resolved_ports: chimera_config::runtime::executor::ResolvedPortBindings,
        strict_transforms: bool,
    ) -> Result<Arc<runtime::RuntimeSnapshot>, RuntimeBuildFailure> {
        let policy = self.final_artifact_policy.clone();
        let script_runner = self.scripts.clone();
        let built = tokio::task::spawn_blocking(move || {
            let inputs::RuntimeInputs {
                script_storage_revision: _,
                app,
                clash,
                profiles,
                content,
            } = inputs;
            let input = RuntimeBuildInput {
                profiles,
                clash,
                app,
                resolved_ports,
            };
            Self::build_snapshot(
                revision,
                input,
                &content,
                || script_runner(),
                strict_transforms,
                &policy,
            )
        });
        chimera_owner_support::blocking::join(built.await)
    }

    async fn retain_failure(
        &self,
        failure: RuntimeBuildFailure,
    ) -> chimera_runtime_values::runtime_error::RuntimeError {
        let candidate_snapshot_id = match failure.candidate {
            Some(evidence) => self.candidates.save(*evidence).await,
            None => None,
        };
        chimera_runtime_values::runtime_error::RuntimeError::BuildRuntime {
            source: failure.error,
            candidate_snapshot_id,
        }
    }

    async fn publish(
        &self,
        snapshot: &runtime::RuntimeSnapshot,
    ) -> Result<(), PublishRuntimeError> {
        runtime::write_product(
            self.paths.product().as_std_path(),
            snapshot.product_bytes().to_vec(),
        )
        .await
    }
    async fn extract_script_manifest(
        &self,
        runtime: chimera_config::profile::ScriptRuntime,
        source: String,
    ) -> Result<Option<chimera_config::script_transform::ScriptManifest>, String> {
        let script_runner = self.scripts.clone();
        let extracted = tokio::task::spawn_blocking(move || {
            let scripts = script_runner().map_err(|error| error.to_string())?;
            scripts
                .extract_manifest(runtime, &source)
                .map_err(|error| error.to_string())
        })
        .await;
        chimera_owner_support::blocking::join(extracted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use crate::state::PersistentStateManagerSetup;
    use crate::{
        client::{
            core_lifecycle::ports::RuntimePreparationPort, ports::SessionPortResolver,
            reconciler::preparation::RuntimePreparation, runtime::RuntimeLifecycle,
        },
        state::mutation::{ProfileContentLock, ProfileContentReader},
    };
    use chimera_config::{
        application::{ChimeraAppConfig, ClashCore},
        clash::config::ClashConfig,
        profile::{ManagedProfilePath, Profiles, ScriptRuntime},
        runtime::{
            executor::{PortError, ScriptRunner, StepLogEntry},
            value::ConfigValue,
        },
    };

    struct EmptyContent;
    impl ProfileContentSource for EmptyContent {
        fn read(&self, _: &ManagedProfilePath) -> Result<String, PortError> {
            Err("no managed files expected in the bare profile fixture".into())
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

    #[tokio::test]
    async fn rejected_build_names_its_own_unpublished_candidate() {
        let temp = tempfile::tempdir().unwrap();
        let paths = runtime::RuntimePaths::from_config_root(temp.path().to_path_buf());
        let output = paths.product().to_owned();
        let builder = Arc::new(
            RuntimeBuildService::new(
                Arc::new(EmptyContent),
                Arc::new(|core| {
                    crate::client::core_spec::resolve_with(core, |_, _| {
                        Ok(std::path::PathBuf::from("/tmp/chimera-test-core"))
                    })
                }),
                paths,
                Arc::new(|| Ok(Box::new(EchoRunner))),
            )
            .with_final_artifact_policy(FinalArtifactPolicy {
                forbidden_top_level_keys: vec!["mode".into()],
                ..Default::default()
            }),
        );
        let manager = PersistentStateManagerSetup::<Profiles>::builder()
            .config_path(
                camino::Utf8PathBuf::from_path_buf(temp.path().join("profiles.yaml")).unwrap(),
            )
            .assemble()
            .from_state(Profiles::default())
            .await
            .unwrap();
        let reader =
            ProfileContentReader::new(manager.snapshot_handle(), ProfileContentLock::default());
        let lifecycle = Arc::new(RuntimeLifecycle::default());
        let session = crate::client::ports::RuntimePreparationSession {
            revisions: lifecycle.revision_allocator(),
            ports: Arc::new(SessionPortResolver::new(lifecycle)),
        };
        let preparation = RuntimePreparation::new(reader, builder.clone(), session);
        let app = ChimeraAppConfig {
            core: ClashCore::Mihomo,
            enable_builtin_enhanced: false,
            ..Default::default()
        };
        let (_, inputs) = preparation
            .capture_committed_inputs(app, ClashConfig::default())
            .await;
        let result = preparation.prepare_candidate_inputs(inputs).await;
        let Err(chimera_runtime_values::runtime_error::RuntimeError::BuildRuntime {
            candidate_snapshot_id: Some(id),
            source: RuntimeBuildError::PolicyViolation { .. },
        }) = result
        else {
            panic!("expected a rejected candidate")
        };
        assert!(!output.exists());
        builder
            .candidates
            .inspect(&id, |archive, stage| {
                assert_eq!(
                    stage,
                    crate::client::runtime_inspection::CandidateStage::Built
                );
                assert!(archive.halted.is_none());
                assert!(
                    archive
                        .graph
                        .restore(archive.final_node)
                        .unwrap()
                        .get("mode")
                        .is_some()
                );
                Ok(())
            })
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn real_builder_and_ref_preparation_share_bytes_without_precommit_publication() {
        let temp = tempfile::tempdir().unwrap();
        let paths = runtime::RuntimePaths::from_config_root(temp.path().to_path_buf());
        let output = paths.product().to_owned();
        let builder = Arc::new(RuntimeBuildService::new(
            Arc::new(EmptyContent),
            Arc::new(|core| {
                crate::client::core_spec::resolve_with(core, |_, _| {
                    Ok(std::path::PathBuf::from("/tmp/chimera-test-core"))
                })
            }),
            paths,
            Arc::new(|| Ok(Box::new(EchoRunner))),
        ));
        let manager = PersistentStateManagerSetup::<Profiles>::builder()
            .config_path(
                camino::Utf8PathBuf::from_path_buf(temp.path().join("profiles.yaml")).unwrap(),
            )
            .assemble()
            .from_state(Profiles::default())
            .await
            .unwrap();
        let reader =
            ProfileContentReader::new(manager.snapshot_handle(), ProfileContentLock::default());
        let lifecycle = Arc::new(RuntimeLifecycle::default());
        let session = crate::client::ports::RuntimePreparationSession {
            revisions: lifecycle.revision_allocator(),
            ports: Arc::new(SessionPortResolver::new(lifecycle)),
        };
        let preparation = RuntimePreparation::new(reader, builder, session);
        let app = ChimeraAppConfig {
            core: ClashCore::Mihomo,
            enable_builtin_enhanced: false,
            ..Default::default()
        };
        let (_, inputs) = preparation
            .capture_committed_inputs(app, ClashConfig::default())
            .await;
        let direct_input = inputs.clone();
        let prepared = preparation.prepare_candidate_inputs(inputs).await.unwrap();
        let direct = RuntimeBuildService::build_from_source(
            prepared.snapshot.revision,
            RuntimeBuildInput {
                profiles: direct_input.profiles,
                clash: direct_input.clash,
                app: direct_input.app,
                resolved_ports: prepared.ports.bindings().clone(),
            },
            Arc::new(EmptyContent),
            BTreeMap::new(),
            Arc::new(|| Ok(Box::new(EchoRunner))),
            true,
        )
        .await
        .unwrap();
        assert_eq!(direct.product_bytes(), prepared.snapshot.product_bytes());
        assert_eq!(direct.product_sha256, prepared.snapshot.product_sha256);
        assert!(
            direct
                .product_bytes()
                .starts_with(b"# Generated by Clash Chimera\n\n")
        );
        assert_eq!(
            prepared.intent.config_text.as_bytes(),
            prepared.snapshot.product_bytes(),
            "the check must use the exact same bytes the builder would publish",
        );
        assert!(Arc::ptr_eq(
            &prepared.intent.config_text,
            &prepared.snapshot.config_text()
        ));
        assert_eq!(
            serde_yaml::from_str::<serde_json::Value>(prepared.snapshot.runtime_yaml()).unwrap(),
            prepared.snapshot.config_json().unwrap()
        );
        assert_eq!(
            prepared.intent.digest,
            chimera_core_manager::payload_digest(prepared.snapshot.product_bytes()),
        );
        assert!(!output.exists(), "preflight must not write runtime product");
        preparation.publish(&prepared.snapshot).await.unwrap();
        assert_eq!(
            tokio::fs::read(&output).await.unwrap(),
            prepared.snapshot.product_bytes()
        );
    }

    #[tokio::test]
    async fn builder_capture_and_core_spec_use_injected_ports() {
        let temp = tempfile::tempdir().unwrap();
        let builder = RuntimeBuildService::new(
            Arc::new(EmptyContent),
            Arc::new(|core| {
                crate::client::core_spec::resolve_with(core, |_, _| {
                    Ok(std::path::PathBuf::from("/tmp/chimera-test-core"))
                })
            }),
            runtime::RuntimePaths::from_config_root(temp.path().to_path_buf()),
            Arc::new(|| Ok(Box::new(EchoRunner))),
        );
        assert!(
            builder
                .capture_content(&Profiles::default())
                .await
                .0
                .is_empty()
        );
        let spec = builder
            .core_spec(&ClashCore::ChimeraClientAlpha)
            .await
            .unwrap();
        assert_eq!(spec.kind, chimera_core_manager::CoreKind::ChimeraClient);
    }
}
