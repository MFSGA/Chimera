//! ProfilesActor: single owner of the profiles document.
//! Tauri-free; every filesystem/network effect goes through the ports.

use std::{collections::HashMap, sync::Arc};

use crate::{
    profile_import::remote_import_definition,
    state::{PersistentStateManager, ReplaceIfVersionResult, Version},
};
use chimera_config::profile::{
    ConfigDefinition, ExternalMode, ExternalProfilePath, FolderId, LocalBinding,
    ManagedProfilePath, NewProfileRequest, ProfileDefinition, ProfileDependencyIndex,
    ProfileFolder, ProfileId, ProfileItem, ProfileLayout, ProfileMetadata, ProfileMetadataPatch,
    ProfileRevisionError, ProfileSource, ProfileValidationError, Profiles, ProxyGroupFolder,
    ProxyGroupLayout, RemoteProfileOptions, RemoteProfileOptionsPatch, RemoteSyncInterval,
    ScriptRuntime, SubscriptionInfo, TransformDefinition, TransformKind,
};
use chimera_contracts::profiles::{
    command_failure::{
        CommitFailureReason, MaterializationOperation, ProfileContentError, ProfileFailure,
    },
    error::{ProfileFileError, SubscriptionFetchError},
};
use chimera_contracts::{mutation::CommitAborted, runtime_error::RuntimeError};
use chimera_core_manager::OperationId;
use ractor::{Actor, ActorProcessingErr, ActorRef, RpcReplyPort};

use super::sources::{SourceLedger, SourcesSnapshot};
use crate::client::configuration::{SourceOrigin, SourceOutcome};
use crate::state::mutation::{ProfileContentLock, ProfileMutationPort, impact};
use chimera_migration::modules::profiles::ProfilesFormat;
use tokio::{sync::watch, task::JoinHandle};

use super::{
    jobs::{ProfileJobs, ProfileSyncContext},
    ports::{
        MaterializationReconcileReport, MaterializationResource, PreparedCleanup,
        ProfileDegradation, ProfileDegradationCode, ProfileDegradationPhase, ProfileFsPort,
        ProfileMaterializationPort, SubscriptionFetcher,
    },
    scheduler::ExternalWatchers,
};

#[derive(Debug, thiserror::Error)]
pub enum ProfilesError {
    #[error("profile not found: {0}")]
    ProfileNotFound(ProfileId),
    #[error(
        "profile {uid} is referenced and cannot be deleted (referrers: {referrers:?}, current: {current}, global_transforms: {global_transforms})"
    )]
    ProfileInUse {
        uid: ProfileId,
        referrers: Vec<ProfileId>,
        /// Referenced by the document-level `current` selection.
        current: bool,
        /// Referenced by the document-level `global_transforms` list.
        global_transforms: bool,
    },
    #[error("profile has no materialized file")]
    ProfileHasNoFile,
    #[error("validation failed: {0:?}")]
    ValidationFailed(Vec<ProfileValidationError>),
    #[error("the reorder list has {got} entries, expected {expected}")]
    ReorderListSizeMismatch { expected: usize, got: usize },
    #[error("the reorder list repeats {uid}")]
    ReorderListDuplicate { uid: ProfileId },
    #[error("profile is not a remote profile")]
    NotARemoteProfile,
    #[error("the file of profile {uid} is not writable (only managed local profiles are)")]
    ProfileFileNotWritable { uid: ProfileId },
    #[error("profile id collision: {uid}")]
    ProfileIdCollision { uid: ProfileId },
    #[error("a refresh of {uid} is already in progress")]
    RefreshInProgress { uid: ProfileId },
    #[error("profile {uid} was deleted during the refresh")]
    ProfileDeletedDuringRefresh { uid: ProfileId },
    #[error("profile {uid} changed during the refresh")]
    ProfileChangedDuringRefresh { uid: ProfileId },
    #[error("could not fingerprint the definition of {uid}")]
    FingerprintDefinition {
        uid: ProfileId,
        #[source]
        source: serde_yaml::Error,
    },
    #[error("refresh failed: {message}")]
    RefreshFailed { message: String },
    #[error("import failed: {message}")]
    ImportFailed { message: String },
    #[error("failed to persist profiles: {0}")]
    Persist(String),
    #[error("Profiles runtime candidate check failed: {0}")]
    RuntimeCheck(String),
    /// A source candidate failed before the file/Journal/MVCC transaction
    /// began. The REF CommitAborted variant distinguishes real rejection
    /// from an unavailable verdict and keeps the actual check cause.
    #[error("the profiles change was not committed: {source}")]
    Commit {
        #[source]
        source: CommitAborted,
    },
    #[error("profiles source transaction failed: {source}; staging cleanup: {cleanup:?}")]
    SourceTransaction {
        candidate_snapshot_id: Option<chimera_runtime_values::candidate::CandidateSnapshotId>,
        #[source]
        source: crate::state::ReplaceIfVersionError,
        /// Derived from the actual conditional-write result, never a string
        /// guessed from a user-visible error message.
        reason: Option<CommitFailureReason>,
        cleanup: Option<String>,
        /// Unmodified error objects from refused pre-commit compensations.
        cleanup_failures: Vec<anyhow::Error>,
    },
    #[error("profiles state version conflict: expected {expected}, actual {actual}")]
    VersionConflict {
        candidate_snapshot_id: Option<chimera_runtime_values::candidate::CandidateSnapshotId>,
        expected: u64,
        actual: u64,
    },
    #[error(
        "profiles state version conflict: expected {expected}, actual {actual}; staging cleanup failed: {cleanup}"
    )]
    ConflictCleanup {
        candidate_snapshot_id: Option<chimera_runtime_values::candidate::CandidateSnapshotId>,
        expected: u64,
        actual: u64,
        cleanup: String,
        /// The exact independent compensation/cancel errors, if any.
        cleanup_failures: Vec<anyhow::Error>,
    },
    #[error("failed to advance profile revision: {0}")]
    Revision(#[from] ProfileRevisionError),
    #[error("profile materialization failed: {0}")]
    Materialization(String),
    /// Retain the exact filesystem/journal port failure and its causal chain
    /// instead of discarding it when crossing spawn_blocking/anyhow.
    #[error("profile materialization failed: {context}: {source}")]
    MaterializationFile {
        candidate_snapshot_id: Option<chimera_runtime_values::candidate::CandidateSnapshotId>,
        context: &'static str,
        operation: Option<MaterializationOperation>,
        #[source]
        source: ProfileFileError,
    },
    #[error("subscription download failed for {url}: {source}")]
    FetchSubscription {
        url: url::Url,
        #[source]
        source: SubscriptionFetchError,
    },
    #[error("the downloaded content is not a valid profile: {source}")]
    ProfileContentRejected {
        #[source]
        source: ProfileContentError,
    },
    #[error("profiles actor rpc failed: {0}")]
    Rpc(String),
    #[error("profile sync job failed: {0}")]
    ProfileSyncJobs(#[from] chimera_jobs::Error),
    #[error("application is shutting down")]
    ShuttingDown,
}

impl ProfilesError {
    fn candidate_slot(
        &mut self,
    ) -> Option<&mut Option<chimera_runtime_values::candidate::CandidateSnapshotId>> {
        match self {
            Self::VersionConflict {
                candidate_snapshot_id,
                ..
            }
            | Self::ConflictCleanup {
                candidate_snapshot_id,
                ..
            }
            | Self::SourceTransaction {
                candidate_snapshot_id,
                ..
            }
            | Self::MaterializationFile {
                candidate_snapshot_id,
                ..
            } => Some(candidate_snapshot_id),
            Self::Commit { source } => source.candidate_slot(),
            _ => None,
        }
    }
    pub fn candidate_snapshot_id(
        &self,
    ) -> Option<&chimera_runtime_values::candidate::CandidateSnapshotId> {
        match self {
            Self::VersionConflict {
                candidate_snapshot_id,
                ..
            }
            | Self::ConflictCleanup {
                candidate_snapshot_id,
                ..
            }
            | Self::SourceTransaction {
                candidate_snapshot_id,
                ..
            }
            | Self::MaterializationFile {
                candidate_snapshot_id,
                ..
            } => candidate_snapshot_id.as_ref(),
            Self::Commit { source, .. } => source.candidate_snapshot_id(),
            _ => None,
        }
    }
    pub fn with_candidate_snapshot_id(
        mut self,
        id: chimera_runtime_values::candidate::CandidateSnapshotId,
    ) -> Self {
        if let Some(slot) = self.candidate_slot() {
            *slot = Some(id);
        }
        self
    }
    pub fn carries_candidate_snapshot_id(&self) -> bool {
        matches!(
            self,
            Self::VersionConflict { .. }
                | Self::ConflictCleanup { .. }
                | Self::SourceTransaction { .. }
                | Self::MaterializationFile { .. }
                | Self::Commit {
                    source: CommitAborted::WriteConfig { .. }
                        | CommitAborted::RecoverAfterWriteFailure { .. }
                }
        )
    }

    /// Project actual source categories and their available typed data.
    /// Legacy errors without a typed operational source retain only their
    /// actual owner category, never an invented filesystem or commit cause.
    pub fn typed_failure(&self) -> ProfileFailure {
        match self {
            Self::ProfileNotFound(uid) => ProfileFailure::ProfileNotFound { uid: uid.clone() },
            Self::ValidationFailed(errors) => ProfileFailure::ValidationFailed {
                errors: errors.clone(),
            },
            Self::VersionConflict {
                expected, actual, ..
            } => ProfileFailure::VersionConflict {
                expected: *expected,
                actual: *actual,
                cleanup: None,
            },
            Self::ConflictCleanup {
                expected,
                actual,
                cleanup,
                ..
            } => ProfileFailure::VersionConflict {
                expected: *expected,
                actual: *actual,
                cleanup: Some(cleanup.clone()),
            },
            Self::Revision(ProfileRevisionError::Overflow) => ProfileFailure::RevisionOverflow,
            Self::SourceTransaction {
                reason: Some(reason),
                ..
            } => ProfileFailure::Commit { reason: *reason },
            Self::Commit {
                source: CommitAborted::RuntimeRefused { .. },
            } => ProfileFailure::Commit {
                reason: CommitFailureReason::RuntimeRefused,
            },
            Self::Commit {
                source: CommitAborted::RuntimeFailed { .. },
            } => ProfileFailure::Commit {
                reason: CommitFailureReason::RuntimeFailed,
            },
            Self::ProfileHasNoFile => ProfileFailure::ProfileHasNoFile,
            Self::NotARemoteProfile => ProfileFailure::NotARemoteProfile,
            Self::ProfileInUse {
                uid,
                referrers,
                current,
                global_transforms,
            } => ProfileFailure::ProfileInUse {
                uid: uid.clone(),
                referrers: referrers.clone(),
                current: *current,
                global_transforms: *global_transforms,
            },
            Self::ReorderListSizeMismatch { expected, got } => {
                ProfileFailure::ReorderListSizeMismatch {
                    expected: *expected,
                    got: *got,
                }
            }
            Self::ReorderListDuplicate { uid } => {
                ProfileFailure::ReorderListDuplicate { uid: uid.clone() }
            }
            Self::ProfileFileNotWritable { uid } => {
                ProfileFailure::ProfileFileNotWritable { uid: uid.clone() }
            }
            Self::ProfileIdCollision { uid } => {
                ProfileFailure::ProfileIdCollision { uid: uid.clone() }
            }
            Self::RefreshInProgress { uid } => {
                ProfileFailure::RefreshInProgress { uid: uid.clone() }
            }
            Self::ProfileDeletedDuringRefresh { uid } => {
                ProfileFailure::ProfileDeletedDuringRefresh { uid: uid.clone() }
            }
            Self::ProfileChangedDuringRefresh { uid } => {
                ProfileFailure::ProfileChangedDuringRefresh { uid: uid.clone() }
            }
            Self::FingerprintDefinition { uid, .. } => {
                ProfileFailure::FingerprintDefinition { uid: uid.clone() }
            }
            Self::Commit {
                source: CommitAborted::WriteConfig { .. },
            } => ProfileFailure::Commit {
                reason: CommitFailureReason::WriteConfig,
            },
            Self::Commit {
                source: CommitAborted::RecoverAfterWriteFailure { .. },
            } => ProfileFailure::Commit {
                reason: CommitFailureReason::RecoverAfterWriteFailure,
            },
            Self::RefreshFailed { .. } => ProfileFailure::RefreshFailed,
            Self::ImportFailed { .. } => ProfileFailure::ImportFailed,
            Self::Persist(_) => ProfileFailure::Persist,
            Self::RuntimeCheck(_) => ProfileFailure::RuntimeCheck,
            Self::SourceTransaction { reason: None, .. } => ProfileFailure::SourceTransaction,
            Self::Materialization(_) | Self::MaterializationFile { .. } => {
                ProfileFailure::MaterializationFailed
            }
            Self::FetchSubscription { .. } => ProfileFailure::FetchSubscriptionFailed,
            Self::ProfileContentRejected { .. } => ProfileFailure::ProfileContentRejected,
            Self::Rpc(_) => ProfileFailure::Rpc,
            Self::ProfileSyncJobs(_) => ProfileFailure::ProfileSyncJobs,
            Self::ShuttingDown => ProfileFailure::ShuttingDown,
        }
    }
}

/// Both compensation branches can fail after a source write refusal.
/// Keep each original anyhow/port error available through downcast, rather
/// than replacing two filesystem/journal failures with a debug-formatted line.
#[derive(Debug, thiserror::Error)]
#[error("resource recovery: {resource:?}; cleanup recovery: {cleanup:?}")]
pub struct MaterializationRecoveryFailure {
    pub resource: Option<anyhow::Error>,
    pub cleanup: Option<anyhow::Error>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct CommitReport {
    pub reaches_runtime: bool,
    pub deferred_candidate: Option<chimera_runtime_values::candidate::CandidateSnapshotId>,
    pub snapshot: Arc<Profiles>,
    /// Dependency-closure judgement per the T04 affects_current rule table.
    pub affects_current: bool,
    /// Crate-internal detail for committed mutations that left maintenance work.
    pub degradations: Vec<ProfileDegradation>,
    pub receipt: crate::client::mutation_outcome::CommitReceipt,
    pub runtime_degradations: Vec<chimera_contracts::runtime::Degradation>,
    /// Server-generated uid (D13); set by Add / import commit, consumed by
    /// facade auto-activation (design §9).
    pub created: Option<ProfileId>,
}

#[derive(Debug, Clone)]
pub enum ReorderOp {
    Move { active: ProfileId, over: ProfileId },
    ByList(Vec<ProfileId>),
}

pub struct ProfilesActorArgs {
    pub(crate) allow_external_profiles: bool,
    pub mutations: Arc<dyn ProfileMutationPort>,
    pub manager: PersistentStateManager<Profiles, ProfilesFormat>,
    pub content_lock: ProfileContentLock,
    pub fs: Arc<dyn ProfileFsPort>,
    pub fetcher: Arc<dyn SubscriptionFetcher>,
    pub materialization: Arc<dyn ProfileMaterializationPort>,
    pub jobs: ProfileJobs,
    pub sources: watch::Sender<SourcesSnapshot>,
    pub(crate) source_observer: Option<Arc<dyn super::sources::SourceObserver>>,
    pub shutdown: tokio_util::sync::CancellationToken,
}

pub struct ProfilesActorState {
    allow_external_profiles: bool,
    mutations: Arc<dyn ProfileMutationPort>,
    manager: PersistentStateManager<Profiles, ProfilesFormat>,
    content_lock: ProfileContentLock,
    index: ProfileDependencyIndex,
    fs: Arc<dyn ProfileFsPort>,
    fetcher: Arc<dyn SubscriptionFetcher>,
    materialization: Arc<dyn ProfileMaterializationPort>,
    pending_refresh: HashMap<ProfileId, PendingRefresh>,
    next_refresh_token: u64,
    pending_imports: HashMap<ImportOperationToken, PendingImport>,
    next_import_token: u64,
    gate: ProducerGate,
    jobs: ProfileJobs,
    jobs_revision: u64,
    external_watchers: ExternalWatchers,
    /// Periodic journal recovery. Background task only casts; actor owns work.
    reconcile_task: Option<JoinHandle<()>>,
    sources: SourceLedger,
    shutdown: tokio_util::sync::CancellationToken,
}

/// Background profile producers stay held until core startup reconciliation
/// finishes, then stop admitting work when the actor shuts down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProducerGate {
    Held,
    Running,
}

/// Names one refresh download, so a completion can only settle the attempt
/// that started it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefreshAttemptToken(u64);

#[cfg(any(test, feature = "test-support"))]
impl RefreshAttemptToken {
    /// The token of the `n`th refresh an actor starts, counting from 1.
    pub fn nth(n: u64) -> Self {
        Self(n)
    }
}

struct PendingRefresh {
    context: Option<chimera_jobs::JobContext>,
    token: RefreshAttemptToken,
    origin: RefreshOrigin,
    reply: Option<RpcReplyPort<Result<CommitReport, ProfilesError>>>,
    task: JoinHandle<()>,
}

/// In-memory handle for one fetch-before-commit import. Never durable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImportOperationToken(u64);

struct PendingImport {
    reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    metadata: ProfileMetadata,
    url: url::Url,
    transform: Option<TransformKind>,
    option: RemoteProfileOptions,
    update_interval_explicit: bool,
    folder: Option<FolderId>,
    task: JoinHandle<()>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshOrigin {
    Manual,
    Scheduled,
}
impl RefreshOrigin {
    fn source(self) -> SourceOrigin {
        match self {
            Self::Manual => SourceOrigin::ManualRefresh,
            Self::Scheduled => SourceOrigin::ScheduledRefresh,
        }
    }
}

enum RefreshConclusion {
    Committed(CommitReport),
    Superseded(ProfilesError),
    Failed(ProfilesError),
    Rejected(ProfilesError),
}

fn committed_receipt(report: &CommitReport) -> SourceOutcome {
    let deferred = report
        .degradations
        .iter()
        .find(|degradation| degradation.code == ProfileDegradationCode::MaterializationDeferred)
        .map(
            |_| chimera_runtime_values::configuration::DeferredCompletion {
                message: "profile materialization completion deferred".into(),
                candidate_snapshot_id: report.deferred_candidate.clone(),
            },
        );
    SourceOutcome::Committed {
        operation_id: report.receipt.operation_id.clone(),
        deferred,
    }
}

impl RefreshConclusion {
    // Source diagnostics are UI-visible. Do not persist URLs, subscription
    // credentials, file paths or downloaded configuration from error chains.
    fn settle(self) -> (SourceOutcome, Result<CommitReport, ProfilesError>) {
        match self {
            Self::Committed(report) => (committed_receipt(&report), Ok(report)),
            Self::Superseded(error) => (
                SourceOutcome::Superseded {
                    reason: "profile definition changed during refresh".into(),
                },
                Err(error),
            ),
            Self::Failed(error) => (
                SourceOutcome::Failed {
                    message: "subscription download or validation failed".into(),
                    candidate_snapshot_id: error.candidate_snapshot_id().cloned(),
                },
                Err(error),
            ),
            Self::Rejected(error) => (
                SourceOutcome::refused(
                    SourceOutcome::SUBSCRIPTION_REJECTED,
                    "subscription source transaction refused",
                    error.candidate_snapshot_id().cloned(),
                ),
                Err(error),
            ),
        }
    }
}

/// A download/validation failure retains its original typed cause across
/// the actor mailbox, while legacy mock/adapter errors keep their old text.
#[derive(Debug)]
pub enum RefreshFailureSource {
    Subscription {
        url: url::Url,
        source: SubscriptionFetchError,
    },
    Content(ProfileContentError),
}

#[derive(Debug)]
pub enum RefreshOutcome {
    Succeeded {
        subscription: chimera_config::profile::SubscriptionInfo,
        suggested_update_interval_minutes: Option<u64>,
        /// Validated payload; written to the materialized file inside the
        /// commit handler so a stale download can be fenced before any write.
        content: String,
        /// Server-provided display name (`profile-title` / `Content-Disposition`),
        /// applied to a non-user-named profile by name-sync in the commit handler.
        filename: Option<String>,
    },
    Failed {
        message: String,
        source: Option<RefreshFailureSource>,
    },
}

/// Decide the profile name to apply after a refresh. Returns `Some(name)` only
/// when the profile is not user-named and the server supplied a non-blank name;
/// otherwise the current name is kept. Pure so the provenance rule is unit-tested
/// without spawning the actor.
fn synced_name(custom_name: bool, filename: &Option<String>) -> Option<String> {
    if custom_name {
        return None;
    }
    filename
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

#[derive(Debug)]
#[allow(dead_code)]
pub enum ProfilesActorMessage {
    SaveFile {
        uid: ProfileId,
        content: String,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    SetCurrent {
        current: Option<ProfileId>,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    /// Activate `uid` only if nothing is currently selected. The reply is
    /// `Some(report)` when it activated, `None` when a current already existed.
    SetCurrentIfNone {
        uid: ProfileId,
        reply: RpcReplyPort<Result<Option<CommitReport>, ProfilesError>>,
    },
    SetGlobalTransforms {
        ids: Vec<ProfileId>,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    SetValidFields {
        fields: Vec<String>,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    Replace {
        expected: Option<Version>,
        by: crate::state::mutation::ports::Attribution,
        profiles: Profiles,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    Add {
        request: NewProfileRequest,
        initial_file: Option<String>,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    Delete {
        uid: ProfileId,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    Reorder {
        op: ReorderOp,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    /// Replace folders and display order in a single durable commit.
    SetLayout {
        layout: ProfileLayout,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    /// Move selected members into a newly minted folder in one commit.
    CreateFolder {
        name: String,
        members: Vec<ProfileId>,
        reply: RpcReplyPort<Result<(CommitReport, FolderId), ProfilesError>>,
    },
    SetProxyGroupLayout {
        profile: ProfileId,
        layout: ProxyGroupLayout,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    CreateProxyGroupFolder {
        profile: ProfileId,
        name: String,
        members: Vec<String>,
        reply: RpcReplyPort<Result<(CommitReport, FolderId), ProfilesError>>,
    },
    PatchMetadata {
        uid: ProfileId,
        patch: ProfileMetadataPatch,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    PatchRemoteOptions {
        uid: ProfileId,
        patch: RemoteProfileOptionsPatch,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    SetScriptOptions {
        expected_version: Option<u64>,
        uid: ProfileId,
        options: std::collections::BTreeMap<String, serde_json::Value>,
        reply: RpcReplyPort<Result<Option<CommitReport>, ProfilesError>>,
    },
    SyncRemote {
        uid: ProfileId,
        patch: Option<RemoteProfileOptionsPatch>,
        context: ProfileSyncContext,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    RefreshRemote {
        uid: ProfileId,
        patch: Option<RemoteProfileOptionsPatch>,
        origin: RefreshOrigin,
        reply: Option<RpcReplyPort<Result<CommitReport, ProfilesError>>>,
    },
    CommitRefreshed {
        uid: ProfileId,
        token: RefreshAttemptToken,
        /// The URL and serialized definition fingerprint the download started
        /// for. Commit is discarded if either stale fence changed in flight.
        url: url::Url,
        definition_fingerprint: String,
        outcome: RefreshOutcome,
    },
    /// Fetch-before-commit remote import. No durable placeholder is written
    /// until download + validation succeed and the caller is still live.
    ImportRemote {
        url: url::Url,
        transform: Option<TransformKind>,
        metadata: ProfileMetadata,
        option: RemoteProfileOptions,
        update_interval_explicit: bool,
        folder: Option<FolderId>,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    CommitImported {
        token: ImportOperationToken,
        outcome: RefreshOutcome,
    },
    ExternalFileChanged {
        uid: ProfileId,
    },
    ReplaceDefinition {
        uid: ProfileId,
        definition: ProfileDefinition,
        reply: RpcReplyPort<Result<CommitReport, ProfilesError>>,
    },
    /// Recover durable materialization/cleanup journals against the committed
    /// profiles snapshot. Cast-only from the actor-owned periodic task and
    /// handled serially with all other mutations.
    ReconcileMaterializations,
    StartProducers {
        reply: RpcReplyPort<Result<(), ProfilesError>>,
    },
}

#[derive(Default)]
struct SourceHints {
    requested: bool,
    touched: Vec<ManagedProfilePath>,
    staged_content: std::collections::BTreeMap<String, String>,
}
impl ProfilesActorMessage {
    /// Answers a message that reached the actor once the shutdown began: a
    /// write is refused, and producer input is dropped. A completion's caller
    /// is answered by `post_stop` with its pending entry.
    fn refuse(self) {
        match self {
            Self::SaveFile { reply, .. }
            | Self::SetCurrent { reply, .. }
            | Self::SetGlobalTransforms { reply, .. }
            | Self::SetValidFields { reply, .. }
            | Self::Replace { reply, .. }
            | Self::Add { reply, .. }
            | Self::Delete { reply, .. }
            | Self::Reorder { reply, .. }
            | Self::SetLayout { reply, .. }
            | Self::SetProxyGroupLayout { reply, .. }
            | Self::PatchMetadata { reply, .. }
            | Self::PatchRemoteOptions { reply, .. }
            | Self::ImportRemote { reply, .. }
            | Self::ReplaceDefinition { reply, .. } => {
                let _ = reply.send(Err(ProfilesError::ShuttingDown));
            }
            Self::SetCurrentIfNone { reply, .. } | Self::SetScriptOptions { reply, .. } => {
                let _ = reply.send(Err(ProfilesError::ShuttingDown));
            }
            Self::CreateFolder { reply, .. } | Self::CreateProxyGroupFolder { reply, .. } => {
                let _ = reply.send(Err(ProfilesError::ShuttingDown));
            }
            Self::SyncRemote { reply, .. } => {
                let _ = reply.send(Err(ProfilesError::ShuttingDown));
            }
            Self::RefreshRemote { reply, .. } => {
                if let Some(reply) = reply {
                    let _ = reply.send(Err(ProfilesError::ShuttingDown));
                }
            }
            Self::CommitRefreshed { .. }
            | Self::CommitImported { .. }
            | Self::ExternalFileChanged { .. }
            | Self::ReconcileMaterializations => {}
            Self::StartProducers { reply } => {
                let _ = reply.send(Err(ProfilesError::ShuttingDown));
            }
        }
    }
}

pub struct ProfilesActor;

enum AffectsRule {
    Never,
    CurrentChanged,
    GlobalChanged,
    Touched(ProfileId),
    Always,
}

impl ProfilesActor {
    fn current_state(state: &ProfilesActorState) -> Profiles {
        state.manager.snapshot_handle().load().state.clone()
    }

    pub fn current_closure(profiles: &Profiles) -> indexmap::IndexSet<ProfileId> {
        let mut closure: indexmap::IndexSet<ProfileId> =
            profiles.global_transforms.iter().cloned().collect();
        let Some(current) = &profiles.current else {
            return closure;
        };

        closure.insert(current.clone());
        let mut configs = vec![current.clone()];
        if let Some(item) = profiles.items.get(current)
            && let ProfileDefinition::Config {
                config: ConfigDefinition::Composition(composition),
            } = &item.definition
        {
            if let Some(base) = &composition.base {
                closure.insert(base.clone());
                configs.push(base.clone());
            }
            for member in &composition.extend_proxies_from {
                closure.insert(member.clone());
                configs.push(member.clone());
            }
        }

        for config in configs {
            if let Some(item) = profiles.items.get(&config)
                && let ProfileDefinition::Config { config } = &item.definition
            {
                for transform in config.transforms() {
                    closure.insert(transform.clone());
                }
            }
        }

        closure
    }

    fn evaluate_affects(rule: &AffectsRule, before: &Profiles, after: &Profiles) -> bool {
        match rule {
            AffectsRule::Never => false,
            AffectsRule::Always => true,
            AffectsRule::CurrentChanged => before.current != after.current,
            AffectsRule::GlobalChanged => before.global_transforms != after.global_transforms,
            AffectsRule::Touched(uid) => {
                let closure_before = Self::current_closure(before);
                let closure_after = Self::current_closure(after);
                closure_before != closure_after
                    || closure_before.contains(uid)
                    || closure_after.contains(uid)
            }
        }
    }

    fn prepare_candidate(
        before: &Profiles,
        mut next: Profiles,
        allow_external_profiles: bool,
    ) -> Result<Profiles, ProfilesError> {
        if let Err(errors) = next.validate() {
            return Err(ProfilesError::ValidationFailed(errors));
        }
        if !allow_external_profiles {
            let mut forbidden = indexmap::IndexSet::new();
            for (uid, item) in &next.items {
                if let Some(ProfileSource::Local {
                    binding:
                        LocalBinding::External {
                            target,
                            mode,
                            materialized,
                        },
                }) = item.definition.source()
                {
                    let unchanged_legacy = before.items.get(uid).is_some_and(|prev| {
                        matches!(
                            prev.definition.source(),
                            Some(ProfileSource::Local {
                                binding: LocalBinding::External {
                                    target: prev_target,
                                    mode: prev_mode,
                                    materialized: prev_mat,
                                }
                            }) if prev_target == target
                                && prev_mode == mode
                                && prev_mat.file == materialized.file
                        )
                    });
                    if !unchanged_legacy {
                        forbidden.insert(uid.clone());
                    }
                }
            }
            for uid in next.external_profiles_in_graph(None) {
                forbidden.insert(uid);
            }
            if !forbidden.is_empty() {
                let mut sorted: Vec<ProfileId> = forbidden.into_iter().collect();
                sorted.sort_by(|a, b| a.0.cmp(&b.0));
                let errors: Vec<_> = sorted
                    .into_iter()
                    .map(|profile| ProfileValidationError::ExternalProfileDisabled { profile })
                    .collect();
                return Err(ProfilesError::ValidationFailed(errors));
            }
        }
        next.bump_revision()?;
        Ok(next)
    }

    /// Pure document edits follow ref's direct versioned source commit,
    /// without invoking the old Profile runtime participant. Every source
    /// mutation still must pass the actual closure comparison; an AffectsRule
    /// alone is not proof that a current dependency is unchanged.
    fn source_only_document_change(
        before: &Profiles,
        next: &Profiles,
        hints: &SourceHints,
    ) -> bool {
        !hints.requested
            && hints.touched.is_empty()
            && hints.staged_content.is_empty()
            && !impact::reaches_runtime(before, next, &hints.touched)
    }

    /// Classify only concrete failures returned by the conditional source
    /// owner. CAS conflicts are handled by the separate version-conflict path.
    fn commit_failure_reason(
        source: &crate::state::ReplaceIfVersionError,
    ) -> Option<CommitFailureReason> {
        use crate::state::{ReplaceIfVersionError, error::StateChangedError};
        match source {
            ReplaceIfVersionError::WriteConfig(_) => Some(CommitFailureReason::WriteConfig),
            ReplaceIfVersionError::LocalWrite(_) => Some(CommitFailureReason::LocalWrite),
            ReplaceIfVersionError::ResourceRecovery { .. } => {
                Some(CommitFailureReason::RecoverAfterWriteFailure)
            }
            ReplaceIfVersionError::Recovery { .. } => Some(CommitFailureReason::StateRecovery),
            ReplaceIfVersionError::State(StateChangedError::PrepareAck(_)) => {
                Some(CommitFailureReason::PrepareAck)
            }
            ReplaceIfVersionError::State(StateChangedError::Validation(_)) => {
                Some(CommitFailureReason::StateValidation)
            }
            ReplaceIfVersionError::State(StateChangedError::StateCasMismatch { .. }) => None,
        }
    }

    fn commit_failure(
        source: crate::state::ReplaceIfVersionError,
        cleanup_failures: Vec<anyhow::Error>,
    ) -> ProfilesError {
        if let crate::state::ReplaceIfVersionError::State(
            crate::state::error::StateChangedError::StateCasMismatch { expected, actual },
        ) = source
        {
            return Self::version_conflict(expected, actual, cleanup_failures);
        }
        ProfilesError::SourceTransaction {
            candidate_snapshot_id: None,
            reason: Self::commit_failure_reason(&source),
            source,
            cleanup: (!cleanup_failures.is_empty()).then(|| {
                cleanup_failures
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            }),
            cleanup_failures,
        }
    }

    fn recovery_required(error: ProfileRecoveryRequired) -> ProfilesError {
        ProfilesError::Commit {
            source: CommitAborted::recovery_failed(Box::new(error)),
        }
    }

    fn version_conflict(
        expected: Version,
        actual: Version,
        cleanup_failures: Vec<anyhow::Error>,
    ) -> ProfilesError {
        let expected = *expected.as_ref();
        let actual = *actual.as_ref();
        if cleanup_failures.is_empty() {
            ProfilesError::VersionConflict {
                candidate_snapshot_id: None,
                expected,
                actual,
            }
        } else {
            ProfilesError::ConflictCleanup {
                candidate_snapshot_id: None,
                expected,
                actual,
                cleanup: cleanup_failures
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; "),
                cleanup_failures,
            }
        }
    }

    /// Map exactly one independent candidate check to the ref pre-commit
    /// transaction outcome. Only an explicit Rejected verdict may produce
    /// RuntimeRefused; every unavailable, skipped, untyped or unchecked
    /// result becomes RuntimeFailed. Neither can commit or replay a write.
    fn runtime_gate_failure(error: Arc<RuntimeError>) -> ProfilesError {
        let unavailable = !matches!(error.as_ref(), RuntimeError::CoreRejectedConfig { .. });
        let source: chimera_contracts::BoxedCause = Box::new(error.clone());
        let errors = vec![error];
        let commit = if unavailable {
            CommitAborted::RuntimeFailed { errors, source }
        } else {
            CommitAborted::RuntimeRefused { errors, source }
        };
        ProfilesError::Commit { source: commit }
    }

    /// Persist an already validated, revision-bumped candidate exactly as prepared.
    async fn persist_candidate(
        state: &mut ProfilesActorState,
        expected_version: Version,
        before: &Profiles,
        next: Profiles,
        hints: SourceHints,
    ) -> Result<
        (
            Arc<Profiles>,
            bool,
            (
                crate::client::mutation_outcome::CommitReceipt,
                Vec<chimera_contracts::runtime::Degradation>,
            ),
        ),
        ProfilesError,
    > {
        state
            .content_lock
            .ensure_available()
            .await
            .map_err(Self::recovery_required)?;
        state
            .mutations
            .ensure_ready()
            .map_err(|error| ProfilesError::Persist(error.to_string()))?;
        #[cfg(feature = "e2e")]
        tracing::warn!(target: "chimera::e2e_profile", stage = "state_write_ready", "Profile source transaction stage");
        let reaches_runtime = !Self::source_only_document_change(before, &next, &hints);
        let pass = if reaches_runtime {
            let pass = state
                .mutations
                .runtime_gate()
                .map_err(Self::runtime_gate_failure)?
                .check_pass(crate::state::mutation::RuntimeCandidate {
                    background: None,
                    change: crate::state::mutation::DomainChange::Profiles {
                        candidate: Arc::new(next.clone()),
                    },
                    staged: hints.staged_content.clone(),
                })
                .await
                .map_err(Self::runtime_gate_failure)?;
            #[cfg(feature = "e2e")]
            tracing::warn!(target: "chimera::e2e_profile", stage = "state_write_gate_passed", "Profile source transaction stage");
            pass
        } else {
            crate::state::mutation::ports::CheckPass::default()
        };
        // Use the same publication fence as ref's Profile source actor.
        // A concurrent committed-content reader cannot observe a mixed
        // Profiles document and managed-file generation during the write.
        let mut fence = state.content_lock.write().await;
        #[cfg(feature = "e2e")]
        tracing::warn!(target: "chimera::e2e_profile", stage = "state_write_publish_start", "Profile source transaction stage");
        let result = state
            .manager
            .replace_if_version(expected_version, next.clone())
            .await;
        if matches!(
            &result,
            Err(crate::state::ReplaceIfVersionError::Recovery { .. })
        ) {
            *fence = Some(ProfileRecoveryRequired::Catalog);
        }
        drop(fence);
        #[cfg(feature = "e2e")]
        tracing::warn!(target: "chimera::e2e_profile", stage = "state_write_publish_finished", "Profile source transaction stage");
        let outcome =
            match result {
                Ok(ReplaceIfVersionResult::Replaced) => {
                    let version = *state.manager.snapshot_handle().load().version.as_ref();
                    let receipt = state.mutations.source_committed(
                        version,
                        reaches_runtime,
                        reaches_runtime.then(OperationId::generate),
                        Self::changed_files(before, &next, None),
                    );
                    Ok((Arc::new(next), reaches_runtime, (receipt, Vec::new())))
                }
                Ok(ReplaceIfVersionResult::Conflict { actual_version }) => Err(
                    Self::version_conflict(expected_version, actual_version, Vec::new()),
                ),
                Err(source) => Err(Self::commit_failure(source, Vec::new())),
            };
        match outcome {
            Ok(value) => Ok(value),
            Err(error) => Err(pass.keep_for(error).await),
        }
    }

    /// File ids whose source content disappeared or was explicitly touched.
    /// Metadata-only edits do not produce spurious file-change events.
    fn changed_files(
        before: &Profiles,
        next: &Profiles,
        touched: Option<&ProfileId>,
    ) -> Vec<ProfileId> {
        let mut files: Vec<_> = before
            .items
            .keys()
            .filter(|id| !next.items.contains_key(*id))
            .cloned()
            .collect();
        if let Some(uid) = touched
            && !files.contains(uid)
        {
            files.push(uid.clone());
        }
        files
    }

    async fn reconcile_committed(
        myself: &ActorRef<ProfilesActorMessage>,
        state: &mut ProfilesActorState,
        snapshot: &Profiles,
    ) {
        state.index = ProfileDependencyIndex::build(snapshot);
        state.sources.reconcile(snapshot);
        state.jobs_revision = state.jobs_revision.saturating_add(1);
        if let Err(error) = state
            .jobs
            .reconcile(
                snapshot,
                myself,
                state.jobs_revision,
                state.gate == ProducerGate::Running,
            )
            .await
        {
            tracing::error!(%error, "failed to reconcile profile sync jobs");
        }
        if state.gate == ProducerGate::Running && state.allow_external_profiles {
            state.external_watchers.reconcile(snapshot, myself);
        }
    }

    async fn start_producers(
        myself: &ActorRef<ProfilesActorMessage>,
        state: &mut ProfilesActorState,
        reply: RpcReplyPort<Result<(), ProfilesError>>,
    ) {
        if state.gate != ProducerGate::Held {
            let _ = reply.send(Ok(()));
            return;
        }
        state.gate = ProducerGate::Running;
        let snapshot = Self::current_state(state);
        Self::reconcile_committed(myself, state, &snapshot).await;
        state.jobs.catch_up(&snapshot).await;
        // Acknowledge registration, without making the first window wait
        // for reads from external volumes. The actor still serializes the scan.
        let _ = reply.send(Ok(()));
        match state.content_lock.ensure_available().await {
            Err(ProfileRecoveryRequired::Journal) => {
                let _ = myself.cast(ProfilesActorMessage::ReconcileMaterializations);
            }
            Ok(()) if state.allow_external_profiles => {
                Self::catch_up_mirrors(myself, state, &snapshot).await;
            }
            _ => {}
        }
        let actor = myself.clone();
        state.reconcile_task = Some(tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(5 * 60));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            ticker.tick().await;
            loop {
                ticker.tick().await;
                if actor
                    .cast(ProfilesActorMessage::ReconcileMaterializations)
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    /// Queues the change event a watcher would have sent for every Mirror
    /// whose target differs from its managed copy. The watchers only see
    /// edits made while they run, so this covers edits made while the
    /// application was closed. A target that cannot be read is queued too,
    /// so the failure is reported as it would be for a watcher event.
    async fn catch_up_mirrors(
        myself: &ActorRef<ProfilesActorMessage>,
        state: &ProfilesActorState,
        snapshot: &Profiles,
    ) {
        for (uid, item) in &snapshot.items {
            let Some(ProfileSource::Local {
                binding:
                    LocalBinding::External {
                        materialized,
                        target,
                        mode: ExternalMode::Mirror,
                    },
            }) = item.definition.source()
            else {
                continue;
            };
            if Self::mirror_is_current(state, target, &materialized.file).await {
                continue;
            }
            if myself
                .cast(ProfilesActorMessage::ExternalFileChanged { uid: uid.clone() })
                .is_err()
            {
                break;
            }
        }
    }

    async fn mirror_is_current(
        state: &ProfilesActorState,
        target: &ExternalProfilePath,
        managed: &ManagedProfilePath,
    ) -> bool {
        let Ok(external) = Self::read_external(&state.fs, target).await else {
            return false;
        };
        let fs = Arc::clone(&state.fs);
        let managed = managed.clone();
        let copy = Self::blocking(tokio::task::spawn_blocking(move || fs.read(&managed))).await;
        matches!(copy, Ok(Ok(content)) if content == external)
    }

    fn record_source(
        state: &mut ProfilesActorState,
        uid: &ProfileId,
        origin: SourceOrigin,
        outcome: SourceOutcome,
    ) {
        let versioned = state.manager.snapshot_handle().load();
        state.sources.record(&versioned.state, uid, origin, outcome);
    }

    /// Reads a changed Mirror target and commits its managed copy.
    async fn sync_mirror(
        myself: &ActorRef<ProfilesActorMessage>,
        state: &mut ProfilesActorState,
        uid: &ProfileId,
        expected_target: ExternalProfilePath,
        expected_path: ManagedProfilePath,
        definition: ProfileDefinition,
    ) -> SourceOutcome {
        let expected_fingerprint = match Self::fingerprint(uid, &definition) {
            Ok(fingerprint) => fingerprint,
            Err(_) => {
                return SourceOutcome::Failed {
                    candidate_snapshot_id: None,
                    message: "external profile could not be read or fingerprinted".into(),
                };
            }
        };
        let content = match Self::read_external(&state.fs, &expected_target).await {
            Ok(content) => content,
            Err(_) => {
                return SourceOutcome::Failed {
                    candidate_snapshot_id: None,
                    message: "external profile could not be read or fingerprinted".into(),
                };
            }
        };
        if let Err(error) = Self::validate_fetched_content_typed(&definition, &content) {
            return SourceOutcome::rejected(SourceOutcome::EXTERNAL_SOURCE_REJECTED, error);
        }

        let versioned = state.manager.snapshot_handle().load();
        let expected_version = versioned.version;
        let before = versioned.state.clone();
        drop(versioned);
        let still_current = before.items.get(uid).is_some_and(|current| {
            matches!(
                current.definition.source(),
                Some(ProfileSource::Local {
                    binding: LocalBinding::External {
                        materialized,
                        target,
                        mode: ExternalMode::Mirror,
                    },
                }) if *target == expected_target && materialized.file == expected_path
            ) && serde_yaml::to_string(&current.definition)
                .is_ok_and(|fingerprint| fingerprint == expected_fingerprint)
        });
        if !still_current {
            return SourceOutcome::Superseded {
                reason: "external profile definition changed while it was read".into(),
            };
        }
        let mut next = before.clone();
        let item = next
            .items
            .get_mut(uid)
            .expect("fenced external profile remains in the candidate snapshot");
        let Some(ProfileSource::Local {
            binding: LocalBinding::External { materialized, .. },
        }) = item.definition.source_mut()
        else {
            return SourceOutcome::Superseded {
                reason: "external profile definition changed while it was read".into(),
            };
        };
        materialized.updated_at = Some(time::OffsetDateTime::now_utc());
        match Self::commit_file_first(
            myself,
            state,
            Some(uid.clone()),
            expected_version,
            before,
            next,
            AffectsRule::Touched(uid.clone()),
            expected_path,
            content,
        )
        .await
        {
            Ok(report) => committed_receipt(&report),
            Err(error) => SourceOutcome::refused(
                SourceOutcome::EXTERNAL_SOURCE_REJECTED,
                "external profile source transaction refused",
                error.candidate_snapshot_id().cloned(),
            ),
        }
    }

    /// Fences a finished download against the live definition and commits it.
    async fn conclude_refresh(
        myself: &ActorRef<ProfilesActorMessage>,
        state: &mut ProfilesActorState,
        uid: &ProfileId,
        url: url::Url,
        definition_fingerprint: String,
        outcome: RefreshOutcome,
    ) -> RefreshConclusion {
        let versioned = state.manager.snapshot_handle().load();
        let expected_version = versioned.version;
        let before = versioned.state.clone();
        drop(versioned);
        let changed = || {
            RefreshConclusion::Superseded(ProfilesError::ProfileChangedDuringRefresh {
                uid: uid.clone(),
            })
        };
        let Some(current) = before.items.get(uid) else {
            return RefreshConclusion::Superseded(ProfilesError::ProfileDeletedDuringRefresh {
                uid: uid.clone(),
            });
        };
        let current_fingerprint = match Self::fingerprint(uid, &current.definition) {
            Ok(fingerprint) => fingerprint,
            Err(error) => return RefreshConclusion::Failed(error),
        };
        let path = match current.definition.source() {
            Some(ProfileSource::Remote {
                url: current_url,
                materialized,
                ..
            }) if current_fingerprint == definition_fingerprint && *current_url == url => {
                materialized.file.clone()
            }
            _ => return changed(),
        };
        // Fenced first: a download that failed for a definition that no
        // longer exists says nothing about the current one.
        let (subscription, content, filename) = match outcome {
            RefreshOutcome::Failed { message, source } => {
                return RefreshConclusion::Failed(Self::fetch_failure(message, source, false));
            }
            RefreshOutcome::Succeeded {
                subscription,
                suggested_update_interval_minutes: _,
                content,
                filename,
            } => (subscription, content, filename),
        };
        if let Err(error) = Self::validate_fetched_content(&current.definition, &content) {
            return RefreshConclusion::Superseded(ProfilesError::RefreshFailed {
                message: format!(
                    "stale download no longer valid for the current definition: {error}"
                ),
            });
        }
        let mut next = before.clone();
        let item = next
            .items
            .get_mut(uid)
            .expect("fenced profile remains in the candidate snapshot");
        if let Some(name) = synced_name(item.metadata.custom_name, &filename) {
            item.metadata.name = name;
        }
        let Some(ProfileSource::Remote {
            materialized,
            subscription: slot,
            ..
        }) = item.definition.source_mut()
        else {
            return changed();
        };
        materialized.updated_at = Some(time::OffsetDateTime::now_utc());
        *slot = subscription;
        // Manual/scheduled refresh never adopts server interval suggestions;
        // import applies them only on first commit.
        match Self::commit_file_first(
            myself,
            state,
            Some(uid.clone()),
            expected_version,
            before,
            next,
            AffectsRule::Touched(uid.clone()),
            path,
            content,
        )
        .await
        {
            Ok(report) => RefreshConclusion::Committed(report),
            Err(error) => RefreshConclusion::Rejected(error),
        }
    }

    async fn run_state_write<F>(
        myself: &ActorRef<ProfilesActorMessage>,
        state: &mut ProfilesActorState,
        mutate: F,
    ) -> Result<CommitReport, ProfilesError>
    where
        F: FnOnce(&mut Profiles) -> Result<AffectsRule, ProfilesError>,
    {
        let versioned = state.manager.snapshot_handle().load();
        let expected_version = versioned.version;
        let before = versioned.state.clone();
        drop(versioned);
        let mut next = before.clone();
        let affects = mutate(&mut next)?;
        let candidate = Self::prepare_candidate(&before, next, state.allow_external_profiles)?;
        let hints = Self::mutation_hints(&affects, &candidate);
        let (snapshot, reaches_runtime, (receipt, runtime_degradations)) =
            Self::persist_candidate(state, expected_version, &before, candidate, hints).await?;
        Self::reconcile_committed(myself, state, &snapshot).await;
        #[cfg(feature = "e2e")]
        tracing::warn!(target: "chimera::e2e_profile", stage = "state_write_reconcile_finished", "Profile source transaction stage");
        Ok(CommitReport {
            reaches_runtime,
            deferred_candidate: None,
            affects_current: Self::evaluate_affects(&affects, &before, &snapshot),
            snapshot,
            degradations: Vec::new(),
            receipt,
            runtime_degradations,
            created: None,
        })
    }

    async fn blocking<T>(task: JoinHandle<T>) -> Result<T, ProfilesError> {
        match task.await {
            Ok(value) => Ok(value),
            Err(error) => match error.try_into_panic() {
                Ok(panic) => std::panic::resume_unwind(panic),
                Err(error) => Err(Self::materialization_error(
                    "blocking task cancelled",
                    error,
                )),
            },
        }
    }

    async fn materialization_call<T, F>(
        state: &ProfilesActorState,
        operation: F,
    ) -> anyhow::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&dyn ProfileMaterializationPort) -> anyhow::Result<T> + Send + 'static,
    {
        let materialization = Arc::clone(&state.materialization);
        tokio::task::spawn_blocking(move || operation(materialization.as_ref()))
            .await
            .map_err(|error| anyhow::Error::new(error).context("materialization task failed"))?
    }

    fn materialization_error(
        context: &'static str,
        error: impl Into<anyhow::Error>,
    ) -> ProfilesError {
        match error.into().downcast::<ProfileFileError>() {
            Ok(source) => ProfilesError::MaterializationFile {
                candidate_snapshot_id: None,
                context,
                operation: match context {
                    "prepare materialization" => Some(MaterializationOperation::PrepareFileFirst),
                    "discard staged resource" => Some(MaterializationOperation::Compensate),
                    "prepare cleanup" => Some(MaterializationOperation::PrepareCleanup),
                    _ => None,
                },
                source,
            },
            Err(error) => ProfilesError::Materialization(format!("{context}: {error}")),
        }
    }

    async fn read_external(
        fs: &Arc<dyn ProfileFsPort>,
        target: &ExternalProfilePath,
    ) -> Result<String, ProfilesError> {
        let fs = Arc::clone(fs);
        let read_target = target.clone();
        Self::blocking(tokio::task::spawn_blocking(move || {
            fs.read_external(&read_target)
        }))
        .await?
        .map_err(|error| Self::materialization_error("failed to read mirror source", error))
    }

    fn fingerprint(
        uid: &ProfileId,
        definition: &ProfileDefinition,
    ) -> Result<String, ProfilesError> {
        serde_yaml::to_string(definition).map_err(|source| ProfilesError::FingerprintDefinition {
            uid: uid.clone(),
            source,
        })
    }

    async fn resource_for_definition(
        state: &ProfilesActorState,
        uid: &ProfileId,
        definition: &ProfileDefinition,
        initial_file: Option<String>,
    ) -> Result<Option<MaterializationResource>, ProfilesError> {
        let Some(source) = definition.source() else {
            return Ok(None);
        };
        if !state.allow_external_profiles
            && matches!(
                source,
                ProfileSource::Local {
                    binding: LocalBinding::External { .. }
                }
            )
        {
            return Err(ProfilesError::ValidationFailed(vec![
                ProfileValidationError::ExternalProfileDisabled {
                    profile: uid.clone(),
                },
            ]));
        }
        match source {
            ProfileSource::Local {
                binding: LocalBinding::Managed { .. },
            } => Ok(Some(MaterializationResource::File {
                content: initial_file.unwrap_or_default(),
            })),
            ProfileSource::Local {
                binding:
                    LocalBinding::External {
                        target,
                        mode: ExternalMode::Symlink,
                        ..
                    },
            } => Ok(Some(MaterializationResource::Symlink {
                target: target.clone(),
            })),
            ProfileSource::Local {
                binding:
                    LocalBinding::External {
                        target,
                        mode: ExternalMode::Mirror,
                        ..
                    },
            } => {
                let content = Self::read_external(&state.fs, target).await?;
                Self::validate_fetched_content(definition, &content).map_err(|error| {
                    ProfilesError::Materialization(format!(
                        "mirror source validation failed: {error}"
                    ))
                })?;
                Ok(Some(MaterializationResource::File { content }))
            }
            ProfileSource::Remote { .. } => Ok(Some(MaterializationResource::File {
                // Direct Add of a remote source still stages an empty file.
                // Remote *import* never uses this path: it fetch-before-commits
                // real bytes through ImportRemote / CommitImported.
                content: String::new(),
            })),
        }
    }

    /// Validate the URL, options and destination folder before starting any
    /// remote download. The commit stage checks the folder again against the
    /// latest document, so concurrent deletion cannot persist an orphan.
    fn validate_import_request(
        before: &Profiles,
        metadata: &ProfileMetadata,
        url: url::Url,
        transform: Option<TransformKind>,
        option: RemoteProfileOptions,
        folder: Option<&FolderId>,
    ) -> Result<(), ProfilesError> {
        let definition = remote_import_definition(
            url,
            transform,
            option,
            ManagedProfilePath::new("pending.yaml").expect("static managed path is valid"),
            SubscriptionInfo::default(),
            None,
        );
        let uid = Self::generate_uid(&definition, before);
        let mut next = before.clone();
        let mut definition = definition;
        let ext = Self::canonical_extension(&definition);
        if let Some(source) = definition.source_mut() {
            source.materialized_mut().file = ManagedProfilePath::new(format!("{uid}.{ext}"))
                .expect("uid-derived path is always a valid managed path");
        }
        if !next.append_item(ProfileItem {
            uid: uid.clone(),
            metadata: metadata.clone(),
            definition,
        }) {
            return Err(ProfilesError::ProfileIdCollision { uid: uid.clone() });
        }
        Self::join_folder(&mut next, &uid, folder)?;
        next.validate().map_err(ProfilesError::ValidationFailed)?;
        Ok(())
    }

    async fn finish_cleanup(
        state: &ProfilesActorState,
        cleanup: PreparedCleanup,
        snapshot: &Profiles,
    ) -> Vec<ProfileDegradation> {
        let _guard = state.content_lock.write().await;
        let retry = cleanup.clone();
        if let Err(error) =
            Self::materialization_call(state, move |port| port.activate_cleanup(&cleanup)).await
        {
            return vec![ProfileDegradation {
                phase: ProfileDegradationPhase::Cleanup,
                code: ProfileDegradationCode::CleanupDeferred,
                message: format!("profile cleanup activation deferred: {error}"),
            }];
        }
        let profiles = snapshot.clone();
        if let Err(error) =
            Self::materialization_call(state, move |port| port.retry_cleanup(&retry, &profiles))
                .await
        {
            return vec![ProfileDegradation {
                phase: ProfileDegradationPhase::Cleanup,
                code: ProfileDegradationCode::CleanupDeferred,
                message: format!("profile cleanup retry deferred: {error}"),
            }];
        }
        Vec::new()
    }

    fn mutation_hints(affects: &AffectsRule, candidate: &Profiles) -> SourceHints {
        let mut hints = SourceHints::default();
        if let AffectsRule::Touched(uid) = affects {
            if let Some(source) = candidate
                .items
                .get(uid)
                .and_then(|item| item.definition.source())
            {
                hints.touched.push(source.materialized().file.clone());
            }
        }
        hints.requested = matches!(
            affects,
            AffectsRule::CurrentChanged | AffectsRule::Always | AffectsRule::GlobalChanged
        );
        hints
    }

    #[allow(clippy::too_many_arguments)]
    async fn commit_with_resources(
        myself: &ActorRef<ProfilesActorMessage>,
        state: &mut ProfilesActorState,
        background: Option<ProfileId>,
        expected_version: Version,
        before: Profiles,
        next: Profiles,
        affects: AffectsRule,
        resource: Option<(ManagedProfilePath, MaterializationResource)>,
        cleanup_path: Option<ManagedProfilePath>,
        created: Option<ProfileId>,
    ) -> Result<CommitReport, ProfilesError> {
        state
            .content_lock
            .ensure_available()
            .await
            .map_err(Self::recovery_required)?;
        #[cfg(feature = "e2e")]
        tracing::warn!(target: "chimera::e2e_profile", stage = "file_commit_start", "Profile source transaction stage");
        let candidate = Self::prepare_candidate(&before, next, state.allow_external_profiles)?;
        let expected_revision = candidate.revision();
        state
            .mutations
            .ensure_ready()
            .map_err(|error| ProfilesError::Persist(error.to_string()))?;
        let operation = OperationId::generate();
        let mut hints = Self::mutation_hints(&affects, &candidate);
        if let Some((path, resource)) = &resource {
            let content = match resource {
                MaterializationResource::File { content } => Some(content.clone()),
                MaterializationResource::Symlink { .. }
                    if !Self::current_closure(&candidate).iter().any(|uid| {
                        candidate
                            .items
                            .get(uid)
                            .and_then(|item| item.definition.source())
                            .is_some_and(|source| source.materialized().file == *path)
                    }) =>
                {
                    None
                }
                MaterializationResource::Symlink { target } => {
                    let fs = state.fs.clone();
                    let target = target.clone();
                    Some(
                        tokio::task::spawn_blocking(move || fs.read_external(&target))
                            .await
                            .map_err(|error| {
                                Self::materialization_error("source read task", error)
                            })?
                            .map_err(|error| Self::materialization_error("source read", error))?,
                    )
                }
            };
            hints.touched.push((*path).clone());
            if let Some(content) = content {
                hints.staged_content.insert(path.to_string(), content);
            }
        }
        // Complete the full candidate check before preparing a file/journal.
        let source_only =
            !hints.requested && !impact::reaches_runtime(&before, &candidate, &hints.touched);
        let pass = if !source_only {
            let pass = state
                .mutations
                .runtime_gate()
                .map_err(Self::runtime_gate_failure)?
                .check_pass(crate::state::mutation::RuntimeCandidate {
                    background,
                    change: crate::state::mutation::DomainChange::Profiles {
                        candidate: Arc::new(candidate.clone()),
                    },
                    staged: hints.staged_content.clone(),
                })
                .await
                .map_err(Self::runtime_gate_failure)?;
            pass
        } else {
            crate::state::mutation::ports::CheckPass::default()
        };
        let outcome = async {
            let prepared = if let Some((path, resource)) = resource {
                Some(
                    Self::materialization_call(state, move |port| {
                        port.prepare_file_first(&path, resource, expected_revision)
                    })
                    .await
                    .map_err(|error| Self::materialization_error("prepare materialization", error))?,
                )
            } else {
                None
            };
            let cleanup = if let Some(path) = cleanup_path {
                match Self::materialization_call(state, move |port| {
                    port.prepare_cleanup(&path, expected_revision)
                })
                .await
                {
                    Ok(cleanup) => Some(cleanup),
                    Err(error) => {
                        if let Some(prepared) = prepared {
                            Self::materialization_call(state, move |port| port.compensate(&prepared))
                                .await
                                .map_err(|error| {
                                    Self::materialization_error("discard staged resource", error)
                                })?;
                        }
                        return Err(Self::materialization_error("prepare cleanup", error));
                    }
                }
            } else {
                None
            };
            // Ref Source Commit owns materialization, document publication and
            // compensation. Runtime application is requested only *after* the
            // durable version is visible, never as a transaction participant.
            let write_lock = state.content_lock.clone();
            // The source-owned local-write commits own file promotion, document
            // publication and recovery under one fence. Keep
            // the guard in the detached source owner if the waiting actor is dropped.
            // Pre-write conflicts never promote any source file.
            let fence = Arc::new(std::sync::Mutex::new(None));
            let write_fence = Arc::clone(&fence);
            // Retain the fence in the detached persistence owner even when the
            // caller is cancelled. A dropped waiter must not free the fence while
            // a file promotion or source publication is still in flight.
            let recovery_fence = Arc::clone(&fence);
            let write_port = state.materialization.clone();
            let write_resource = prepared.clone();
            let recover_port = state.materialization.clone();
            let recover_resource = prepared.clone();
            let recover_cleanup = cleanup.clone();
            let write = move || async move {
                let guard = write_lock.write().await;
                *write_fence
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(guard);
                tokio::task::spawn_blocking(move || {
                    if let Some(prepared) = write_resource {
                        write_port.promote(&prepared)?;
                    }
                    anyhow::Ok(())
                })
                .await?
            };
            let recover = move || async move {
                tokio::task::spawn_blocking(move || {
                    let resource = recover_resource
                        .as_ref()
                        .map(|p| recover_port.compensate(p))
                        .transpose();
                    let cleanup = recover_cleanup
                        .as_ref()
                        .map(|c| recover_port.cancel_cleanup(c))
                        .transpose();
                    match (resource, cleanup) {
                        (Ok(_), Ok(_)) => Ok(()),
                        (resource, cleanup) => {
                            Err(anyhow::Error::new(MaterializationRecoveryFailure {
                                resource: resource.err(),
                                cleanup: cleanup.err(),
                            }))
                        }
                    }
                })
.await?
            };
            let settled = move |resource_failed:bool, catalog_failed:bool| {
                if let Some(guard) = recovery_fence.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
                    if catalog_failed { **guard = Some(ProfileRecoveryRequired::Catalog); }
                    else if resource_failed { **guard = Some(ProfileRecoveryRequired::Journal); }
                }
            };
            #[cfg(feature = "e2e")]
            tracing::warn!(target: "chimera::e2e_profile", stage = "file_commit_publish_start", "Profile source transaction stage");
            let result = state
                .manager
                .replace_with_observed_recovery(
                    expected_version,
                    candidate.clone(),
                    write,
                    recover, settled,
                )
                .await;
            #[cfg(feature = "e2e")]
            tracing::warn!(target: "chimera::e2e_profile", stage = "file_commit_publish_finished", "Profile source transaction stage");
            // Publication or compensation settled in the source owner. Do not
            // hold the file fence while reconciling source jobs or runtime.
            drop(
                fence
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take(),
            );
            match result {
                Ok(ReplaceIfVersionResult::Replaced) => {}
                result => {
                    // Only a pre-persistence refusal leaves staging to discard here.
                    // Once local_write starts, the source task exclusively owns
                    // compensation and publishes its result before releasing admission.
                    let before_write = matches!(
                        &result,
                        Ok(ReplaceIfVersionResult::Conflict { .. })
                            | Err(crate::state::ReplaceIfVersionError::State(
                                crate::state::error::StateChangedError::PrepareAck(_)
                            ))
                    );
                    let mut failures = Vec::new();
                    // A refused preflight never entered the manager's local write
                    // step. Compensation can still touch staged resource journals,
                    // so fence it against a simultaneous committed-content read.
                    let mut cleanup_guard = if before_write {
                        Some(state.content_lock.write().await)
                    } else {
                        None
                    };
                    if before_write {
                        if let Some(prepared) = prepared {
                            if let Err(error) = Self::materialization_call(state, move |port| {
                                port.compensate(&prepared)
                            })
                            .await
                            {
                                failures.push(error);
                            }
                        }
                        if let Some(cleanup) = cleanup {
                            if let Err(error) = Self::materialization_call(state, move |port| {
                                port.cancel_cleanup(&cleanup)
                            })
                            .await
                            {
                                failures.push(error);
                            }
                        }
                    }
                    if !failures.is_empty() && let Some(guard) = cleanup_guard.as_mut() { **guard = Some(ProfileRecoveryRequired::Journal); }
                    // Keep old human-readable cleanup output for the legacy UI,
                    // alongside the exact independent port/journal error objects.
                    return Err(match result {
                        Err(source)=>Self::commit_failure(source,failures),
                        Ok(ReplaceIfVersionResult::Conflict{actual_version})=>Self::version_conflict(expected_version,actual_version,failures),
                        Ok(ReplaceIfVersionResult::Replaced) => unreachable!(),
                    });
                }
            }
            #[cfg(feature = "e2e")]
            tracing::warn!(target: "chimera::e2e_profile", stage = "file_commit_source_published", "Profile source transaction stage");
            let version = *state.manager.snapshot_handle().load().version.as_ref();
            let touched = match &affects {
                AffectsRule::Touched(uid) => Some(uid),
                _ => created.as_ref(),
            };
            let receipt = state.mutations.source_committed(
                version,
                !source_only,
                (!source_only).then_some(operation),
                Self::changed_files(&before, &candidate, touched),
            );
            let runtime_degradations = Vec::new();
            let snapshot = Arc::new(candidate);
            #[cfg(feature = "e2e")]
            tracing::warn!(target: "chimera::e2e_profile", stage = "file_commit_reconcile_start", "Profile source transaction stage");
            Self::reconcile_committed(myself, state, &snapshot).await;
            #[cfg(feature = "e2e")]
            tracing::warn!(target: "chimera::e2e_profile", stage = "file_commit_reconcile_finished", "Profile source transaction stage");
            let mut degradations = Vec::new();
            if let Some(prepared) = prepared {
                if let Err(error) =
                    Self::materialization_call(state, move |port| port.complete(&prepared)).await
                {
                    degradations.push(ProfileDegradation {
                        phase: ProfileDegradationPhase::Reconcile,
                        code: ProfileDegradationCode::MaterializationDeferred,
                        message: format!("materialization completion deferred: {error}"),
                    });
                }
            }
            if let Some(cleanup) = cleanup {
                degradations.extend(Self::finish_cleanup(state, cleanup, &snapshot).await);
            }
            Ok(CommitReport {
                reaches_runtime: !source_only,
                deferred_candidate: None,
                affects_current: Self::evaluate_affects(&affects, &before, &snapshot),
                snapshot,
                degradations,
                receipt,
                runtime_degradations,
                created,
            })
        }
        .await;
        match outcome {
            Ok(mut report) => {
                if report
                    .degradations
                    .iter()
                    .any(|d| d.code == ProfileDegradationCode::MaterializationDeferred)
                {
                    report.deferred_candidate = pass.keep().await;
                }
                Ok(report)
            }
            Err(error) => Err(pass.keep_for(error).await),
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn commit_file_first(
        myself: &ActorRef<ProfilesActorMessage>,
        state: &mut ProfilesActorState,
        background: Option<ProfileId>,
        expected_version: Version,
        before: Profiles,
        next: Profiles,
        affects: AffectsRule,
        path: ManagedProfilePath,
        content: String,
    ) -> Result<CommitReport, ProfilesError> {
        Self::commit_with_resources(
            myself,
            state,
            background,
            expected_version,
            before,
            next,
            affects,
            Some((path, MaterializationResource::File { content })),
            None,
            None,
        )
        .await
    }

    async fn reconcile_materializations(
        state: &ProfilesActorState,
    ) -> anyhow::Result<Option<(MaterializationReconcileReport, bool)>> {
        let mut guard = state.content_lock.write().await;
        let recovering = match *guard {
            Some(ProfileRecoveryRequired::Catalog) => return Ok(None),
            Some(ProfileRecoveryRequired::Journal) => true,
            None => false,
        };
        let snapshot = Self::current_state(state);
        let materialization = Arc::clone(&state.materialization);
        let report = tokio::task::spawn_blocking(move || materialization.reconcile(&snapshot))
            .await
            .map_err(|error| anyhow::anyhow!("materialization reconcile join failed: {error}"))??;
        let recovered = recovering && !report.content_recovery_pending();
        if recovered {
            *guard = None;
        }
        Ok(Some((report, recovered)))
    }

    pub(crate) fn log_reconcile_report(report: &MaterializationReconcileReport) {
        for degradation in &report.degradations {
            tracing::warn!(
                phase = ?degradation.phase,
                code = ?degradation.code,
                retryable = degradation.code.retryable(),
                message = %degradation.message,
                "profile materialization reconcile degradation"
            );
        }
        if report.discarded
            + report.promoted
            + report.completed
            + report.compensated
            + report.cleanups_completed
            + report.cleanups_fenced
            > 0
        {
            tracing::info!(
                discarded = report.discarded,
                promoted = report.promoted,
                completed = report.completed,
                compensated = report.compensated,
                cleanups_completed = report.cleanups_completed,
                cleanups_fenced = report.cleanups_fenced,
                "profile materialization reconcile advanced journals"
            );
        }
    }

    fn generate_uid(definition: &ProfileDefinition, existing: &Profiles) -> ProfileId {
        let prefix = match definition {
            ProfileDefinition::Config { .. } => 'c',
            ProfileDefinition::Transform { .. } => 't',
        };
        loop {
            let candidate = ProfileId(format!("{prefix}{}", nanoid::nanoid!(11)));
            if existing.items.get(&candidate).is_none() {
                return candidate;
            }
        }
    }

    fn generate_folder_id(existing: &Profiles) -> FolderId {
        loop {
            let candidate = FolderId(format!("f{}", nanoid::nanoid!(11)));
            if existing.folders.iter().all(|folder| folder.id != candidate) {
                return candidate;
            }
        }
    }

    fn generate_proxy_group_folder_id(layout: &ProxyGroupLayout) -> FolderId {
        loop {
            let candidate = FolderId(format!("f{}", nanoid::nanoid!(11)));
            if layout.folders.iter().all(|folder| folder.id != candidate) {
                return candidate;
            }
        }
    }

    /// Attach a new Config to a folder before the source transaction commits.
    /// Missing folders reject the entire add/import; never persist an orphan.
    fn join_folder(
        profiles: &mut Profiles,
        uid: &ProfileId,
        folder: Option<&FolderId>,
    ) -> Result<(), ProfilesError> {
        let Some(id) = folder else {
            return Ok(());
        };
        let Some(target) = profiles.folders.iter_mut().find(|item| &item.id == id) else {
            return Err(ProfilesError::ValidationFailed(vec![
                ProfileValidationError::FolderNotFound { id: id.clone() },
            ]));
        };
        target.members.push(uid.clone());
        Ok(())
    }

    fn canonical_extension(definition: &ProfileDefinition) -> &'static str {
        match definition {
            ProfileDefinition::Config { .. } => "yaml",
            ProfileDefinition::Transform { transform } => match transform {
                TransformDefinition::Overlay(_) => "yaml",
                TransformDefinition::Script(script) => match script.runtime {
                    ScriptRuntime::JavaScript => "js",
                    ScriptRuntime::Lua => "lua",
                },
            },
        }
    }

    /// Keep the original YAML parser failure, not a guessed content error.
    /// Both import and scheduled refresh use exactly this validator before
    /// any materialized file or source transaction can be written.
    fn fetch_failure(
        message: String,
        source: Option<RefreshFailureSource>,
        importing: bool,
    ) -> ProfilesError {
        match source {
            Some(RefreshFailureSource::Subscription { url, source }) => {
                ProfilesError::FetchSubscription { url, source }
            }
            Some(RefreshFailureSource::Content(source)) => {
                ProfilesError::ProfileContentRejected { source }
            }
            None if importing => ProfilesError::ImportFailed { message },
            None => ProfilesError::RefreshFailed { message },
        }
    }

    /// Downloads and validates on a task the pending entry owns; the file is
    /// written by the commit handler, after its stale-download fence. An
    /// abort settles nothing: whoever aborts has already removed the entry.
    fn spawn_download(
        fetcher: Arc<dyn SubscriptionFetcher>,
        url: url::Url,
        option: RemoteProfileOptions,
        definition: ProfileDefinition,
        context: Option<chimera_jobs::JobContext>,
        settle: impl FnOnce(RefreshOutcome) + Send + 'static,
    ) -> JoinHandle<()> {
        let download = async move {
            let fetch = async {
                tracing::info!(target: "chimera::profile_sync", stage = "download", "Downloading profile");
                let fetched = fetcher.fetch(&url, &option).await.map_err(|error| {
                    let message = format!("download failed: {error}");
                    let source = error
                        .downcast::<SubscriptionFetchError>()
                        .ok()
                        .map(|source| RefreshFailureSource::Subscription {
                            url: url.clone(),
                            source,
                        });
                    (message, source)
                })?;
                Self::validate_fetched_content_typed(&definition, &fetched.content).map_err(
                    |source| {
                        (
                            Self::content_error_message(&source),
                            Some(RefreshFailureSource::Content(source)),
                        )
                    },
                )?;
                tracing::info!(target: "chimera::profile_sync", stage = "validated", "Profile content validated");
                Ok::<_, (String, Option<RefreshFailureSource>)>(fetched)
            };
            // Catch only the download polls. The job and the importing caller
            // still need their completion even when a fetcher panics.
            let outcome = match chimera_panics::catch_recoverable_future(fetch).await {
                Ok(Ok(fetched)) => RefreshOutcome::Succeeded {
                    subscription: fetched.subscription,
                    suggested_update_interval_minutes: fetched.suggested_update_interval_minutes,
                    content: fetched.content,
                    filename: fetched.filename,
                },
                Ok(Err((message, source))) => RefreshOutcome::Failed { message, source },
                Err(_) => RefreshOutcome::Failed {
                    message: "subscription fetch task panicked".into(),
                    source: None,
                },
            };
            settle(outcome);
        };
        match context {
            Some(context) => context
                .spawn(download)
                .expect("the running sync owns an open child scope"),
            None => tokio::spawn(download),
        }
    }

    fn validate_fetched_content_typed(
        definition: &ProfileDefinition,
        content: &str,
    ) -> Result<(), ProfileContentError> {
        crate::profile_import::validate_fetched_content(definition, content)
    }

    /// Legacy call sites still need the exact historical text for sync jobs
    /// and old GUI consumers. Typed callers retain the actual source instead.
    fn content_error_message(error: &ProfileContentError) -> String {
        match error {
            ProfileContentError::NotYamlMapping { source } => {
                format!("downloaded content is not a YAML mapping: {source}")
            }
            ProfileContentError::ReserializeYaml { source } => {
                format!("could not reserialize the YAML mapping: {source}")
            }
            ProfileContentError::MissingProxies => {
                "subscription does not contain `proxies` or `proxy-providers`".into()
            }
            ProfileContentError::EmptyScript => "downloaded script is empty".into(),
        }
    }

    fn validate_fetched_content(
        definition: &ProfileDefinition,
        content: &str,
    ) -> Result<(), String> {
        Self::validate_fetched_content_typed(definition, content)
            .map_err(|error| Self::content_error_message(&error))
    }

    /// design §17 five reference categories. Item-level referrers plus the two
    /// document-level flags (current / global_transforms) so the IPC layer can
    /// render an unambiguous message even when the referrer list is empty.
    fn referrers_of(
        state: &ProfilesActorState,
        profiles: &Profiles,
        uid: &ProfileId,
    ) -> Option<(Vec<ProfileId>, bool, bool)> {
        let mut referrers: indexmap::IndexSet<ProfileId> = Default::default();
        if let Some(set) = state.index.composition_base_dependents.get(uid) {
            referrers.extend(set.iter().cloned());
        }
        if let Some(set) = state.index.extend_proxies_dependents.get(uid) {
            referrers.extend(set.iter().cloned());
        }
        if let Some(set) = state.index.transform_dependents.get(uid) {
            referrers.extend(set.iter().cloned());
        }

        let current = profiles.current.as_ref() == Some(uid);
        let global_transforms = state.index.global_transform_ids.contains(uid);
        if referrers.is_empty() && !current && !global_transforms {
            None
        } else {
            Some((referrers.into_iter().collect(), current, global_transforms))
        }
    }

    fn retains_materialization(
        previous: &ProfileSource,
        next: &ProfileSource,
        canonical: &ManagedProfilePath,
    ) -> bool {
        previous.materialized().file == *canonical
            && match (previous, next) {
                (
                    ProfileSource::Local {
                        binding: LocalBinding::Managed { .. },
                    },
                    ProfileSource::Local {
                        binding: LocalBinding::Managed { .. },
                    },
                ) => true,
                (
                    ProfileSource::Local {
                        binding:
                            LocalBinding::External {
                                target: previous_target,
                                mode: previous_mode,
                                ..
                            },
                    },
                    ProfileSource::Local {
                        binding:
                            LocalBinding::External {
                                target: next_target,
                                mode: next_mode,
                                ..
                            },
                    },
                ) => previous_target == next_target && previous_mode == next_mode,
                (
                    ProfileSource::Remote {
                        url: previous_url, ..
                    },
                    ProfileSource::Remote { url: next_url, .. },
                ) => previous_url == next_url,
                _ => false,
            }
    }
}

impl Actor for ProfilesActor {
    type Msg = ProfilesActorMessage;
    type State = ProfilesActorState;
    type Arguments = ProfilesActorArgs;

    async fn pre_start(
        &self,
        myself: ActorRef<Self::Msg>,
        args: Self::Arguments,
    ) -> Result<Self::State, ActorProcessingErr> {
        args.jobs
            .reconcile(
                &args.manager.snapshot_handle().load().state,
                &myself,
                1,
                false,
            )
            .await?;

        let index = ProfileDependencyIndex::build(&args.manager.snapshot_handle().load().state);
        Ok(ProfilesActorState {
            mutations: args.mutations,
            manager: args.manager,
            content_lock: args.content_lock,
            index,
            fs: args.fs,
            fetcher: args.fetcher,
            materialization: args.materialization,
            pending_refresh: HashMap::new(),
            next_refresh_token: 1,
            pending_imports: HashMap::new(),
            next_import_token: 1,
            gate: ProducerGate::Held,
            allow_external_profiles: args.allow_external_profiles,
            jobs: args.jobs,
            jobs_revision: 1,
            external_watchers: ExternalWatchers::default(),
            reconcile_task: None,
            sources: SourceLedger::new(args.sources, args.source_observer),
            shutdown: args.shutdown,
        })
    }

    async fn handle(
        &self,
        myself: ActorRef<Self::Msg>,
        message: Self::Msg,
        state: &mut Self::State,
    ) -> Result<(), ActorProcessingErr> {
        if state.shutdown.is_cancelled() {
            message.refuse();
            return Ok(());
        }
        let (message, job_context) = match message {
            ProfilesActorMessage::SyncRemote {
                uid,
                patch,
                context,
                reply,
            } => {
                let origin = if context.0.trigger == chimera_jobs::Trigger::Manual {
                    RefreshOrigin::Manual
                } else {
                    RefreshOrigin::Scheduled
                };
                (
                    ProfilesActorMessage::RefreshRemote {
                        uid,
                        patch,
                        origin,
                        reply: Some(reply),
                    },
                    Some(context.0),
                )
            }
            message => (message, None),
        };
        match message {
            ProfilesActorMessage::SyncRemote { .. } => unreachable!(),
            ProfilesActorMessage::SaveFile {
                uid,
                content,
                reply,
            } => {
                let result = async {
                    let versioned = state.manager.snapshot_handle().load();
                    let before = versioned.state.clone();
                    let item = before
                        .items
                        .get(&uid)
                        .ok_or_else(|| ProfilesError::ProfileNotFound(uid.clone()))?;
                    if !state.allow_external_profiles && Profiles::is_external_item(item) {
                        return Err(ProfilesError::ValidationFailed(vec![
                            ProfileValidationError::ExternalProfileDisabled {
                                profile: uid.clone(),
                            },
                        ]));
                    }
                    let source = item
                        .definition
                        .source()
                        .ok_or(ProfilesError::ProfileHasNoFile)?;
                    let path = match source {
                        ProfileSource::Local {
                            binding: LocalBinding::Managed { materialized },
                        } => materialized.file.clone(),
                        _ => {
                            return Err(ProfilesError::ProfileFileNotWritable { uid: uid.clone() });
                        }
                    };
                    Self::commit_file_first(
                        &myself,
                        state,
                        None,
                        versioned.version,
                        before.clone(),
                        before,
                        AffectsRule::Touched(uid),
                        path,
                        content,
                    )
                    .await
                }
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::SetCurrent { current, reply } => {
                let result = Self::run_state_write(&myself, state, |profiles| {
                    profiles.set_current(current);
                    Ok(AffectsRule::CurrentChanged)
                })
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::SetCurrentIfNone { uid, reply } => {
                #[cfg(feature = "e2e")]
                tracing::warn!(target: "chimera::e2e_profile", stage = "auto_activate_received", "Profile source transaction stage");
                // Atomic conditional activation: select `uid` only when nothing
                // is currently selected. Serialized actor message handling makes
                // this read-then-write race-free without a second RPC, so a
                // concurrent SetCurrent cannot be silently overwritten.
                if Self::current_state(state).current.is_some() {
                    let _ = reply.send(Ok(None));
                } else {
                    let result = Self::run_state_write(&myself, state, |profiles| {
                        profiles.set_current(Some(uid));
                        Ok(AffectsRule::CurrentChanged)
                    })
                    .await;
                    #[cfg(feature = "e2e")]
                    tracing::warn!(target: "chimera::e2e_profile", stage = "auto_activate_replied", succeeded = result.is_ok(), "Profile source transaction stage");
                    let _ = reply.send(result.map(Some));
                }
            }
            ProfilesActorMessage::SetGlobalTransforms { ids, reply } => {
                let result = Self::run_state_write(&myself, state, |profiles| {
                    profiles.global_transforms = ids;
                    Ok(AffectsRule::GlobalChanged)
                })
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::SetValidFields { fields, reply } => {
                let result = Self::run_state_write(&myself, state, move |profiles| {
                    profiles.valid = fields;
                    // Whitelist changes reshape runtime extraction for the active
                    // config, so a rebuild is always required.
                    Ok(AffectsRule::Always)
                })
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::Replace {
                profiles: next,
                expected,
                by,
                reply,
            } => {
                let actual = state.manager.snapshot_handle().load().version;
                if let Some(expected) = expected
                    && expected != actual
                {
                    let _ = reply.send(Err(ProfilesError::VersionConflict {
                        expected: *expected.as_ref(),
                        actual: *actual.as_ref(),
                        candidate_snapshot_id: None,
                    }));
                    return Ok(());
                }
                let result = crate::state::mutation::ports::ATTRIBUTION
                    .scope(
                        by,
                        Self::run_state_write(&myself, state, move |profiles| {
                            // Client-supplied documents must not reset the server-owned
                            // materialization recovery generation; state writes bump once.
                            profiles.current = next.current;
                            profiles.global_transforms = next.global_transforms;
                            profiles.valid = next.valid;
                            profiles.folders = next.folders;
                            profiles.proxy_group_layouts = next.proxy_group_layouts;
                            profiles.items = next.items;
                            Ok(AffectsRule::Always)
                        }),
                    )
                    .await;
                state.mutations.profile_outcome(
                    by,
                    state.manager.snapshot_handle().load().version,
                    result.as_ref().err(),
                );
                let _ = reply.send(result);
            }
            ProfilesActorMessage::Add {
                request,
                initial_file,
                reply,
            } => {
                #[cfg(feature = "e2e")]
                tracing::warn!(target: "chimera::e2e_profile", stage = "add_received", "Profile source transaction stage");
                let versioned = state.manager.snapshot_handle().load();
                let expected_version = versioned.version;
                let before = versioned.state.clone();
                drop(versioned);
                let uid = Self::generate_uid(&request.definition, &before);
                let ext = Self::canonical_extension(&request.definition);
                let canonical = ManagedProfilePath::new(format!("{uid}.{ext}"))
                    .expect("uid-derived path is always a valid managed path");
                let folder = request.folder;
                let mut definition = request.definition;
                if let Some(source) = definition.source_mut() {
                    let materialized = source.materialized_mut();
                    materialized.file = canonical.clone();
                    materialized.updated_at = None;
                    if let ProfileSource::Remote { subscription, .. } = source {
                        *subscription = SubscriptionInfo::default();
                    }
                }
                let result =
                    match Self::resource_for_definition(state, &uid, &definition, initial_file)
                        .await
                    {
                        Ok(resource) => {
                            let item = ProfileItem {
                                uid: uid.clone(),
                                metadata: request.metadata,
                                definition,
                            };
                            let mut next = before.clone();
                            if !next.append_item(item) {
                                Err(ProfilesError::ProfileIdCollision { uid: uid.clone() })
                            } else if let Err(error) =
                                Self::join_folder(&mut next, &uid, folder.as_ref())
                            {
                                Err(error)
                            } else {
                                Self::commit_with_resources(
                                    &myself,
                                    state,
                                    None,
                                    expected_version,
                                    before,
                                    next,
                                    AffectsRule::Never,
                                    resource.map(|resource| (canonical, resource)),
                                    None,
                                    Some(uid),
                                )
                                .await
                            }
                        }
                        Err(error) => Err(error),
                    };
                #[cfg(feature = "e2e")]
                tracing::warn!(target: "chimera::e2e_profile", stage = "add_replied", succeeded = result.is_ok(), "Profile source transaction stage");
                let _ = reply.send(result);
            }
            ProfilesActorMessage::Delete { uid, reply } => {
                let versioned = state.manager.snapshot_handle().load();
                let expected_version = versioned.version;
                let before = versioned.state.clone();
                drop(versioned);
                let result = if before.items.get(&uid).is_none() {
                    Err(ProfilesError::ProfileNotFound(uid.clone()))
                } else if let Some((referrers, current, global_transforms)) =
                    Self::referrers_of(state, &before, &uid)
                {
                    Err(ProfilesError::ProfileInUse {
                        uid: uid.clone(),
                        referrers,
                        current,
                        global_transforms,
                    })
                } else {
                    let cleanup_path = before
                        .items
                        .get(&uid)
                        .and_then(|item| item.definition.source())
                        .map(|source| source.materialized().file.clone());
                    let mut next = before.clone();
                    next.remove_item_unchecked(&uid);
                    for folder in &mut next.folders {
                        folder.members.retain(|member| member != &uid);
                    }
                    next.proxy_group_layouts.shift_remove(&uid);
                    Self::commit_with_resources(
                        &myself,
                        state,
                        None,
                        expected_version,
                        before,
                        next,
                        AffectsRule::Never,
                        None,
                        cleanup_path,
                        None,
                    )
                    .await
                };
                let _ = reply.send(result);
            }
            ProfilesActorMessage::Reorder { op, reply } => {
                let result = Self::run_state_write(&myself, state, move |profiles| {
                    match op {
                        ReorderOp::Move { active, over } => {
                            if profiles.items.get(&active).is_none() {
                                return Err(ProfilesError::ProfileNotFound(active));
                            }
                            if profiles.items.get(&over).is_none() {
                                return Err(ProfilesError::ProfileNotFound(over));
                            }
                            profiles.reorder(&active, &over);
                        }
                        ReorderOp::ByList(list) => {
                            if list.len() != profiles.items.len() {
                                return Err(ProfilesError::ReorderListSizeMismatch {
                                    expected: profiles.items.len(),
                                    got: list.len(),
                                });
                            }
                            let mut seen = indexmap::IndexSet::with_capacity(list.len());
                            for uid in &list {
                                if !seen.insert(uid.clone()) {
                                    return Err(ProfilesError::ReorderListDuplicate {
                                        uid: uid.clone(),
                                    });
                                }
                                if profiles.items.get(uid).is_none() {
                                    return Err(ProfilesError::ProfileNotFound(uid.clone()));
                                }
                            }
                            let mut reordered = indexmap::IndexMap::with_capacity(list.len());
                            for uid in list {
                                let item = profiles
                                    .items
                                    .shift_remove(&uid)
                                    .ok_or_else(|| ProfilesError::ProfileNotFound(uid.clone()))?;
                                reordered.insert(uid, item);
                            }
                            profiles.items = reordered;
                        }
                    }
                    Ok(AffectsRule::Never)
                })
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::SetLayout { layout, reply } => {
                let result = Self::run_state_write(&myself, state, move |profiles| {
                    profiles
                        .apply_layout(layout)
                        .map_err(ProfilesError::ValidationFailed)?;
                    Ok(AffectsRule::Never)
                })
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::CreateFolder {
                name,
                members,
                reply,
            } => {
                // The actor owns all folder writes. The generated id remains
                // unused until this mutation has finished committing.
                let id = Self::generate_folder_id(&Self::current_state(state));
                let folder_id = id.clone();
                let result = Self::run_state_write(&myself, state, move |profiles| {
                    let mut folders = profiles.folders.clone();
                    for folder in &mut folders {
                        folder.members.retain(|member| !members.contains(member));
                    }
                    folders.push(ProfileFolder { id, name, members });
                    let placed: indexmap::IndexSet<&ProfileId> =
                        folders.iter().flat_map(|folder| &folder.members).collect();
                    let ungrouped = profiles
                        .items
                        .iter()
                        .filter(|(uid, item)| item.definition.is_config() && !placed.contains(uid))
                        .map(|(uid, _)| uid.clone())
                        .collect();
                    profiles
                        .apply_layout(ProfileLayout { folders, ungrouped })
                        .map_err(ProfilesError::ValidationFailed)?;
                    Ok(AffectsRule::Never)
                })
                .await
                .map(|report| (report, folder_id));
                let _ = reply.send(result);
            }
            ProfilesActorMessage::SetProxyGroupLayout {
                profile,
                layout,
                reply,
            } => {
                let result = Self::run_state_write(&myself, state, move |profiles| {
                    if layout.is_empty() {
                        profiles.proxy_group_layouts.shift_remove(&profile);
                    } else {
                        profiles.proxy_group_layouts.insert(profile, layout);
                    }
                    Ok(AffectsRule::Never)
                })
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::CreateProxyGroupFolder {
                profile,
                name,
                members,
                reply,
            } => {
                let id = Self::generate_proxy_group_folder_id(
                    Self::current_state(state)
                        .proxy_group_layouts
                        .get(&profile)
                        .unwrap_or(&ProxyGroupLayout::default()),
                );
                let folder_id = id.clone();
                let result = Self::run_state_write(&myself, state, move |profiles| {
                    let mut layout = profiles
                        .proxy_group_layouts
                        .get(&profile)
                        .cloned()
                        .unwrap_or_default();
                    layout.ungrouped.retain(|group| !members.contains(group));
                    for folder in &mut layout.folders {
                        folder.members.retain(|group| !members.contains(group));
                    }
                    layout.folders.push(ProxyGroupFolder { id, name, members });
                    profiles.proxy_group_layouts.insert(profile, layout);
                    Ok(AffectsRule::Never)
                })
                .await
                .map(|report| (report, folder_id));
                let _ = reply.send(result);
            }
            ProfilesActorMessage::PatchMetadata { uid, patch, reply } => {
                let result = Self::run_state_write(&myself, state, move |profiles| {
                    let Some(item) = profiles.items.get_mut(&uid) else {
                        return Err(ProfilesError::ProfileNotFound(uid));
                    };
                    item.apply_metadata_patch(patch);
                    Ok(AffectsRule::Never)
                })
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::SetScriptOptions {
                uid,
                options,
                expected_version,
                reply,
            } => {
                let actual = *state.manager.snapshot_handle().load().version.as_ref();
                if let Some(expected) = expected_version
                    && expected != actual
                {
                    let _ = reply.send(Err(ProfilesError::VersionConflict {
                        candidate_snapshot_id: None,
                        expected,
                        actual,
                    }));
                    return Ok(());
                }
                let current = Self::current_state(state);
                match current.items.get(&uid) {
                    None => {
                        let _ = reply.send(Err(ProfilesError::ProfileNotFound(uid)));
                    }
                    Some(item)
                        if !matches!(
                            item.definition,
                            ProfileDefinition::Transform {
                                transform: TransformDefinition::Script(_),
                            }
                        ) =>
                    {
                        let _ = reply.send(Ok(None));
                    }
                    Some(_) => {
                        let result = Self::run_state_write(&myself, state, move |profiles| {
                            let Some(item) = profiles.items.get_mut(&uid) else {
                                return Err(ProfilesError::ProfileNotFound(uid));
                            };
                            if let ProfileDefinition::Transform {
                                transform: TransformDefinition::Script(script),
                            } = &mut item.definition
                            {
                                script.options = options;
                            }
                            Ok(AffectsRule::Touched(uid))
                        })
                        .await
                        .map(Some);
                        let _ = reply.send(result);
                    }
                }
            }
            ProfilesActorMessage::PatchRemoteOptions { uid, patch, reply } => {
                let result = Self::run_state_write(&myself, state, move |profiles| {
                    let Some(item) = profiles.items.get_mut(&uid) else {
                        return Err(ProfilesError::ProfileNotFound(uid));
                    };
                    match item.definition.source_mut() {
                        Some(ProfileSource::Remote { option, .. }) => {
                            use struct_patch::Patch as _;
                            option.apply(patch);
                            Ok(AffectsRule::Never)
                        }
                        _ => Err(ProfilesError::NotARemoteProfile),
                    }
                })
                .await;
                let _ = reply.send(result);
            }
            ProfilesActorMessage::RefreshRemote {
                uid,
                patch,
                origin,
                reply,
            } => {
                if matches!(
                    (origin, state.gate),
                    (RefreshOrigin::Scheduled, ProducerGate::Held)
                ) {
                    return Ok(());
                }
                if state.pending_refresh.contains_key(&uid) {
                    if let Some(reply) = reply {
                        let _ =
                            reply.send(Err(ProfilesError::RefreshInProgress { uid: uid.clone() }));
                    }
                    return Ok(());
                }

                if let Some(patch) = patch {
                    let patched = Self::run_state_write(&myself, state, {
                        let uid = uid.clone();
                        move |profiles| {
                            let Some(item) = profiles.items.get_mut(&uid) else {
                                return Err(ProfilesError::ProfileNotFound(uid.clone()));
                            };
                            match item.definition.source_mut() {
                                Some(ProfileSource::Remote { option, .. }) => {
                                    use struct_patch::Patch as _;
                                    option.apply(patch);
                                    Ok(AffectsRule::Never)
                                }
                                _ => Err(ProfilesError::NotARemoteProfile),
                            }
                        }
                    })
                    .await;
                    if let Err(err) = patched {
                        if let Some(reply) = reply {
                            let _ = reply.send(Err(err));
                        }
                        return Ok(());
                    }
                }

                let snapshot = Self::current_state(state);
                let Some(item) = snapshot.items.get(&uid) else {
                    if let Some(reply) = reply {
                        let _ = reply.send(Err(ProfilesError::ProfileNotFound(uid.clone())));
                    }
                    return Ok(());
                };
                let Some(ProfileSource::Remote { url, option, .. }) = item.definition.source()
                else {
                    if let Some(reply) = reply {
                        let _ = reply.send(Err(ProfilesError::NotARemoteProfile));
                    }
                    return Ok(());
                };

                let definition = item.definition.clone();
                let definition_fingerprint = match Self::fingerprint(&uid, &definition) {
                    Ok(fingerprint) => fingerprint,
                    Err(error) => {
                        Self::record_source(
                            state,
                            &uid,
                            origin.source(),
                            SourceOutcome::Failed {
                                candidate_snapshot_id: None,
                                message: "subscription definition could not be fingerprinted"
                                    .into(),
                            },
                        );
                        if let Some(reply) = reply {
                            let _ = reply.send(Err(error));
                        }
                        return Ok(());
                    }
                };
                let url = url.clone();
                let option = option.clone();
                let token = RefreshAttemptToken(state.next_refresh_token);
                state.next_refresh_token += 1;
                let actor = myself.clone();
                let settle_uid = uid.clone();
                let settle_url = url.clone();
                let task = Self::spawn_download(
                    Arc::clone(&state.fetcher),
                    url,
                    option,
                    definition,
                    job_context.clone(),
                    move |outcome| {
                        let _ = actor.cast(ProfilesActorMessage::CommitRefreshed {
                            uid: settle_uid,
                            token,
                            url: settle_url,
                            definition_fingerprint,
                            outcome,
                        });
                    },
                );
                state.pending_refresh.insert(
                    uid,
                    PendingRefresh {
                        context: job_context,
                        token,
                        origin,
                        reply,
                        task,
                    },
                );
            }
            ProfilesActorMessage::CommitRefreshed {
                uid,
                token,
                url,
                definition_fingerprint,
                outcome,
            } => {
                // Only the attempt that started this download may settle it. A
                // completion whose entry was aborted, or replaced by a newer
                // attempt, commits nothing and leaves that entry alone.
                if state
                    .pending_refresh
                    .get(&uid)
                    .is_none_or(|pending| pending.token != token)
                {
                    return Ok(());
                }
                let Some(pending) = state.pending_refresh.remove(&uid) else {
                    return Ok(());
                };
                let conclude = Self::conclude_refresh(
                    &myself,
                    state,
                    &uid,
                    url,
                    definition_fingerprint,
                    outcome,
                );
                let conclusion = match &pending.context {
                    Some(context) => context.instrument(conclude).await,
                    None => conclude.await,
                };
                let (outcome, result) = conclusion.settle();
                Self::record_source(state, &uid, pending.origin.source(), outcome);
                if let Some(reply) = pending.reply {
                    let _ = reply.send(result);
                }
            }
            ProfilesActorMessage::ImportRemote {
                url,
                transform,
                metadata,
                option,
                update_interval_explicit,
                folder,
                reply,
            } => {
                let before = Self::current_state(state);
                if let Err(error) = Self::validate_import_request(
                    &before,
                    &metadata,
                    url.clone(),
                    transform,
                    option.clone(),
                    folder.as_ref(),
                ) {
                    let _ = reply.send(Err(error));
                    return Ok(());
                }

                let token = ImportOperationToken(state.next_import_token);
                state.next_import_token = state.next_import_token.wrapping_add(1).max(1);
                let actor = myself.clone();
                let definition_for_validation = remote_import_definition(
                    url.clone(),
                    transform,
                    option.clone(),
                    ManagedProfilePath::new("pending.yaml").expect("static managed path is valid"),
                    SubscriptionInfo::default(),
                    None,
                );
                let task = Self::spawn_download(
                    Arc::clone(&state.fetcher),
                    url.clone(),
                    option.clone(),
                    definition_for_validation,
                    None,
                    move |outcome| {
                        let _ = actor.cast(ProfilesActorMessage::CommitImported { token, outcome });
                    },
                );
                state.pending_imports.insert(
                    token,
                    PendingImport {
                        reply,
                        metadata,
                        url,
                        transform,
                        option,
                        update_interval_explicit,
                        folder,
                        task,
                    },
                );
            }
            ProfilesActorMessage::CommitImported { token, outcome } => {
                let Some(pending) = state.pending_imports.remove(&token) else {
                    // Actor restart / late completion: nothing durable was written.
                    return Ok(());
                };
                // Cancellation before durable commit begins: discard fetch result.
                if pending.reply.is_closed() {
                    return Ok(());
                }

                let result = match outcome {
                    RefreshOutcome::Failed { message, source } => {
                        Err(Self::fetch_failure(message, source, true))
                    }
                    RefreshOutcome::Succeeded {
                        subscription,
                        suggested_update_interval_minutes,
                        content,
                        filename,
                    } => {
                        let versioned = state.manager.snapshot_handle().load();
                        let expected_version = versioned.version;
                        let before = versioned.state.clone();
                        drop(versioned);

                        let mut option = pending.option;
                        if !pending.update_interval_explicit
                            && let Some(minutes) = suggested_update_interval_minutes
                        {
                            option.update_interval_minutes =
                                RemoteSyncInterval::from_minutes(minutes);
                        }
                        let mut metadata = pending.metadata;
                        if let Some(name) = synced_name(metadata.custom_name, &filename) {
                            metadata.name = name;
                        }

                        let mut definition = remote_import_definition(
                            pending.url,
                            pending.transform,
                            option,
                            ManagedProfilePath::new("pending.yaml")
                                .expect("static managed path is valid"),
                            subscription,
                            Some(time::OffsetDateTime::now_utc()),
                        );
                        if let Err(source) =
                            Self::validate_fetched_content_typed(&definition, &content)
                        {
                            Err(ProfilesError::ProfileContentRejected { source })
                        } else {
                            let uid = Self::generate_uid(&definition, &before);
                            let ext = Self::canonical_extension(&definition);
                            let canonical = ManagedProfilePath::new(format!("{uid}.{ext}"))
                                .expect("uid-derived path is always a valid managed path");
                            if let Some(source) = definition.source_mut() {
                                source.materialized_mut().file = canonical.clone();
                            }
                            let mut next = before.clone();
                            if !next.append_item(ProfileItem {
                                uid: uid.clone(),
                                metadata,
                                definition,
                            }) {
                                Err(ProfilesError::ProfileIdCollision { uid: uid.clone() })
                            } else if let Err(error) =
                                Self::join_folder(&mut next, &uid, pending.folder.as_ref())
                            {
                                Err(error)
                            } else {
                                // If the caller closed between the pre-check and
                                // the first durable step, a complete valid profile
                                // may still remain — never an empty shell.
                                Self::commit_with_resources(
                                    &myself,
                                    state,
                                    None,
                                    expected_version,
                                    before,
                                    next,
                                    AffectsRule::Never,
                                    Some((canonical, MaterializationResource::File { content })),
                                    None,
                                    Some(uid),
                                )
                                .await
                            }
                        }
                    }
                };
                let _ = pending.reply.send(result);
            }
            ProfilesActorMessage::ExternalFileChanged { uid } => {
                if state.gate != ProducerGate::Running || !state.allow_external_profiles {
                    return Ok(());
                }
                let snapshot = Self::current_state(state);
                let Some(item) = snapshot.items.get(&uid) else {
                    return Ok(());
                };
                let Some(ProfileSource::Local {
                    binding:
                        LocalBinding::External {
                            materialized,
                            target,
                            mode,
                        },
                }) = item.definition.source()
                else {
                    return Ok(());
                };

                if *mode == ExternalMode::Mirror {
                    let outcome = Self::sync_mirror(
                        &myself,
                        state,
                        &uid,
                        target.clone(),
                        materialized.file.clone(),
                        item.definition.clone(),
                    )
                    .await;
                    Self::record_source(state, &uid, SourceOrigin::ExternalFile, outcome);
                    return Ok(());
                }

                let result = Self::run_state_write(&myself, state, {
                    let uid = uid.clone();
                    move |profiles| {
                        let Some(item) = profiles.items.get_mut(&uid) else {
                            return Err(ProfilesError::ProfileNotFound(uid.clone()));
                        };
                        match item.definition.source_mut() {
                            Some(ProfileSource::Local {
                                binding: LocalBinding::External { materialized, .. },
                            }) => {
                                materialized.updated_at = Some(time::OffsetDateTime::now_utc());
                                Ok(AffectsRule::Touched(uid.clone()))
                            }
                            _ => Err(ProfilesError::ProfileNotFound(uid.clone())),
                        }
                    }
                })
                .await;
                let outcome = match result {
                    Ok(report) => committed_receipt(&report),
                    Err(error) => {
                        tracing::warn!(uid = %uid, %error, "failed to commit external profile change");
                        SourceOutcome::refused(
                            SourceOutcome::EXTERNAL_SOURCE_REJECTED,
                            "external profile source transaction refused",
                            error.candidate_snapshot_id().cloned(),
                        )
                    }
                };
                Self::record_source(state, &uid, SourceOrigin::ExternalFile, outcome);
            }
            ProfilesActorMessage::ReplaceDefinition {
                uid,
                definition,
                reply,
            } => {
                let versioned = state.manager.snapshot_handle().load();
                let expected_version = versioned.version;
                let before = versioned.state.clone();
                drop(versioned);
                let result = match before.items.get(&uid) {
                    None => Err(ProfilesError::ProfileNotFound(uid.clone())),
                    Some(previous_item) => {
                        let previous_source = previous_item.definition.source().cloned();
                        let mut definition = definition;
                        let ext = Self::canonical_extension(&definition);
                        let canonical = ManagedProfilePath::new(format!("{uid}.{ext}"))
                            .expect("uid-derived path is always a valid managed path");
                        let same_slot = match (&previous_source, definition.source()) {
                            (Some(previous), Some(next)) => {
                                Self::retains_materialization(previous, next, &canonical)
                            }
                            _ => false,
                        };
                        if let Some(source) = definition.source_mut() {
                            let materialized = source.materialized_mut();
                            materialized.file = canonical.clone();
                            materialized.updated_at = if same_slot {
                                previous_source
                                    .as_ref()
                                    .and_then(|source| source.materialized().updated_at)
                            } else {
                                None
                            };
                            if let ProfileSource::Remote { subscription, .. } = source {
                                *subscription = match (same_slot, previous_source.as_ref()) {
                                    (
                                        true,
                                        Some(ProfileSource::Remote {
                                            subscription: previous,
                                            ..
                                        }),
                                    ) => previous.clone(),
                                    _ => SubscriptionInfo::default(),
                                };
                            }
                        }
                        let cleanup_path = previous_source.as_ref().and_then(|previous| {
                            let old_path = previous.materialized().file.clone();
                            (definition.source().is_none() || old_path != canonical)
                                .then_some(old_path)
                        });
                        // A changed remote definition receives a durable empty
                        // placeholder instead of retaining stale bytes. Its next
                        // refresh replaces it through the file-first protocol.
                        let resource = if same_slot {
                            Ok(None)
                        } else {
                            Self::resource_for_definition(state, &uid, &definition, None).await
                        };
                        match resource {
                            Err(error) => Err(error),
                            Ok(resource) => {
                                let mut next = before.clone();
                                let item = next
                                    .items
                                    .get_mut(&uid)
                                    .expect("replacement target remains in the candidate snapshot");
                                item.set_definition(definition);
                                Self::commit_with_resources(
                                    &myself,
                                    state,
                                    None,
                                    expected_version,
                                    before,
                                    next,
                                    AffectsRule::Touched(uid),
                                    resource.map(|resource| (canonical, resource)),
                                    cleanup_path,
                                    None,
                                )
                                .await
                            }
                        }
                    }
                };
                let _ = reply.send(result);
            }
            ProfilesActorMessage::ReconcileMaterializations => {
                match Self::reconcile_materializations(state).await {
                    Ok(Some((report, recovered))) => {
                        Self::log_reconcile_report(&report);
                        // A clean pass leaves no file deferred.
                        if report.degradations.is_empty() {
                            state.sources.complete_deferred();
                        }
                        if recovered
                            && state.gate == ProducerGate::Running
                            && state.allow_external_profiles
                        {
                            Self::catch_up_mirrors(&myself, state, &Self::current_state(state))
                                .await;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        tracing::warn!(
                            error = %error,
                            "profile materialization reconcile failed"
                        );
                    }
                }
            }
            ProfilesActorMessage::StartProducers { reply } => {
                Self::start_producers(&myself, state, reply).await;
            }
        }
        Ok(())
    }

    async fn post_stop(
        &self,
        _myself: ActorRef<Self::Msg>,
        state: &mut Self::State,
    ) -> Result<(), ActorProcessingErr> {
        if let Some(timer) = state.reconcile_task.take() {
            timer.abort();
        }
        state.external_watchers.shutdown();
        // The downloads are cut short and awaited, so none outlives the actor;
        // their callers learn that the application is shutting down.
        let mut downloads = Vec::new();
        for (_, pending) in state.pending_refresh.drain() {
            pending.task.abort();
            downloads.push((pending.task, pending.reply));
        }
        for (_, pending) in state.pending_imports.drain() {
            pending.task.abort();
            downloads.push((pending.task, Some(pending.reply)));
        }
        for (task, reply) in downloads {
            if let Err(error) = task.await
                && let Ok(panic) = error.try_into_panic()
            {
                std::panic::resume_unwind(panic);
            }
            if let Some(reply) = reply {
                let _ = reply.send(Err(ProfilesError::ShuttingDown));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_config::profile::{ConfigDefinition, FileConfig, MaterializedFile};
    use chimera_contracts::runtime_error::RuntimeCheckUnavailable;

    fn config_definition() -> ProfileDefinition {
        ProfileDefinition::Config {
            config: ConfigDefinition::File(FileConfig {
                source: ProfileSource::Local {
                    binding: LocalBinding::Managed {
                        materialized: MaterializedFile {
                            file: ManagedProfilePath::new("p1.yaml").unwrap(),
                            updated_at: None,
                        },
                    },
                },
                transforms: vec![],
            }),
        }
    }

    fn overlay_definition() -> ProfileDefinition {
        ProfileDefinition::Transform {
            transform: TransformDefinition::Overlay(chimera_config::profile::OverlayTransform {
                source: ProfileSource::Local {
                    binding: LocalBinding::Managed {
                        materialized: MaterializedFile {
                            file: ManagedProfilePath::new("t1.yaml").unwrap(),
                            updated_at: None,
                        },
                    },
                },
            }),
        }
    }

    /// Config subscriptions must carry proxies (legacy remote.rs semantics);
    /// overlays only require a mapping.
    #[test]
    fn runtime_check_failure_retains_real_core_kind_and_retryability() {
        use chimera_core_manager::CoreErrorKind;
        let refusal =
            ProfilesActor::runtime_gate_failure(Arc::new(RuntimeError::CoreRejectedConfig {
                candidate_snapshot_id: None,
                core_kind: Some(CoreErrorKind::ConfigCheckFailed),
                message: "invalid proposed YAML".into(),
            }));
        let ProfilesError::Commit {
            source: CommitAborted::RuntimeRefused { errors, source },
        } = &refusal
        else {
            panic!("a Core check rejection must not be recorded as unavailable");
        };
        assert!(matches!(
            errors[0].as_ref(),
            RuntimeError::CoreRejectedConfig {
                core_kind: Some(CoreErrorKind::ConfigCheckFailed),
                ..
            }
        ));
        assert!(source.downcast_ref::<Arc<RuntimeError>>().is_some());
        assert_eq!(
            serde_json::to_value(&refusal.typed_failure()).unwrap()["reason"],
            "runtime_refused"
        );

        let unavailable =
            ProfilesActor::runtime_gate_failure(Arc::new(RuntimeError::CheckUnavailable {
                candidate_snapshot_id: None,
                reason: RuntimeCheckUnavailable::Backend {
                    kind: Some(CoreErrorKind::BackendUnavailable),
                    retryable: true,
                    message: "service is reconnecting".into(),
                },
            }));
        let ProfilesError::Commit {
            source: CommitAborted::RuntimeFailed { errors, .. },
        } = &unavailable
        else {
            panic!("failed validation must preserve the missing verdict");
        };
        assert!(matches!(
            errors[0].as_ref(),
            RuntimeError::CheckUnavailable {
                reason: RuntimeCheckUnavailable::Backend {
                    kind: Some(CoreErrorKind::BackendUnavailable),
                    retryable: true,
                    ..
                },
                ..
            }
        ));
    }

    #[test]
    fn candidate_build_failure_preserves_the_real_cause_without_forging_rejection() {
        let error = ProfilesActor::runtime_gate_failure(Arc::new(RuntimeError::BuildRuntime {
            candidate_snapshot_id: None,
            source: chimera_profile_transform::RuntimeBuildError::ConfigNotMapping,
        }));
        let ProfilesError::Commit {
            source: CommitAborted::RuntimeFailed { errors, .. },
        } = error
        else {
            panic!("a build failure is not a Core rejection");
        };
        assert!(matches!(
            errors[0].as_ref(),
            RuntimeError::BuildRuntime {
                candidate_snapshot_id: None,
                source: chimera_profile_transform::RuntimeBuildError::ConfigNotMapping,
            }
        ));
        assert_eq!(
            serde_json::to_value(&errors[0]).unwrap(),
            serde_json::json!({"kind":"build_runtime","source":{"kind":"config_not_mapping"}})
        );
    }

    #[test]
    fn unknown_validator_error_does_not_forge_an_explicit_core_rejection() {
        let error = ProfilesActor::runtime_gate_failure(Arc::new(RuntimeError::CheckUnavailable {
            candidate_snapshot_id: None,
            reason: RuntimeCheckUnavailable::Other {
                reason: "candidate input resolver could not be reached".into(),
            },
        }));
        assert!(matches!(
            &error,
            ProfilesError::Commit {
                source: CommitAborted::RuntimeFailed { .. }
            }
        ));
        assert_eq!(
            serde_json::to_value(error.typed_failure()).unwrap()["reason"],
            "runtime_failed"
        );
    }

    #[test]
    fn profile_reference_and_reorder_errors_preserve_typed_source_fields() {
        let cases = [
            (
                ProfilesError::ProfileInUse {
                    uid: ProfileId("target".into()),
                    referrers: vec![ProfileId("referrer".into())],
                    current: true,
                    global_transforms: false,
                },
                "profile_in_use",
            ),
            (
                ProfilesError::ReorderListSizeMismatch {
                    expected: 3,
                    got: 2,
                },
                "reorder_list_size_mismatch",
            ),
            (
                ProfilesError::ReorderListDuplicate {
                    uid: ProfileId("duplicate".into()),
                },
                "reorder_list_duplicate",
            ),
        ];
        for (error, expected_kind) in cases {
            let wire = serde_json::to_value(error.typed_failure()).unwrap();
            assert_eq!(wire["kind"], expected_kind);
        }
    }

    #[test]
    fn source_write_failures_keep_actual_manager_error_and_typed_commit_class() {
        use crate::state::ReplaceIfVersionError;

        for (source, expected) in [
            (
                ReplaceIfVersionError::WriteConfig(anyhow::anyhow!("config was not persisted")),
                CommitFailureReason::WriteConfig,
            ),
            (
                ReplaceIfVersionError::LocalWrite(anyhow::Error::new(
                    ProfileFileError::JournalNotFound {
                        operation_id: "staged-1".into(),
                    },
                )),
                CommitFailureReason::LocalWrite,
            ),
        ] {
            let reason = ProfilesActor::commit_failure_reason(&source);
            assert_eq!(reason, Some(expected));
            let failure = ProfilesError::SourceTransaction {
                candidate_snapshot_id: None,
                reason,
                source,
                cleanup: None,
                cleanup_failures: Vec::new(),
            };
            let typed = failure.typed_failure();
            let wire = serde_json::to_value(typed).unwrap();
            assert_eq!(wire["kind"], "commit");
            assert_eq!(wire["reason"], serde_json::to_value(expected).unwrap(),);
            assert!(std::error::Error::source(&failure).is_some());
        }
    }

    #[test]
    fn failed_materialization_recovery_retains_both_independent_port_causes() {
        use crate::state::ReplaceIfVersionError;

        let resource = ProfileFileError::JournalNotFound {
            operation_id: "resource-staged".into(),
        };
        let cleanup = ProfileFileError::CleanupAlreadyActivated;
        let recovery = anyhow::Error::new(MaterializationRecoveryFailure {
            resource: Some(anyhow::Error::new(resource)),
            cleanup: Some(anyhow::Error::new(cleanup)),
        });
        let source = ReplaceIfVersionError::ResourceRecovery {
            cause: anyhow::anyhow!("file source write refused"),
            recovery_error: recovery,
        };
        let reason = ProfilesActor::commit_failure_reason(&source);
        assert_eq!(reason, Some(CommitFailureReason::RecoverAfterWriteFailure));
        let ReplaceIfVersionError::ResourceRecovery { recovery_error, .. } = &source else {
            unreachable!()
        };
        let retained = recovery_error
            .downcast_ref::<MaterializationRecoveryFailure>()
            .expect("original port failures must survive persistence recovery");
        assert!(retained.resource.as_ref().unwrap().is::<ProfileFileError>());
        assert!(retained.cleanup.as_ref().unwrap().is::<ProfileFileError>());
        let refused = ProfilesError::SourceTransaction {
            candidate_snapshot_id: None,
            source,
            reason,
            cleanup: None,
            cleanup_failures: Vec::new(),
        };
        assert!(matches!(
            refused.typed_failure(),
            ProfileFailure::Commit {
                reason: CommitFailureReason::RecoverAfterWriteFailure
            }
        ));
    }

    #[test]
    fn refused_precommit_cleanup_keeps_both_sources_and_the_legacy_message() {
        let cleanup_errors = vec![
            anyhow::Error::new(ProfileFileError::JournalNotFound {
                operation_id: "staged".into(),
            }),
            anyhow::Error::new(ProfileFileError::CleanupAlreadyActivated),
        ];
        let combined = cleanup_errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ");
        let conflict = ProfilesError::ConflictCleanup {
            candidate_snapshot_id: None,
            expected: 3,
            actual: 4,
            cleanup: combined.clone(),
            cleanup_failures: cleanup_errors,
        };
        let ProfilesError::ConflictCleanup {
            cleanup_failures, ..
        } = &conflict
        else {
            unreachable!()
        };
        assert_eq!(cleanup_failures.len(), 2);
        assert!(
            cleanup_failures
                .iter()
                .all(|error| error.is::<ProfileFileError>())
        );
        assert_eq!(
            serde_json::to_value(conflict.typed_failure()).unwrap()["cleanup"],
            combined
        );
    }

    #[test]
    fn profile_validation_and_version_conflicts_keep_original_typed_sources() {
        let id = ProfileId("missing".into());
        let error = ProfilesError::ValidationFailed(vec![ProfileValidationError::CurrentNotFound(
            id.clone(),
        )]);
        let typed = error.typed_failure();
        let wire = serde_json::to_value(typed).unwrap();
        assert_eq!(wire["kind"], "validation_failed");
        assert_eq!(wire["errors"][0]["CurrentNotFound"], "missing");

        let conflict = ProfilesError::ConflictCleanup {
            candidate_snapshot_id: None,
            expected: 10,
            actual: 11,
            cleanup: "staging recovery needs reconciliation".into(),
            cleanup_failures: vec![anyhow::anyhow!("staging recovery needs reconciliation")],
        };
        let wire = serde_json::to_value(conflict.typed_failure()).unwrap();
        assert_eq!(wire["kind"], "version_conflict");
        assert_eq!(wire["expected"], 10);
        assert_eq!(wire["actual"], 11);
        assert_eq!(wire["cleanup"], "staging recovery needs reconciliation");
        assert_eq!(
            serde_json::to_value(
                ProfilesError::Persist("private diagnostic sentinel".into()).typed_failure()
            )
            .unwrap(),
            serde_json::json!({"kind": "persist"})
        );
    }

    #[test]
    fn file_materialization_error_retains_its_actual_port_source() {
        let source = ProfileFileError::ReadFile {
            path: std::path::PathBuf::from("profiles/materialized.yaml").into(),
            source: std::io::Error::other("filesystem permission denied"),
        };
        let error = ProfilesActor::materialization_error("prepare materialization", source);
        let ProfilesError::MaterializationFile {
            context,
            operation,
            source,
            ..
        } = &error
        else {
            panic!("typed ProfileFileError must survive the materialization boundary");
        };
        assert_eq!(*context, "prepare materialization");
        assert_eq!(*operation, Some(MaterializationOperation::PrepareFileFirst));
        assert!(source.to_string().contains("profiles/materialized.yaml"));
        assert!(
            std::error::Error::source(&error)
                .expect("the actor preserves the original file failure")
                .to_string()
                .contains("profiles/materialized.yaml")
        );
    }

    #[test]
    fn typed_content_validation_keeps_original_yaml_and_expected_ref_reason() {
        let definition = config_definition();
        let error = ProfilesActor::validate_fetched_content_typed(&definition, "[")
            .expect_err("invalid YAML must be rejected before source commit");
        assert!(matches!(error, ProfileContentError::NotYamlMapping { .. }));
        assert!(std::error::Error::source(&error).is_some());
        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            serde_json::json!({ "kind": "not_yaml_mapping" }),
        );
        let missing = ProfilesActor::validate_fetched_content_typed(&definition, "{}")
            .expect_err("remote config must have proxies or providers");
        assert!(matches!(missing, ProfileContentError::MissingProxies));
        assert_eq!(
            serde_json::to_value(missing).unwrap(),
            serde_json::json!({ "kind": "missing_proxies" }),
        );
    }

    #[test]
    fn real_subscription_fetch_source_survives_mailbox_settlement() {
        let source = SubscriptionFetchError::SubscriptionHttpStatus { status: 403 };
        let error = ProfilesActor::fetch_failure(
            "download failed: 403".into(),
            Some(RefreshFailureSource::Subscription {
                url: url::Url::parse("https://example.com/sub.yaml").unwrap(),
                source,
            }),
            false,
        );
        assert!(matches!(
            &error,
            ProfilesError::FetchSubscription {
                source: SubscriptionFetchError::SubscriptionHttpStatus { status: 403 },
                ..
            }
        ));
        assert!(std::error::Error::source(&error).is_some());
        let unknown = ProfilesActor::fetch_failure("download failed: other".into(), None, true);
        assert!(matches!(unknown, ProfilesError::ImportFailed { .. }));
    }

    #[test]
    fn config_content_requires_proxies_key() {
        let definition = config_definition();
        assert!(ProfilesActor::validate_fetched_content(&definition, "{}\n").is_err());
        assert!(ProfilesActor::validate_fetched_content(&definition, "proxies: []\n").is_ok());
        assert!(
            ProfilesActor::validate_fetched_content(&definition, "proxy-providers: {}\n").is_ok()
        );
    }

    #[test]
    fn overlay_content_needs_only_a_mapping() {
        let definition = overlay_definition();
        assert!(ProfilesActor::validate_fetched_content(&definition, "a: 1\n").is_ok());
    }

    #[test]
    fn synced_name_syncs_only_unpinned_profiles_with_a_server_name() {
        assert_eq!(
            synced_name(false, &Some("Server Name".into())),
            Some("Server Name".into())
        );
        assert_eq!(synced_name(true, &Some("Server Name".into())), None);
        assert_eq!(synced_name(false, &None), None);
        assert_eq!(synced_name(false, &Some("   ".into())), None);
    }
}

#[cfg(test)]
mod current_closure_tests {
    use super::ProfilesActor;
    use crate::client::reconciler::inputs::FrozenProfileContent;
    use chimera_config::profile::{
        CompositionConfig, ConfigDefinition, FileConfig, LocalBinding, MaterializedFile,
        ProfileItem, ProfileMetadata, ProfileSource,
    };
    use chimera_config::profile::{ProfileDefinition, ProfileId, Profiles};
    use chimera_config::{
        profile::ManagedProfilePath,
        runtime::executor::{PortError, ProfileContentSource},
    };
    use std::collections::BTreeMap;

    struct MemorySource(BTreeMap<String, String>);
    impl ProfileContentSource for MemorySource {
        fn read(&self, path: &ManagedProfilePath) -> Result<String, PortError> {
            self.0
                .get(&path.to_string())
                .cloned()
                .ok_or_else(|| format!("missing captured source: {path}").into())
        }
    }

    fn file_profile(id: &str, file: &str, transforms: &[&str]) -> ProfileItem {
        ProfileItem {
            uid: ProfileId(id.into()),
            metadata: ProfileMetadata {
                name: id.into(),
                desc: None,
                custom_name: true,
            },
            definition: ProfileDefinition::Config {
                config: ConfigDefinition::File(FileConfig {
                    source: ProfileSource::Local {
                        binding: LocalBinding::Managed {
                            materialized: MaterializedFile {
                                file: ManagedProfilePath::new(file).unwrap(),
                                updated_at: None,
                            },
                        },
                    },
                    transforms: transforms
                        .iter()
                        .map(|id| ProfileId((*id).into()))
                        .collect(),
                }),
            },
        }
    }

    #[test]
    fn external_profile_policy_preserves_inactive_entries_but_refuses_new_or_selected_ones() {
        use chimera_config::profile::{ExternalMode, ExternalProfilePath, ProfileValidationError};
        let uid = ProfileId("pAbc1234".into());
        let mut item = file_profile(&uid.0, "pAbc1234.yaml", &[]);
        let ProfileDefinition::Config {
            config: ConfigDefinition::File(config),
        } = &mut item.definition
        else {
            unreachable!()
        };
        config.source = ProfileSource::Local {
            binding: LocalBinding::External {
                target: ExternalProfilePath::new(
                    std::env::temp_dir()
                        .join("external.yaml")
                        .to_string_lossy()
                        .into_owned(),
                )
                .unwrap(),
                mode: ExternalMode::Mirror,
                materialized: MaterializedFile {
                    file: ManagedProfilePath::new("pAbc1234.yaml").unwrap(),
                    updated_at: None,
                },
            },
        };
        let mut before = Profiles::default();
        let mut next = before.clone();
        next.items.insert(uid.clone(), item);
        ProfilesActor::prepare_candidate(&before, next.clone(), true).unwrap();
        let refused = |old: &Profiles, new: Profiles| {
            matches!(ProfilesActor::prepare_candidate(old,new,false),
            Err(super::ProfilesError::ValidationFailed(errors)) if matches!(errors.as_slice(),[ProfileValidationError::ExternalProfileDisabled{profile}] if profile==&uid))
        };
        assert!(refused(&before, next.clone()));
        before = next.clone();
        ProfilesActor::prepare_candidate(&before, next.clone(), false).unwrap();
        next.current = Some(uid.clone());
        assert!(refused(&before, next));
    }

    #[test]
    fn closure_retains_global_current_and_selected_transforms_in_order() {
        let mut profiles = Profiles::default();
        profiles.global_transforms = vec![ProfileId("global".into())];
        profiles.current = Some(ProfileId("selected".into()));
        profiles.items.insert(
            ProfileId("selected".into()),
            file_profile("selected", "selected.yaml", &["local", "global"]),
        );
        let ids: Vec<_> = ProfilesActor::current_closure(&profiles)
            .into_iter()
            .map(|id| id.0)
            .collect();
        assert_eq!(ids, ["global", "selected", "local"]);
    }

    #[test]
    fn composition_closure_includes_base_contributors_and_their_scoped_transforms() {
        let mut profiles = Profiles::default();
        profiles.global_transforms = vec![ProfileId("global".into())];
        profiles.current = Some(ProfileId("composed".into()));
        profiles.items.insert(
            ProfileId("composed".into()),
            ProfileItem {
                uid: ProfileId("composed".into()),
                metadata: ProfileMetadata {
                    name: "composed".into(),
                    desc: None,
                    custom_name: true,
                },
                definition: ProfileDefinition::Config {
                    config: ConfigDefinition::Composition(CompositionConfig {
                        base: Some(ProfileId("base".into())),
                        extend_proxies_from: vec![ProfileId("extra".into())],
                        transforms: vec![ProfileId("after".into())],
                    }),
                },
            },
        );
        profiles.items.insert(
            ProfileId("base".into()),
            file_profile("base", "base.yaml", &["base-script"]),
        );
        profiles.items.insert(
            ProfileId("extra".into()),
            file_profile("extra", "extra.yaml", &["extra-script"]),
        );
        let ids: Vec<_> = ProfilesActor::current_closure(&profiles)
            .into_iter()
            .map(|id| id.0)
            .collect();
        assert_eq!(
            ids,
            [
                "global",
                "composed",
                "base",
                "extra",
                "after",
                "base-script",
                "extra-script"
            ]
        );
    }

    #[test]
    fn capture_keeps_read_errors_until_a_matching_staged_override_replaces_them() {
        let mut profiles = Profiles::default();
        profiles.current = Some(ProfileId("selected".into()));
        profiles.items.insert(
            ProfileId("selected".into()),
            file_profile("selected", "selected.yaml", &[]),
        );
        let missing = MemorySource(BTreeMap::new());
        let frozen = FrozenProfileContent::capture_content(&profiles, &missing, BTreeMap::new());
        let path = ManagedProfilePath::new("selected.yaml").unwrap();
        assert!(frozen.read(&path).is_err());

        let frozen = FrozenProfileContent::capture_content(
            &profiles,
            &missing,
            BTreeMap::from([
                ("selected.yaml".into(), "proxies: []".into()),
                ("unused.yaml".into(), "ignored".into()),
            ]),
        );
        assert_eq!(frozen.read(&path).unwrap(), "proxies: []");
        assert!(!frozen.0.contains_key("unused.yaml"));
        assert!(
            frozen
                .read(&ManagedProfilePath::new("not-captured.yaml").unwrap())
                .is_err()
        );
    }
}

use crate::state::mutation::ProfileRecoveryRequired;
