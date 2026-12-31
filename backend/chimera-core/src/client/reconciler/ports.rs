use super::super::runtime;
use chimera_contracts::runtime_error::RuntimeCheckUnavailable;

use crate::client::core_spec::CoreSpecError;
use async_trait::async_trait;
use chimera_config::runtime::executor::{PortError, ScriptRunner};
use chimera_contracts::publish::PublishRuntimeError;
use chimera_profile_transform::RuntimeBuildError;
use std::sync::Arc;

use chimera_config::application::ClashCore;
use chimera_profile_transform::BuildFailure;
/// A failed build, with the candidate it had produced when it failed after
/// the pipeline recorded any step.
#[derive(Debug)]
pub struct RuntimeBuildFailure {
    pub error: RuntimeBuildError,
    pub(in crate::client) candidate:
        Option<Box<crate::client::candidate_inspection::CandidateEvidence>>,
}

impl From<RuntimeBuildError> for RuntimeBuildFailure {
    fn from(error: RuntimeBuildError) -> Self {
        Self {
            error,
            candidate: None,
        }
    }
}

impl RuntimeBuildFailure {
    pub(in crate::client) fn of_build(
        revision: runtime::RuntimeRevision,
        target_core: ClashCore,
        failure: BuildFailure,
    ) -> Self {
        let BuildFailure { error, candidate } = failure;
        let candidate = candidate.map(|candidate| {
            Box::new(
                crate::client::candidate_inspection::CandidateEvidence::of_build(
                    revision,
                    target_core,
                    candidate,
                    &error,
                ),
            )
        });
        Self { error, candidate }
    }
}

/// Builds a script runner on the blocking thread that will use and drop it.
pub type ScriptRunnerFactory = dyn Fn() -> Result<Box<dyn ScriptRunner>, PortError> + Send + Sync;

#[async_trait]
pub trait RuntimeBuildPort: Send + Sync + 'static {
    fn candidates(&self) -> Option<Arc<crate::client::candidate_inspection::CandidateStore>> {
        None
    }
    async fn capture_content(
        &self,
        profiles: &chimera_config::profile::Profiles,
    ) -> super::inputs::FrozenProfileContent;
    async fn core_spec(
        &self,
        core: &chimera_config::application::ClashCore,
    ) -> Result<chimera_core_manager::CoreSpec, CoreSpecError>;
    /// Builds a candidate runtime from explicit inputs. The resolved ports are
    /// one of them: resolving inside the build would hide a probe that races
    /// the running core and would tie the build to a shared port cache.
    async fn build(
        &self,
        revision: runtime::RuntimeRevision,
        inputs: super::inputs::RuntimeInputs,
        ports: chimera_config::runtime::executor::ResolvedPortBindings,
        strict_transforms: bool,
    ) -> Result<Arc<runtime::RuntimeSnapshot>, RuntimeBuildFailure>;
    async fn retain_failure(
        &self,
        failure: RuntimeBuildFailure,
    ) -> chimera_runtime_values::runtime_error::RuntimeError {
        chimera_runtime_values::runtime_error::RuntimeError::BuildRuntime {
            source: failure.error,
            candidate_snapshot_id: None,
        }
    }

    async fn publish(&self, snapshot: &runtime::RuntimeSnapshot)
    -> Result<(), PublishRuntimeError>;
    async fn extract_script_manifest(
        &self,
        _runtime: chimera_config::profile::ScriptRuntime,
        _source: String,
    ) -> Result<Option<chimera_config::script_transform::ScriptManifest>, String> {
        Ok(None)
    }
}

/// One advisory check of a candidate runtime. The document is the built
/// `RuntimeIntent`, never a re-serialization: the check and the reconcile have
/// to consume the identical to-be-committed bytes.
pub struct RuntimeCheckRequest<'a> {
    pub service_mode: bool,
    pub enabling: bool,
    pub core: chimera_config::application::ClashCore,
    pub core_spec: chimera_core_manager::CoreSpec,
    pub intent: &'a crate::actor_v2::intent::RuntimeIntent,
}

/// What the core said about a candidate document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeCheckOutcome {
    /// The core's own validation accepted the document.
    Passed,
    /// The core rejected it. Deterministic: the same bytes fail again.
    Rejected {
        kind: Option<chimera_core_manager::CoreErrorKind>,
        message: String,
    },
    Unavailable(RuntimeCheckUnavailable),
}

/// The check capability, as the application consumes it.
#[async_trait]
pub trait RuntimeValidatorPort: Send + Sync + 'static {
    async fn check(&self, request: RuntimeCheckRequest<'_>) -> RuntimeCheckOutcome;
}

impl RuntimeCheckOutcome {
    pub fn check_record(&self) -> super::check_record::CheckRecord {
        use super::check_record::CheckRecord;

        match self {
            Self::Passed => CheckRecord::Passed,
            Self::Rejected { message, .. } => CheckRecord::Rejected(message.clone()),
            Self::Unavailable(
                RuntimeCheckUnavailable::NoEndpoint { reason }
                | RuntimeCheckUnavailable::HostUnsupported { reason, .. },
            ) => CheckRecord::Skipped(reason.clone()),
            Self::Unavailable(
                RuntimeCheckUnavailable::CandidateUnavailable { reason }
                | RuntimeCheckUnavailable::NotChecked { reason }
                | RuntimeCheckUnavailable::Other { reason },
            ) => CheckRecord::Unserviceable(reason.clone()),
            Self::Unavailable(RuntimeCheckUnavailable::Backend { message, .. }) => {
                CheckRecord::Unserviceable(message.clone())
            }
        }
    }
}

/// Durable storage for the reconciler's explicit start/stop core lifecycle intent.
#[async_trait]
pub(in crate::client) trait CoreRunIntentStore: Send + Sync + 'static {
    async fn persist(
        &self,
        intent: chimera_config::application::CoreRunIntent,
    ) -> anyhow::Result<()>;
}
