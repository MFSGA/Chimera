use std::sync::Arc;

use anyhow::Result;
use chimera_config::{
    application::ChimeraAppConfig, clash::config::ClashConfig, profile::Profiles,
};
use chimera_core_manager::{CoreSpec, LocalIpcPolicy, LocalIpcSettings};

use super::{
    super::{ports::SessionPortResolver, runtime},
    ports::RuntimeBuildPort,
};
use crate::actor_v2::intent::RuntimeIntentBuilder;
use crate::client::core_lifecycle::ports::{PreparedRuntime, RuntimePreparationPort};
use crate::client::core_spec::CoreSpecError;
use chimera_contracts::{
    publish::PublishRuntimeError,
    runtime_error::{AllocateRuntimeRevisionSnafu, ResolvePortSnafu, RuntimeError},
};
use snafu::ResultExt as _;

use crate::client::candidate_inspection::{CandidateEvidence, CandidateSource};
/// A preparation that failed, with the candidate its build had produced.
#[derive(Debug)]
pub(in crate::client) struct PrepareFailure {
    pub error: RuntimeError,
    pub candidate: Option<Box<CandidateEvidence>>,
}

impl From<RuntimeError> for PrepareFailure {
    fn from(error: RuntimeError) -> Self {
        Self {
            error,
            candidate: None,
        }
    }
}

impl From<super::ports::RuntimeBuildFailure> for PrepareFailure {
    fn from(failure: super::ports::RuntimeBuildFailure) -> Self {
        Self {
            error: RuntimeError::BuildRuntime {
                source: failure.error,
                candidate_snapshot_id: None,
            },
            candidate: failure.candidate,
        }
    }
}
impl PrepareFailure {
    pub(in crate::client) async fn keep(
        self,
        candidates: Option<Arc<crate::client::candidate_inspection::CandidateStore>>,
        source: Option<CandidateSource>,
    ) -> RuntimeError {
        let Self { error, candidate } = self;
        let (Some(candidates), Some(candidate)) = (candidates, candidate) else {
            return error;
        };
        match candidates.save((*candidate).from_source(source)).await {
            Some(id) => error.with_candidate_snapshot_id(id),
            None => error,
        }
    }
}
/// Read-only view of the monotonic script storage revision counter.
#[derive(Clone, Default)]
pub struct ScriptStorageRevisionReader(Option<Arc<dyn Fn() -> u64 + Send + Sync>>);

impl ScriptStorageRevisionReader {
    pub fn from_storage(storage: Option<&Arc<crate::script_storage::ScriptStorage>>) -> Self {
        Self(storage.map(|store| {
            let store = Arc::clone(store);
            Arc::new(move || store.current_revision()) as Arc<dyn Fn() -> u64 + Send + Sync>
        }))
    }

    pub(crate) fn read(&self) -> u64 {
        self.0.as_ref().map_or(0, |reader| reader())
    }
}

/// Builds runtime candidates from committed source config. It holds read-only
/// state handles, never a domain client: build capture must not write the source
/// domains it reads.
pub struct RuntimePreparation {
    profile_content: crate::state::mutation::ProfileContentReader,
    builder: Arc<dyn RuntimeBuildPort>,
    ports: Arc<SessionPortResolver>,
    revisions: runtime::RuntimeRevisionAllocator,
    script_storage_revision: ScriptStorageRevisionReader,
}

impl RuntimePreparation {
    pub(super) fn candidates(
        &self,
    ) -> Option<Arc<crate::client::candidate_inspection::CandidateStore>> {
        self.builder.candidates()
    }
    pub(super) async fn keep(
        &self,
        error: RuntimeError,
        snapshot: &super::super::runtime::RuntimeSnapshot,
    ) -> RuntimeError {
        self.keep_from(error, snapshot, None).await
    }
    pub(super) async fn keep_from(
        &self,
        error: RuntimeError,
        snapshot: &super::super::runtime::RuntimeSnapshot,
        source: Option<crate::client::candidate_inspection::CandidateSource>,
    ) -> RuntimeError {
        if !error.carries_candidate_snapshot_id() || error.candidate_snapshot_id().is_some() {
            return error;
        }
        let Some(store) = self.candidates() else {
            return error;
        };
        let evidence = super::super::candidate_inspection::CandidateEvidence::of_snapshot(snapshot)
            .from_source(source);
        match store.save(evidence).await {
            Some(id) => error.with_candidate_snapshot_id(id),
            None => error,
        }
    }

    fn new(
        profile_content: crate::state::mutation::ProfileContentReader,
        builder: Arc<dyn RuntimeBuildPort>,
        ports: Arc<SessionPortResolver>,
    ) -> Self {
        Self {
            profile_content,
            builder,
            ports,
            revisions: runtime::RuntimeRevisionAllocator::new(),
            script_storage_revision: ScriptStorageRevisionReader::default(),
        }
    }

    pub(super) fn with_revisions(mut self, revisions: runtime::RuntimeRevisionAllocator) -> Self {
        self.revisions = revisions;
        self
    }

    pub(super) fn with_script_storage_revision(
        mut self,
        script_storage_revision: ScriptStorageRevisionReader,
    ) -> Self {
        self.script_storage_revision = script_storage_revision;
        self
    }

    /// Only compose a live preparation with the Core-owned session.
    pub fn from_session(
        profile_content: crate::state::mutation::ProfileContentReader,
        builder: Arc<dyn RuntimeBuildPort>,
        session: crate::client::ports::RuntimePreparationSession,
    ) -> Self {
        let reader = profile_content.script_storage_revision.clone();
        let revisions = session.snapshot_store().revision_allocator();
        Self::new(profile_content, builder, session.ports)
            .with_revisions(revisions)
            .with_script_storage_revision(reader)
    }
    #[cfg(any(test, feature = "test-support"))]
    pub async fn prepare(
        &self,
        profiles: Arc<Profiles>,
        clash: ClashConfig,
        app: ChimeraAppConfig,
    ) -> Result<PreparedRuntime> {
        let inputs = self.capture_inputs(app, clash, profiles).await?;
        Ok(self
            .prepare_inputs(inputs)
            .await
            .map_err(|failure| failure.error)?)
    }

    pub async fn capture_inputs(
        &self,
        app: ChimeraAppConfig,
        clash: ClashConfig,
        profiles: Arc<Profiles>,
    ) -> Result<super::inputs::RuntimeInputs, RuntimeError> {
        let script_storage_revision = self.script_storage_revision.read();
        let content = self
            .profile_content
            .candidate(self.builder.capture_content(&profiles))
            .await
            .map_err(Self::capture_unavailable)?;
        Ok(super::inputs::RuntimeInputs {
            app,
            clash,
            profiles,
            content,
            script_storage_revision,
        })
    }

    pub async fn capture_committed_inputs(
        &self,
        app: ChimeraAppConfig,
        clash: ClashConfig,
    ) -> Result<(chimera_state_engine::Version, super::inputs::RuntimeInputs), RuntimeError> {
        let revision_reader = self.script_storage_revision.clone();
        self.profile_content
            .committed(|profiles| async move {
                let script_storage_revision = revision_reader.read();
                let content = self.builder.capture_content(&profiles.state).await;
                (
                    profiles.version,
                    super::inputs::RuntimeInputs {
                        app,
                        clash,
                        profiles: Arc::new(profiles.state.clone()),
                        content,
                        script_storage_revision,
                    },
                )
            })
            .await
            .map_err(Self::capture_unavailable)
    }

    pub(super) fn source_versions(&self) -> (chimera_state_engine::Version, u64) {
        (
            self.profile_content.committed_version(),
            self.script_storage_revision.read(),
        )
    }

    fn capture_unavailable(error: ProfileRecoveryRequired) -> RuntimeError {
        RuntimeError::CheckUnavailable {
            reason: chimera_runtime_values::check::RuntimeCheckUnavailable::Backend {
                kind: None,
                message: error.to_string(),
                retryable: error == ProfileRecoveryRequired::Journal,
            },
            candidate_snapshot_id: None,
        }
    }

    /// Prepares a committed target, keeping failed transforms lenient. A
    /// failure keeps the candidate its build had produced.
    pub(in crate::client) async fn prepare_inputs(
        &self,
        inputs: super::inputs::RuntimeInputs,
    ) -> Result<PreparedRuntime, PrepareFailure> {
        self.prepare_inputs_with_policy(inputs, false).await
    }

    /// Prepares a candidate for the check, refusing failed transforms. A
    /// failure keeps the candidate its build had produced.
    pub(in crate::client) async fn prepare_candidate_inputs(
        &self,
        inputs: super::inputs::RuntimeInputs,
    ) -> Result<PreparedRuntime, PrepareFailure> {
        self.prepare_inputs_with_policy(inputs, true).await
    }

    async fn prepare_inputs_with_policy(
        &self,
        inputs: super::inputs::RuntimeInputs,
        strict_transforms: bool,
    ) -> Result<PreparedRuntime, PrepareFailure> {
        let revision = self
            .revisions
            .allocate()
            .context(AllocateRuntimeRevisionSnafu)?;
        let local_ipc = runtime_local_ipc(&inputs.clash);
        // A candidate resolution, not an active one: nothing here touches the
        // confirmed binding, so a build that is never applied leaves the
        // running instance's ports alone (v2 §6.2).
        let ports = self
            .ports
            .resolve_candidate(&inputs.clash)
            .context(ResolvePortSnafu)?;
        let target = inputs.target_key();
        let profiles = inputs.profiles.clone();
        let snapshot = match self
            .builder
            .build(
                revision,
                inputs,
                ports.bindings().clone(),
                strict_transforms,
            )
            .await
        {
            Ok(snapshot) => snapshot,
            Err(failure) => {
                if strict_transforms {
                    crate::client::runtime_build::publish_transform_failure(
                        &self.ports.runtime(),
                        &failure.error,
                        &profiles,
                        revision,
                    );
                }
                return Err(failure.into());
            }
        };
        prepared_runtime_from_snapshot(snapshot, ports, target, local_ipc)
            .map_err(PrepareFailure::from)
    }
}

/// Core command options derive from the same typed Clash input on every path.
pub fn runtime_local_ipc(clash: &ClashConfig) -> LocalIpcSettings {
    LocalIpcSettings {
        policy: match clash.clash_control_channel {
            chimera_config::clash::config::ClashControlChannel::PreferIpc => LocalIpcPolicy::Prefer,
            chimera_config::clash::config::ClashControlChannel::HttpOnly => LocalIpcPolicy::Disable,
        },
        keep_http_controller: !clash.clash_ipc_disable_http_controller,
    }
}

/// One exact-byte intent constructor for all prepared runtime admissions.
pub fn prepared_runtime_from_snapshot(
    snapshot: Arc<runtime::RuntimeSnapshot>,
    ports: crate::client::ports::CandidatePortBindings,
    target: Option<String>,
    local_ipc: LocalIpcSettings,
) -> Result<PreparedRuntime, RuntimeError> {
    let intent = RuntimeIntentBuilder::build(
        (&snapshot.target_core).into(),
        snapshot.config_text(),
        local_ipc,
    );
    Ok(PreparedRuntime {
        snapshot,
        intent: Arc::new(intent),
        ports,
        target,
    })
}

#[async_trait::async_trait]
impl RuntimePreparationPort for RuntimePreparation {
    async fn publish(
        &self,
        snapshot: &runtime::RuntimeSnapshot,
    ) -> Result<(), PublishRuntimeError> {
        self.builder.publish(snapshot).await
    }

    async fn core_spec(
        &self,
        core: &chimera_config::application::ClashCore,
    ) -> Result<CoreSpec, CoreSpecError> {
        self.builder.core_spec(core).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use crate::state::PersistentStateManagerSetup;
    use crate::{
        client::{
            reconciler::inputs::{FrozenProfileContent, RuntimeInputs},
            runtime::{RuntimeSnapshot, RuntimeSnapshotStore},
        },
        state::mutation::ProfileContentLock,
    };
    use chimera_config::{application::ClashCore, clash::config::ClashControlChannel};

    #[derive(Default)]
    struct RecordingBuildPort {
        strict: Mutex<Vec<bool>>,
        reject: Mutex<Option<crate::client::runtime_build::RuntimeBuildError>>,
    }

    #[async_trait::async_trait]
    impl RuntimeBuildPort for RecordingBuildPort {
        async fn capture_content(&self, _: &Profiles) -> FrozenProfileContent {
            FrozenProfileContent::default()
        }

        async fn core_spec(
            &self,
            core: &ClashCore,
        ) -> std::result::Result<CoreSpec, CoreSpecError> {
            crate::client::core_spec::resolve_with(core, |_, _| {
                Ok(std::path::PathBuf::from("/tmp/chimera-fixture-core"))
            })
        }

        async fn build(
            &self,
            revision: runtime::RuntimeRevision,
            inputs: RuntimeInputs,
            _: chimera_config::runtime::executor::ResolvedPortBindings,
            strict_transforms: bool,
        ) -> std::result::Result<
            Arc<RuntimeSnapshot>,
            crate::client::reconciler::ports::RuntimeBuildFailure,
        > {
            self.strict.lock().unwrap().push(strict_transforms);
            if let Some(error) = self.reject.lock().unwrap().take() {
                return Err(error.into());
            }
            Ok(Arc::new(RuntimeSnapshot::new(
                revision,
                inputs.app.core,
                b"mode: rule\n".to_vec(),
                serde_yaml::Mapping::new(),
            )))
        }

        async fn publish(
            &self,
            _: &RuntimeSnapshot,
        ) -> std::result::Result<(), PublishRuntimeError> {
            Ok(())
        }
    }

    async fn preparation() -> (RuntimePreparation, Arc<RecordingBuildPort>) {
        let path = camino::Utf8PathBuf::from_path_buf(
            tempfile::tempdir().unwrap().path().join("profiles.yaml"),
        )
        .unwrap();
        let manager = PersistentStateManagerSetup::<Profiles>::builder()
            .config_path(path)
            .assemble()
            .from_state(Profiles::default())
            .await
            .unwrap();
        let reader = crate::state::mutation::ProfileContentReader::new(
            manager.snapshot_handle(),
            ProfileContentLock::default(),
        );
        let builder = Arc::new(RecordingBuildPort::default());
        let lifecycle = RuntimeSnapshotStore::default();
        let session = crate::client::ports::RuntimePreparationSession {
            ports: Arc::new(SessionPortResolver::new(lifecycle)),
        };
        (
            RuntimePreparation::from_session(reader, builder.clone(), session),
            builder,
        )
    }

    #[tokio::test]
    async fn reference_preparation_freezes_committed_inputs_and_reuses_exact_bytes() {
        let (preparation, builder) = preparation().await;
        let app = ChimeraAppConfig {
            core: ClashCore::Mihomo,
            ..Default::default()
        };
        let clash = ClashConfig::default();
        let (version, inputs) = preparation
            .capture_committed_inputs(app, clash)
            .await
            .unwrap();
        assert_eq!(version, crate::state::Version::new(0));
        let expected_target = inputs.target_key();
        let prepared = preparation.prepare_inputs(inputs).await.unwrap();
        assert_eq!(prepared.target, expected_target);
        assert_eq!(prepared.snapshot.product_bytes(), b"mode: rule\n");
        assert_eq!(prepared.intent.config_text.as_ref(), "mode: rule\n");
        assert_eq!(
            prepared.intent.digest,
            chimera_core_manager::payload_digest(prepared.snapshot.product_bytes())
        );
        assert_eq!(builder.strict.lock().unwrap().as_slice(), &[false]);
    }

    #[tokio::test]
    async fn candidate_preparation_is_strict_and_does_not_confirm_ports() {
        let (preparation, builder) = preparation().await;
        let app = ChimeraAppConfig {
            core: ClashCore::ChimeraClient,
            ..Default::default()
        };
        let mut clash = ClashConfig::default();
        clash.clash_control_channel = ClashControlChannel::HttpOnly;
        let inputs = preparation
            .capture_inputs(app, clash, Arc::new(Profiles::default()))
            .await
            .unwrap();
        let prepared = preparation.prepare_candidate_inputs(inputs).await.unwrap();
        assert_eq!(prepared.snapshot.target_core, ClashCore::ChimeraClient);
        assert_eq!(prepared.intent.local_ipc.policy, LocalIpcPolicy::Disable);
        assert_eq!(builder.strict.lock().unwrap().as_slice(), &[true]);
        assert!(prepared.target.is_some());
    }

    #[tokio::test]
    async fn rejected_transform_is_visible_without_publishing_the_candidate() {
        use crate::client::runtime_build::{RuntimeBuildError, RuntimeBuildLog};
        use chimera_config::{
            profile::{ProfileId, TransformKind},
            runtime::{
                executor::{StepLogEntry, StepLogLevel, TransformFailure},
                snapshot::OperatorTag,
            },
        };

        let (preparation, builder) = preparation().await;
        let inputs = preparation
            .capture_inputs(
                ChimeraAppConfig::default(),
                ClashConfig::default(),
                Arc::new(Profiles::default()),
            )
            .await
            .unwrap();
        *builder.reject.lock().unwrap() = Some(RuntimeBuildError::TransformsFailed {
            failures: vec![TransformFailure::Profile {
                id: "overlay".into(),
            }],
            logs: vec![RuntimeBuildLog {
                tag: OperatorTag::GlobalTransform {
                    selected_profile_id: None,
                    transform_profile_id: ProfileId("overlay".into()),
                    transform_kind: TransformKind::Overlay,
                    step_index: 0,
                },
                entries: vec![StepLogEntry::new(StepLogLevel::Error, "invalid overlay")],
            }],
        });
        assert!(preparation.prepare_candidate_inputs(inputs).await.is_err());
        let state = preparation.ports.runtime().snapshot();
        let failure = state.last_transform_failure.unwrap();
        assert_eq!(failure.transform_uid, "overlay");
        assert_eq!(failure.message, "invalid overlay");
        assert!(failure.scope_uid.is_none());
        assert!(state.promoted.is_none() && state.applied.is_none());
    }
}

use crate::state::mutation::ProfileRecoveryRequired;
