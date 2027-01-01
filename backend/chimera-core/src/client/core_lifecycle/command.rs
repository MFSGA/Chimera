//! Shared lifecycle commands. Only the system proxy handle is host-specific.
#[cfg(any(test, feature = "test-support"))]
use super::ports::FixtureTransition;
use super::ports::PreparedCoreBinary;
use crate::client::reconciler::{plan::Trigger, workflow::AdmissionCommand};
#[cfg(any(test, feature = "test-support"))]
use chimera_config::application::ChimeraAppConfigPatch;
#[cfg(any(test, feature = "test-support"))]
use chimera_config::application::ClashCore;
use std::sync::Arc;
#[cfg(any(test, feature = "test-support"))]
use std::sync::atomic::AtomicBool;

/// The Source commit is final even when the runtime is still pending in the
/// checked Core mailbox. Never report pending checked work as an inline apply.
#[cfg(any(test, feature = "test-support"))]
pub struct ApplicationPatchResult {
    pub degradations: Vec<crate::client::mutation_outcome::Degradation>,
    /// Durable CAS version already delivered to the sole Reconciler.
    pub notified_version: Option<u64>,
}

pub enum Command<P> {
    #[cfg(any(test, feature = "test-support"))]
    ProfileMutation(Box<crate::client::reconciler::workflow_mutation::MutationRequest>),
    Shutdown,
    /// Explicit user intent, distinct from automatic reconciliation.
    StartCore,
    StopCore,
    #[cfg(any(test, feature = "test-support"))]
    PatchApplicationConfig {
        patch: ChimeraAppConfigPatch,
        service_connected: bool,
        /// Reply after the source commit; runtime failures are degradations,
        /// not evidence that the committed application.yaml rolled back.
        degradations: tokio::sync::oneshot::Sender<ApplicationPatchResult>,
        /// Captured by the old actor completion path until the ref single
        /// Reconciler owns both source-version and applied-target status.
        runtime_converged: Arc<AtomicBool>,
    },
    DisableStaleSystemProxy {
        system_proxy: P,
        expected_port: u16,
        expected_core_state_changed_at: i64,
        desired_before: bool,
        original: chimera_contracts::system_proxy::OsProxyConfig,
        notifications: Arc<dyn crate::client::effects::ports::CommitNotifications>,
        persist_legacy_mirror: Arc<dyn Fn() -> anyhow::Result<()> + Send + Sync>,
    },
    /// Retired production entry. Legacy actor tests retain the old adapter.
    #[cfg(any(test, feature = "test-support"))]
    SelectCore(ClashCore),
    RecoverCore,
    /// Re-evaluate the runtime owner after Service readiness changes.
    FollowService {
        operation_id: chimera_core_manager::OperationId,
        #[cfg(any(test, feature = "test-support"))]
        transition: FixtureTransition,
    },
    StartupReconcile {
        operation_id: chimera_core_manager::OperationId,
        #[cfg(any(test, feature = "test-support"))]
        transition: FixtureTransition,
    },
    RecoverStartup {
        operation_id: chimera_core_manager::OperationId,
        #[cfg(any(test, feature = "test-support"))]
        transition: FixtureTransition,
    },
    RetryStartup {
        operation_id: chimera_core_manager::OperationId,
        identity: String,
        #[cfg(any(test, feature = "test-support"))]
        transition: FixtureTransition,
    },
    CacheStartupUnsettled {
        operation_id: chimera_core_manager::OperationId,
        reason: String,
    },
    Reconcile,
    InterruptConnections {
        reply: tokio::sync::oneshot::Sender<Option<chimera_contracts::runtime::Degradation>>,
    },
    /// The exact upstream checked bytes, handed from the only lifecycle
    /// mailbox into the existing CoreFacade mutation executor. No rebuild.
    ApplyChecked {
        prepared: super::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
        domain: crate::client::reconciler::committed::SourceDomain,
        version: chimera_state_engine::Version,
        authority: Arc<dyn crate::client::reconciler::authority::RuntimeSourceAuthority>,
        interrupt_mode: bool,
    },
    /// One source notification requests a latest-committed-target round.
    ReconcileSource,
    ScriptStorageCommitted {
        revision: u64,
    },
    /// Ref release-owed maintenance; no Core submit or startup handoff.
    MaintainServiceRelease,
    RetryDeferredProfiles {
        digest: String,
    },
    #[cfg(any(test, feature = "test-support"))]
    ReconcileProfiles {
        profiles: Arc<chimera_config::profile::Profiles>,
        staged_content: std::collections::BTreeMap<String, String>,
    },
    ReplaceCoreBinary(
        PreparedCoreBinary,
        Arc<tokio::sync::OwnedRwLockReadGuard<()>>,
    ),
    Service {
        _lease: Arc<tokio::sync::OwnedRwLockReadGuard<()>>,
        operation: super::ServiceOperation,
        #[cfg(any(test, feature = "test-support"))]
        transition: FixtureTransition,
    },
    ServiceEndpointDown(#[cfg(any(test, feature = "test-support"))] FixtureTransition),
}

impl<P> Command<P> {
    pub fn replace_core_binary(
        artifact: PreparedCoreBinary,
        handoff: Arc<tokio::sync::RwLock<()>>,
    ) -> anyhow::Result<Self> {
        let Ok(lease) = handoff.try_read_owned() else {
            let reason = chimera_contracts::core_compat::BlockReason::Busy;
            crate::client::reconciler::worker::finish_binary_progress(
                artifact.progress.as_ref(),
                Some(&reason.to_string()),
            );
            return Err(reason.into());
        };
        Ok(Self::ReplaceCoreBinary(artifact, Arc::new(lease)))
    }
}

pub fn admission_command<P>(command: &Command<P>) -> AdmissionCommand {
    match command {
        Command::StopCore => AdmissionCommand::Stop,
        Command::StartCore => AdmissionCommand::Start,
        Command::ApplyChecked {
            domain,
            version,
            prepared,
            ..
        } => AdmissionCommand::Checked {
            domain: *domain,
            version: *version,
            has_target: prepared.target.is_some(),
        },
        Command::Reconcile
        | Command::ReconcileSource
        | Command::ScriptStorageCommitted { .. }
        | Command::RetryDeferredProfiles { .. }
        | Command::RecoverCore
        | Command::RecoverStartup { .. }
        | Command::RetryStartup { .. }
        | Command::FollowService { .. } => AdmissionCommand::Automatic,
        #[cfg(any(test, feature = "test-support"))]
        Command::ReconcileProfiles { .. } => AdmissionCommand::Automatic,
        _ => AdmissionCommand::Other,
    }
}

pub fn runtime_trigger<P>(command: &Command<P>) -> Trigger {
    match command {
        Command::StartCore => Trigger::Start,
        Command::StopCore => Trigger::Stop,
        Command::Shutdown => Trigger::Shutdown,
        Command::Reconcile => Trigger::Retry,
        Command::InterruptConnections { .. } => Trigger::InterruptConnections,
        Command::ReconcileSource
        | Command::ScriptStorageCommitted { .. }
        | Command::ApplyChecked { .. } => Trigger::SourceCommitted,
        Command::MaintainServiceRelease => Trigger::ServiceRelease,
        Command::StartupReconcile { .. } | Command::RecoverStartup { .. } => Trigger::Startup,
        Command::RetryStartup { .. } => Trigger::Retry,
        Command::FollowService { .. } => Trigger::ServiceReadiness,
        Command::ReplaceCoreBinary(..) => Trigger::BinaryReplaced { restart: false },
        #[cfg(any(test, feature = "test-support"))]
        Command::ProfileMutation(_) => Trigger::Mutation,
        Command::RecoverCore => Trigger::CoreChanged,
        Command::RetryDeferredProfiles { .. } => Trigger::Tick,
        _ => Trigger::ServiceOperation,
    }
}
