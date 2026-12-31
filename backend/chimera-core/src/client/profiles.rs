//! Typed client for the ProfilesActor. Committed reads come from the state
//! snapshot handle; writes go through the actor with no RPC timeout.
use crate::state::profiles::sources::SourcesSnapshot;

use crate::state::mutation::{ProfileContentLock, ProfileContentReader, ProfileMutationPort};

use chimera_migration::modules::profiles::ProfilesFormat;
use std::{sync::Arc, time::Duration};

use crate::{
    profile_import::{self, ProfileUrlProbe},
    state::{PersistentStateManagerSetup, StateSnapshot},
};
use anyhow::Context as _;
use camino::Utf8PathBuf;
use chimera_config::profile::{
    FolderId, NewProfileRequest, ProfileDefinition, ProfileId, ProfileLayout, ProfileMetadata,
    ProfileMetadataPatch, Profiles, ProxyGroupLayout, RemoteProfileOptions,
    RemoteProfileOptionsPatch, TransformKind,
};
use chimera_contracts::profiles::error::SubscriptionFetchError;
use ractor::{Actor, ActorRef, RpcReplyPort, rpc::CallResult};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::state::profiles::{
    CommitReport, ProfilesActor, ProfilesActorArgs, ProfilesActorMessage, ProfilesError, ReorderOp,
    ports::{ProfileFsPort, ProfileMaterializationPort, SubscriptionFetcher},
};

#[derive(Clone)]
pub struct ProfilesClient {
    inner: Arc<ProfilesClientInner>,
}

struct ProfilesClientInner {
    actor_ref: ActorRef<ProfilesActorMessage>,
    /// Committed state, read straight from the coordinator's store so a reader
    /// never queues behind a mutation the actor is still holding open.
    snapshot: StateSnapshot<Profiles>,
    content_lock: ProfileContentLock,
    jobs: crate::state::profiles::jobs::ProfileJobs,
    sources: tokio::sync::watch::Receiver<crate::state::profiles::sources::SourcesSnapshot>,
    // Shared with the actor; a probe downloads without touching its state.
    fetcher: Arc<dyn SubscriptionFetcher>,
    #[cfg(any(test, feature = "test-support"))]
    _test_owner: Option<TestJobsOwner>,
}

#[cfg(any(test, feature = "test-support"))]
struct TestJobsOwner {
    shutdown: CancellationToken,
    tasks: TaskTracker,
}

#[cfg(any(test, feature = "test-support"))]
impl Drop for TestJobsOwner {
    fn drop(&mut self) {
        self.shutdown.cancel();
        self.tasks.close();
    }
}

impl ProfilesClient {
    pub async fn new_with_jobs(
        mutations: Arc<dyn ProfileMutationPort>,
        profiles_path: Utf8PathBuf,
        jobs: chimera_jobs::JobsClient,
        fs: Arc<dyn ProfileFsPort>,
        fetcher: Arc<dyn SubscriptionFetcher>,
        materialization: Arc<dyn ProfileMaterializationPort>,
        shutdown: CancellationToken,
        tasks: &TaskTracker,
    ) -> anyhow::Result<Self> {
        Self::new_with_jobs_and_policy(
            mutations,
            ProfileContentLock::default(),
            profiles_path,
            jobs,
            fs,
            fetcher,
            materialization,
            true,
            None,
            shutdown,
            tasks,
        )
        .await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn attach_test_owner(&mut self, shutdown: CancellationToken, tasks: TaskTracker) {
        Arc::get_mut(&mut self.inner)
            .expect("new profiles client is uniquely held")
            ._test_owner = Some(TestJobsOwner { shutdown, tasks });
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_actor_ref(&self) -> &ActorRef<ProfilesActorMessage> {
        &self.inner.actor_ref
    }

    pub async fn new_with_jobs_and_policy(
        mutations: Arc<dyn ProfileMutationPort>,
        content_lock: ProfileContentLock,
        profiles_path: Utf8PathBuf,
        jobs: chimera_jobs::JobsClient,
        fs: Arc<dyn ProfileFsPort>,
        fetcher: Arc<dyn SubscriptionFetcher>,
        materialization: Arc<dyn ProfileMaterializationPort>,
        allow_external_profiles: bool,
        source_observer: Option<Arc<dyn crate::state::profiles::sources::SourceObserver>>,
        shutdown: CancellationToken,
        tasks: &TaskTracker,
    ) -> anyhow::Result<Self> {
        let jobs = crate::state::profiles::jobs::ProfileJobs::new(jobs);
        let should_load = chimera_migration::fs::config_node_exists(profiles_path.as_std_path())?;
        let setup = PersistentStateManagerSetup::<Profiles, ProfilesFormat>::builder()
            .config_path(profiles_path)
            .assemble();
        let mut manager = if should_load {
            setup
                .load()
                .await
                .context("failed to load profiles persistent state manager")?
        } else {
            setup
                .from_state(Profiles::default())
                .await
                .context("failed to initialize profiles persistent state manager")?
        };

        // Match ref: invalid folder presentation metadata must not prevent
        // loading an otherwise valid profile document. Persist the repair with
        // one new durable generation before exposing the snapshot.
        let mut loaded = manager.snapshot().as_ref().clone();
        let repair = loaded.repair_folders();
        let proxy_group_repair = loaded.repair_proxy_group_layouts();
        let dangling_current = loaded.clear_dangling_current();
        if !repair.is_empty() || !proxy_group_repair.is_empty() {
            tracing::warn!(
                ?repair,
                ?proxy_group_repair,
                "repaired malformed profile arrangements"
            );
        }
        let needs_repair =
            !repair.is_empty() || !proxy_group_repair.is_empty() || dangling_current.is_some();
        loaded
            .validate()
            .map_err(|errors| anyhow::anyhow!("profiles.yaml failed validation: {errors:?}"))?;
        let catalog = manager.snapshot();
        let preparation = materialization.clone();
        let mut guard = content_lock.write().await;
        let report = chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || preparation.reconcile(&catalog)).await,
        )
        .context("startup materialization reconcile failed")?;
        ProfilesActor::log_reconcile_report(&report);
        if report.content_recovery_pending() {
            *guard = Some(crate::state::mutation::ProfileRecoveryRequired::Journal);
            anyhow::ensure!(
                !needs_repair,
                "profile catalog repair requires materialization recovery"
            );
        }
        drop(guard);
        if needs_repair {
            // Replay against the on-disk revision before advancing it for repairs.
            loaded
                .bump_revision()
                .context("failed to advance profiles revision after repairing arrangements")?;
            manager
                .upsert(loaded)
                .await
                .context("failed to persist repaired profile arrangements")?;
            if let Some(id) = &dangling_current {
                tracing::warn!(
                    original_id = %id,
                    action = "clear_dangling_current",
                    "cleared missing selected profile"
                );
            }
        }

        let snapshot = manager.snapshot_handle();

        snapshot
            .load()
            .state
            .validate()
            .map_err(|errors| anyhow::anyhow!("profiles.yaml failed validation: {errors:?}"))?;

        let (sources_tx, sources) = tokio::sync::watch::channel(
            crate::state::profiles::sources::SourcesSnapshot::default(),
        );
        let actor_ref = Actor::spawn(
            None,
            ProfilesActor,
            ProfilesActorArgs {
                source_observer,
                mutations,
                allow_external_profiles,
                content_lock: content_lock.clone(),
                manager,
                fs,
                fetcher: fetcher.clone(),
                materialization,
                jobs: jobs.clone(),
                sources: sources_tx,
                shutdown: shutdown.clone(),
            },
        )
        .await
        .context("failed to spawn profiles actor")?
        .0;
        chimera_owner_support::shutdown::drain_on_shutdown(tasks, shutdown, actor_ref.get_cell());

        Ok(Self {
            inner: Arc::new(ProfilesClientInner {
                actor_ref,
                snapshot,
                content_lock,
                jobs,
                sources,
                fetcher,
                #[cfg(any(test, feature = "test-support"))]
                _test_owner: None,
            }),
        })
    }

    /// Latest background source receipt per profile, read without actor RPC.
    pub fn sources(&self) -> SourcesSnapshot {
        self.inner.sources.borrow().clone()
    }

    pub fn subscribe_sources(
        &self,
    ) -> tokio::sync::watch::Receiver<crate::state::profiles::sources::SourcesSnapshot> {
        self.inner.sources.clone()
    }

    /// The last committed profiles document. Reads bypass the mailbox, so an
    /// in-flight transaction parked in `on_prepare` cannot delay them.
    pub fn snapshot(&self) -> Arc<Profiles> {
        Arc::new(self.inner.snapshot.load().state.clone())
    }

    /// Read-only handle for collaborators that must observe committed state
    /// without holding a client that could write it.
    pub fn snapshot_handle(&self) -> StateSnapshot<Profiles> {
        self.inner.snapshot.clone()
    }

    /// Ref: a committed profile document and its managed bytes must be read
    /// under one consistency fence. The client remains read-only to callers.
    pub(crate) fn sync_content_lock(&self) -> ProfileContentLock {
        self.inner.content_lock.clone()
    }

    pub fn content_reader(&self) -> ProfileContentReader {
        ProfileContentReader::new(self.inner.snapshot.clone(), self.inner.content_lock.clone())
    }

    pub async fn save_file(
        &self,
        uid: ProfileId,
        content: String,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::SaveFile {
                uid,
                content,
                reply,
            },
            None,
        )
        .await
    }

    pub async fn set_current(
        &self,
        current: Option<ProfileId>,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::SetCurrent { current, reply },
            None,
        )
        .await
    }

    /// Atomically activate `uid` only if nothing is currently selected.
    /// Returns `Some(report)` when it activated, `None` when a current already
    /// existed (so the caller's activation was intentionally skipped).
    pub async fn set_current_if_none(
        &self,
        uid: ProfileId,
    ) -> Result<Option<CommitReport>, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::SetCurrentIfNone { uid, reply },
            None,
        )
        .await
    }

    pub(super) async fn set_script_options(
        &self,
        uid: ProfileId,
        options: std::collections::BTreeMap<String, serde_json::Value>,
        expected_version: Option<u64>,
    ) -> Result<Option<CommitReport>, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::SetScriptOptions {
                uid,
                options,
                expected_version,
                reply,
            },
            None,
        )
        .await
    }
    pub async fn set_global_transforms(
        &self,
        ids: Vec<ProfileId>,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::SetGlobalTransforms { ids, reply },
            None,
        )
        .await
    }

    pub async fn set_valid_fields(
        &self,
        fields: Vec<String>,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::SetValidFields { fields, reply },
            None,
        )
        .await
    }

    pub fn version(&self) -> chimera_state_engine::Version {
        self.inner.snapshot.load().version
    }
    pub(crate) async fn replace_for(
        &self,
        profiles: Profiles,
        expected: crate::state::Version,
        by: crate::state::mutation::ports::Attribution,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::Replace {
                profiles,
                expected: Some(expected),
                by,
                reply,
            },
            None,
        )
        .await
    }
    #[allow(dead_code)]
    pub async fn replace(&self, profiles: Profiles) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::Replace {
                profiles,
                expected: None,
                by: Default::default(),
                reply,
            },
            None,
        )
        .await
    }

    pub async fn add(
        &self,
        request: NewProfileRequest,
        initial_file: Option<String>,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::Add {
                request,
                initial_file,
                reply,
            },
            None,
        )
        .await
    }

    pub async fn delete(&self, uid: ProfileId) -> Result<CommitReport, ProfilesError> {
        self.call(|reply| ProfilesActorMessage::Delete { uid, reply }, None)
            .await
    }

    pub async fn reorder(&self, op: ReorderOp) -> Result<CommitReport, ProfilesError> {
        self.call(|reply| ProfilesActorMessage::Reorder { op, reply }, None)
            .await
    }

    /// Replace folders and display order using the same actor transaction as reorder.
    pub async fn set_layout(&self, layout: ProfileLayout) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::SetLayout { layout, reply },
            None,
        )
        .await
    }

    /// Create a folder around the given Config members in one transaction.
    pub async fn create_folder(
        &self,
        name: String,
        members: Vec<ProfileId>,
    ) -> Result<(CommitReport, FolderId), ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::CreateFolder {
                name,
                members,
                reply,
            },
            None,
        )
        .await
    }

    pub async fn set_proxy_group_layout(
        &self,
        profile: ProfileId,
        layout: ProxyGroupLayout,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::SetProxyGroupLayout {
                profile,
                layout,
                reply,
            },
            None,
        )
        .await
    }

    pub async fn create_proxy_group_folder(
        &self,
        profile: ProfileId,
        name: String,
        members: Vec<String>,
    ) -> Result<(CommitReport, FolderId), ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::CreateProxyGroupFolder {
                profile,
                name,
                members,
                reply,
            },
            None,
        )
        .await
    }

    pub async fn patch_metadata(
        &self,
        uid: ProfileId,
        patch: ProfileMetadataPatch,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::PatchMetadata { uid, patch, reply },
            None,
        )
        .await
    }

    pub async fn patch_remote_options(
        &self,
        uid: ProfileId,
        patch: RemoteProfileOptionsPatch,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::PatchRemoteOptions { uid, patch, reply },
            None,
        )
        .await
    }

    pub async fn refresh(
        &self,
        uid: ProfileId,
        patch: Option<RemoteProfileOptionsPatch>,
    ) -> Result<CommitReport, ProfilesError> {
        self.profile_sync_key(&uid)?;
        self.inner.jobs.sync(uid, patch).await
    }

    /// Releases scheduled refreshes, external-file watchers and journal
    /// recovery after core startup reconciliation has completed.
    pub async fn start_producers(&self) -> Result<(), ProfilesError> {
        self.call(|reply| ProfilesActorMessage::StartProducers { reply }, None)
            .await
    }

    /// Downloads a profile URL and suggests how to import it. Nothing is
    /// written, so this does not go through the actor.
    // The desktop IPC is introduced with the generated frontend contract.
    #[allow(dead_code)]
    pub async fn probe(
        &self,
        url: url::Url,
        option: RemoteProfileOptions,
    ) -> Result<ProfileUrlProbe, ProfilesError> {
        let fetched = self
            .inner
            .fetcher
            .fetch(&url, &option)
            .await
            .map_err(|error| match error.downcast::<SubscriptionFetchError>() {
                Ok(source) => ProfilesError::FetchSubscription {
                    url: url.clone(),
                    source,
                },
                Err(error) => ProfilesError::ImportFailed {
                    message: error.to_string(),
                },
            })?;
        Ok(profile_import::probe_fetched(url, option, fetched))
    }

    /// Fetch-before-commit remote import. No durable placeholder is written until
    /// download + validation succeed and the caller is still awaiting the result.
    #[cfg(any(test, feature = "test-support"))]
    pub async fn import(
        &self,
        url: url::Url,
        metadata: ProfileMetadata,
        option: RemoteProfileOptions,
        update_interval_explicit: bool,
    ) -> Result<CommitReport, ProfilesError> {
        self.import_into_folder(url, metadata, option, update_interval_explicit, None)
            .await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn import_into_folder(
        &self,
        url: url::Url,
        metadata: ProfileMetadata,
        option: RemoteProfileOptions,
        update_interval_explicit: bool,
        folder: Option<FolderId>,
    ) -> Result<CommitReport, ProfilesError> {
        self.import_with_transform(
            url,
            None,
            metadata,
            option,
            update_interval_explicit,
            folder,
        )
        .await
    }

    /// The ref import command carries the confirmed kind through the single source actor.
    pub async fn import_with_transform(
        &self,
        url: url::Url,
        transform: Option<TransformKind>,
        metadata: ProfileMetadata,
        option: RemoteProfileOptions,
        update_interval_explicit: bool,
        folder: Option<FolderId>,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::ImportRemote {
                url,
                transform,
                metadata,
                option,
                update_interval_explicit,
                folder,
                reply,
            },
            None,
        )
        .await
    }

    pub async fn replace_definition(
        &self,
        uid: ProfileId,
        definition: ProfileDefinition,
    ) -> Result<CommitReport, ProfilesError> {
        self.call(
            |reply| ProfilesActorMessage::ReplaceDefinition {
                uid,
                definition,
                reply,
            },
            None,
        )
        .await
    }

    async fn call<F, T>(&self, make: F, timeout: Option<Duration>) -> Result<T, ProfilesError>
    where
        F: FnOnce(RpcReplyPort<Result<T, ProfilesError>>) -> ProfilesActorMessage,
        T: Send + 'static,
    {
        match self.inner.actor_ref.call(make, timeout).await {
            Ok(CallResult::Success(result)) => result,
            Ok(CallResult::SenderError) => Err(ProfilesError::Rpc("reply dropped".into())),
            Ok(CallResult::Timeout) => Err(ProfilesError::Rpc("call timed out".into())),
            Err(e) => Err(ProfilesError::Rpc(e.to_string())),
        }
    }
}

impl Drop for ProfilesClientInner {
    fn drop(&mut self) {
        self.actor_ref.stop(None);
    }
}

pub use super::jobs::{DEFAULT_HISTORY_LIMIT, ProfileSyncStatus};

impl ProfilesClient {
    pub(super) fn jobs_client(&self) -> &chimera_jobs::JobsClient {
        &self.inner.jobs.client
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn jobs(&self) -> chimera_jobs::JobsClient {
        self.jobs_client().clone()
    }
}
