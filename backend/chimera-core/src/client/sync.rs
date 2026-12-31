//! Configuration sync as the facade exposes it.
//!
//! The owner lives in [`crate::sync`]; this module supplies the production
//! adapters that read and write through the existing configuration owners and
//! the files the resolver names, and the facade methods RPC calls.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::state::Version;
use chimera_config::{
    application::ChimeraAppConfig, clash::config::ClashConfig, sync::PortableDocument,
};
use chimera_paths::{LogicalPath, PathResolver};
use chimera_runtime_values::{
    configuration::BackgroundChangeOrigin,
    sync::{SyncConflict, SyncConnectionReport, SyncDevice, SyncResolution, SyncStatus},
};
use snafu::{ResultExt as _, Snafu};

use crate::{
    client::{
        application::ApplicationClient, clash_config::ClashConfigClient, profiles::ProfilesClient,
    },
    state::{application::ApplicationSnapshot, mutation::ports::Attribution},
    sync::{
        self, SyncFailure,
        client::SyncClient,
        engine::CycleReport,
        ports::{
            ApplyError, ApplyOutcome, CommittedDocument, CommittedProfiles, PortableStatePort,
            SnapshotSummary, SyncFilePort, SyncPorts, SyncSnapshotPort, SyncStatusSink,
        },
        settings::{FileSyncSettingsStore, SyncSettingsStore},
        state::{RedbSyncStateStore, SyncStateStore},
    },
};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(context(false))]
    Unavailable { source: SyncFailure },
    #[snafu(display("failed to start the sync owner"))]
    Start { source: sync::client::Error },
    #[snafu(display("failed to read the sync status"))]
    Status { source: sync::client::Error },
    #[snafu(display("failed to read the sync settings"))]
    Settings { source: sync::client::Error },
    #[snafu(display("failed to read the open conflicts"))]
    Conflicts { source: sync::client::Error },
}

/// The adapters a shell injects to enable sync.
pub struct SyncAdapters {
    pub remote: Arc<dyn chimera_contracts::sync::RemoteStoreFactory>,
    pub secrets: Arc<dyn chimera_contracts::sync::SecretStore>,
}

/// Publishes status to whoever subscribes, such as the RPC event bridge.
#[derive(Clone)]
pub struct SyncStatusHub {
    activity: Option<super::activity::ActivityReporter>,
    sender: tokio::sync::watch::Sender<SyncStatus>,
}

impl Default for SyncStatusHub {
    fn default() -> Self {
        let (sender, _) = tokio::sync::watch::channel(SyncStatus::default());
        Self {
            sender,
            activity: None,
        }
    }
}

impl SyncStatusHub {
    pub(super) fn observed(activity: super::activity::ActivityReporter) -> Self {
        Self {
            activity: Some(activity),
            ..Self::default()
        }
    }
    #[must_use]
    pub fn subscribe(&self) -> tokio::sync::watch::Receiver<SyncStatus> {
        self.sender.subscribe()
    }

    #[must_use]
    pub fn current(&self) -> SyncStatus {
        self.sender.borrow().clone()
    }
}

impl SyncStatusSink for SyncStatusHub {
    fn started(&self, origin: chimera_runtime_values::activity::Origin) {
        if let Some(activity) = &self.activity {
            activity.cycle(super::activity::Cycle::Started(origin))
        }
    }
    fn progress(&self, status: &SyncStatus) {
        if let Some(activity) = &self.activity {
            activity.sync_progress(status)
        }
    }
    fn finished(&self, failed: bool, conflicts: u32) {
        if let Some(activity) = &self.activity {
            activity.cycle(super::activity::Cycle::Finished { failed, conflicts })
        }
    }
    fn publish(&self, status: &SyncStatus) {
        self.sender.send_replace(status.clone());
    }
}

/// Reads and writes the three documents through their owners.
pub struct OwnerStatePort {
    pub(crate) application: ApplicationClient,
    pub(crate) clash: ClashConfigClient,
    pub(crate) profiles: ProfilesClient,
    pub(crate) paths: PathResolver,
}

#[async_trait::async_trait]
impl PortableStatePort for OwnerStatePort {
    fn content_lock(&self) -> Option<crate::state::mutation::ProfileContentLock> {
        Some(self.profiles.sync_content_lock())
    }

    async fn application(&self) -> Result<CommittedDocument<ChimeraAppConfig>, ApplyError> {
        let snapshot: ApplicationSnapshot = self.application.snapshot();
        Ok(CommittedDocument {
            state: snapshot.state,
            version: Version::new(snapshot.version),
        })
    }

    async fn clash(&self) -> Result<CommittedDocument<ClashConfig>, ApplyError> {
        let snapshot = self.clash.snapshot();
        Ok(CommittedDocument {
            state: snapshot.state,
            version: Version::new(snapshot.version),
        })
    }

    /// Reads the catalog, its version and its portable files under the content
    /// read guard, so a file promoted by an in-flight write cannot be paired
    /// with the catalog that preceded it.
    async fn profiles(&self) -> Result<CommittedProfiles, ApplyError> {
        let reader = self.profiles.content_reader();
        let paths = self.paths.clone();
        let capture = reader
            .committed(move |versioned| async move {
                let state = versioned.state.clone();
                let version = versioned.version;
                let document =
                    std::fs::read(paths.profiles_path().as_std_path()).unwrap_or_default();
                let mut files = std::collections::BTreeMap::new();
                for file in chimera_config::sync::portable_profile_files(&state) {
                    let path = paths.app_profiles_dir().join(&file);
                    if let Ok(bytes) = std::fs::read(path.as_std_path()) {
                        files.insert(file, bytes);
                    }
                }
                (state, version, files, document)
            })
            .await
            .map_err(|error| ApplyError::Rejected {
                item: "app/profiles".into(),
                reason: error.to_string(),
            })?;
        let (state, version, files, document) = capture;
        Ok(CommittedProfiles {
            state,
            version,
            files,
            document,
        })
    }

    async fn apply_application(
        &self,
        expected: Version,
        merged: &PortableDocument,
    ) -> Result<ApplyOutcome, ApplyError> {
        let current = self.application.snapshot();
        if current.version != *expected.as_ref() {
            return Ok(ApplyOutcome::VersionConflict);
        }
        let next =
            chimera_config::sync::apply_application(&current.state, merged).map_err(|error| {
                ApplyError::Rejected {
                    item: "app/application".to_owned(),
                    reason: error.to_string(),
                }
            })?;
        // The owner reports how the change ended, in its own order.
        let by = Attribution::from(BackgroundChangeOrigin::SyncApplication);
        Ok(
            match self.application.replace_for(next, expected, by).await {
                Ok(_) => ApplyOutcome::Committed { deferred: false },
                Err(error) => outcome_from_owner(&error),
            },
        )
    }

    async fn apply_clash(
        &self,
        expected: Version,
        merged: &PortableDocument,
    ) -> Result<ApplyOutcome, ApplyError> {
        let current = self.clash.snapshot();
        if current.version != *expected.as_ref() {
            return Ok(ApplyOutcome::VersionConflict);
        }
        let next = chimera_config::sync::apply_clash(&current.state, merged).map_err(|error| {
            ApplyError::Rejected {
                item: "app/clash".to_owned(),
                reason: error.to_string(),
            }
        })?;
        // The owner reports how the change ended, in its own order.
        let by = Attribution::from(BackgroundChangeOrigin::SyncClash);
        Ok(match self.clash.replace_for(next, expected, by).await {
            Ok(_) => ApplyOutcome::Committed { deferred: false },
            Err(error) => outcome_from_owner(&error),
        })
    }

    async fn apply_profiles(
        &self,
        expected: Version,
        merged: &PortableDocument,
    ) -> Result<ApplyOutcome, ApplyError> {
        if self.profiles.version() != expected {
            return Ok(ApplyOutcome::VersionConflict);
        }
        let current = self.profiles.snapshot();
        let next = chimera_config::sync::apply_profiles(&current, merged).map_err(|error| {
            ApplyError::Rejected {
                item: "app/profiles".to_owned(),
                reason: error.to_string(),
            }
        })?;
        // The owner reports how the change ended, in its own order.
        let by = Attribution::from(BackgroundChangeOrigin::SyncProfiles);
        Ok(match self.profiles.replace_for(next, expected, by).await {
            Ok(report) => {
                // A committed catalog whose runtime application is deferred still
                // saved the source, so the baseline may advance; the deferral is
                // reported as a degradation, not as a failed commit.
                let deferred = report.runtime_degradations.iter().any(|degradation| {
                    matches!(
                        degradation.reason,
                        chimera_contracts::runtime::DegradationReason::RuntimeDeferred { .. }
                    )
                });
                ApplyOutcome::Committed { deferred }
            }
            Err(error) => outcome_from_profiles(&error),
        })
    }

    async fn active_profile(&self) -> Option<String> {
        self.profiles
            .snapshot()
            .current
            .as_ref()
            .map(|id| id.0.clone())
    }
}

/// Reads and writes profile files and tray icons at the resolver's paths.
pub struct ResolverFilePort {
    paths: PathResolver,
}

impl ResolverFilePort {
    #[must_use]
    pub fn new(paths: PathResolver) -> Self {
        Self { paths }
    }

    fn physical(&self, logical: &LogicalPath) -> Result<PathBuf, ApplyError> {
        let mut segments = logical.segments();
        let root = match segments.next() {
            Some("profiles") => self.paths.app_profiles_dir(),
            Some("icons") => self.paths.app_config_dir().join("icons"),
            _ => {
                return Err(ApplyError::File {
                    path: logical.to_string(),
                    reason: "not a file item".to_owned(),
                });
            }
        };
        let mut path = root.into_std_path_buf();
        for segment in segments {
            path.push(segment);
        }
        Ok(path)
    }
}

impl SyncFilePort for ResolverFilePort {
    fn read_text(&self, logical: &LogicalPath) -> Result<Option<Vec<u8>>, ApplyError> {
        read_bytes(&self.physical(logical)?)
    }

    fn write_text(&self, logical: &LogicalPath, bytes: &[u8]) -> Result<(), ApplyError> {
        write_bytes(&self.physical(logical)?, bytes)
    }

    fn remove_text(&self, logical: &LogicalPath) -> Result<(), ApplyError> {
        remove_file(&self.physical(logical)?)
    }

    fn read_binary(&self, logical: &LogicalPath) -> Result<Option<Vec<u8>>, ApplyError> {
        read_bytes(&self.physical(logical)?)
    }

    fn write_binary(&self, logical: &LogicalPath, bytes: &[u8]) -> Result<(), ApplyError> {
        write_bytes(&self.physical(logical)?, bytes)
    }

    fn remove_binary(&self, logical: &LogicalPath) -> Result<(), ApplyError> {
        remove_file(&self.physical(logical)?)
    }

    fn read_document(&self, logical: &LogicalPath) -> Result<Option<Vec<u8>>, ApplyError> {
        let path = match logical.as_str() {
            "app/application" => self.paths.application_config_path(),
            "app/clash" => self.paths.clash_config_path(),
            "app/profiles" => self.paths.profiles_path(),
            other => {
                return Err(ApplyError::File {
                    path: other.to_owned(),
                    reason: "not a configuration document".to_owned(),
                });
            }
        };
        read_bytes(path.as_std_path())
    }
}

/// A committed-versus-aborted outcome from an application or Clash owner.
fn outcome_from_config(error: &crate::state::config_error::ConfigError) -> ApplyOutcome {
    use crate::state::config_error::ConfigError;
    match error {
        ConfigError::VersionConflict { .. } => ApplyOutcome::VersionConflict,
        ConfigError::Commit { source, .. } => outcome_from_aborted(source),
        other => ApplyOutcome::Unavailable {
            reason: other.to_string(),
        },
    }
}

fn outcome_from_owner(error: &anyhow::Error) -> ApplyOutcome {
    if let Some(error) = error.downcast_ref::<crate::state::config_error::ConfigError>() {
        return outcome_from_config(error);
    }

    use chimera_contracts::runtime_error::RuntimeError;
    if error.is::<VersionConflict>() {
        return ApplyOutcome::VersionConflict;
    }
    let cause = error
        .downcast_ref::<Arc<RuntimeError>>()
        .map(Arc::as_ref)
        .or_else(|| error.downcast_ref::<RuntimeError>());
    if matches!(cause, Some(RuntimeError::CoreRejectedConfig { .. })) {
        ApplyOutcome::Refused {
            reason: error.to_string(),
        }
    } else {
        ApplyOutcome::Unavailable {
            reason: error.to_string(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("configuration changed during sync")]
pub(crate) struct VersionConflict;

/// A committed-versus-aborted outcome from the profiles owner.
fn outcome_from_profiles(error: &crate::state::profiles::ProfilesError) -> ApplyOutcome {
    use crate::state::profiles::ProfilesError;
    match error {
        ProfilesError::VersionConflict { .. } => ApplyOutcome::VersionConflict,
        ProfilesError::Commit { source, .. } => outcome_from_aborted(source),
        other => ApplyOutcome::Unavailable {
            reason: other.to_string(),
        },
    }
}

/// A source that refused a candidate is not retried unchanged; one that could
/// not be checked is transient.
fn outcome_from_aborted(aborted: &chimera_runtime_values::mutation::CommitAborted) -> ApplyOutcome {
    use chimera_runtime_values::mutation::CommitAborted;
    match aborted {
        CommitAborted::RuntimeRefused { .. } => ApplyOutcome::Refused {
            reason: aborted.to_string(),
        },
        CommitAborted::RuntimeFailed { .. }
        | CommitAborted::WriteConfig { .. }
        | CommitAborted::RecoverAfterWriteFailure { .. } => ApplyOutcome::Unavailable {
            reason: aborted.to_string(),
        },
    }
}

fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>, ApplyError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ApplyError::File {
            path: path.display().to_string(),
            reason: error.to_string(),
        }),
    }
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), ApplyError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| ApplyError::File {
            path: path.display().to_string(),
            reason: error.to_string(),
        })?;
    }
    std::fs::write(path, bytes).map_err(|error| ApplyError::File {
        path: path.display().to_string(),
        reason: error.to_string(),
    })
}

fn remove_file(path: &Path) -> Result<(), ApplyError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ApplyError::File {
            path: path.display().to_string(),
            reason: error.to_string(),
        }),
    }
}

/// Pre-image snapshots under `<data>/sync/snapshots/<id>/`.
pub struct FsSnapshotPort {
    root: PathBuf,
    paths: PathResolver,
}

impl FsSnapshotPort {
    #[must_use]
    pub fn new(paths: PathResolver) -> Self {
        Self {
            root: paths
                .app_data_dir()
                .join("sync/snapshots")
                .into_std_path_buf(),
            paths,
        }
    }

    fn directory(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    fn physical(&self, logical: &LogicalPath) -> Option<PathBuf> {
        match logical.as_str() {
            "app/application" => Some(self.paths.application_config_path().into_std_path_buf()),
            "app/clash" => Some(self.paths.clash_config_path().into_std_path_buf()),
            "app/profiles" => Some(self.paths.profiles_path().into_std_path_buf()),
            _ => ResolverFilePort::new(self.paths.clone())
                .physical(logical)
                .ok(),
        }
    }
}

#[async_trait::async_trait]
impl SyncSnapshotPort for FsSnapshotPort {
    fn capture(
        &self,
        pre_images: &std::collections::BTreeMap<LogicalPath, Vec<u8>>,
    ) -> Result<String, ApplyError> {
        let id = format!(
            "cycle-{}",
            chimera_config::sync::ObjectId::of(&nanoid::nanoid!().into_bytes()).as_str()[..12]
                .to_owned()
        );
        let directory = self.directory(&id);
        std::fs::create_dir_all(&directory).map_err(|error| ApplyError::File {
            path: directory.display().to_string(),
            reason: error.to_string(),
        })?;
        let mut captured = Vec::new();
        for (logical, bytes) in pre_images {
            let name = logical.as_str().replace('/', "__");
            std::fs::write(directory.join(&name), bytes).map_err(|error| ApplyError::File {
                path: logical.to_string(),
                reason: error.to_string(),
            })?;
            captured.push(logical.as_str().to_owned());
        }
        let manifest = serde_json::json!({
            "id": id,
            "created_at": sync::clock::now_iso8601(),
            "items": captured,
        });
        std::fs::write(
            directory.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap_or_default(),
        )
        .map_err(|error| ApplyError::File {
            path: directory.display().to_string(),
            reason: error.to_string(),
        })?;
        Ok(id)
    }

    async fn restore(
        &self,
        snapshot_id: &str,
        owner: &dyn PortableStatePort,
    ) -> Result<(), ApplyError> {
        let invalid = || ApplyError::File {
            path: "sync snapshot".into(),
            reason: "invalid snapshot".into(),
        };
        if !snapshot_id
            .strip_prefix("cycle-")
            .is_some_and(|id| id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(invalid());
        }
        let directory = self.directory(snapshot_id);
        let read = |name: &str| {
            std::fs::read(directory.join(name)).map_err(|error| ApplyError::File {
                path: name.to_owned(),
                reason: error.to_string(),
            })
        };
        let manifest: SnapshotSummary =
            serde_json::from_slice(&read("manifest.json")?).map_err(|_| invalid())?;
        if manifest.id != snapshot_id {
            return Err(invalid());
        }
        let mut documents = Vec::new();
        let mut files = Vec::new();
        for logical in manifest.items {
            let path = self.physical(&logical).ok_or_else(invalid)?;
            let bytes = read(&logical.as_str().replace('/', "__"))?;
            // Pre-images contain device-specific fields. Only the portable
            // projection may change through this operation.
            let (version, document) = match logical.as_str() {
                "app/application" => (
                    owner.application().await?.version,
                    chimera_config::sync::project_application(
                        &serde_yaml_ng::from_slice(&bytes).map_err(|_| invalid())?,
                    ),
                ),
                "app/clash" => (
                    owner.clash().await?.version,
                    chimera_config::sync::project_clash(
                        &serde_yaml_ng::from_slice(&bytes).map_err(|_| invalid())?,
                    ),
                ),
                "app/profiles" => (
                    owner.profiles().await?.version,
                    chimera_config::sync::project_profiles(
                        &serde_yaml_ng::from_slice(&bytes).map_err(|_| invalid())?,
                    ),
                ),
                _ => {
                    files.push((path, bytes));
                    continue;
                }
            };
            documents.push((logical, version, document.map_err(|_| invalid())?));
        }
        {
            let _guard = match owner.content_lock() {
                Some(lock) => Some(lock.write().await),
                None => None,
            };
            for (path, bytes) in files {
                write_bytes(&path, &bytes)?;
            }
        }
        for (logical, version, document) in documents {
            let outcome = match logical.as_str() {
                "app/application" => owner.apply_application(version, &document).await?,
                "app/clash" => owner.apply_clash(version, &document).await?,
                "app/profiles" => owner.apply_profiles(version, &document).await?,
                _ => return Err(invalid()),
            };
            match outcome {
                ApplyOutcome::Committed { .. } => (),
                ApplyOutcome::VersionConflict => {
                    return Err(ApplyError::VersionConflict {
                        item: logical.to_string(),
                    });
                }
                ApplyOutcome::Refused { reason } | ApplyOutcome::Unavailable { reason } => {
                    return Err(ApplyError::Rejected {
                        item: logical.to_string(),
                        reason,
                    });
                }
            }
        }
        Ok(())
    }
}

/// Lists the snapshots under `<data>/sync/snapshots`.
pub fn list_snapshots(paths: &PathResolver) -> Vec<SnapshotSummary> {
    let root = paths.app_data_dir().join("sync/snapshots");
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut summaries: Vec<SnapshotSummary> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let manifest = std::fs::read(entry.path().join("manifest.json")).ok()?;
            let value: serde_json::Value = serde_json::from_slice(&manifest).ok()?;
            Some(SnapshotSummary {
                id: value["id"].as_str()?.to_owned(),
                created_at: value["created_at"].as_str()?.to_owned(),
                items: value["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|item| item.as_str().and_then(|v| LogicalPath::parse(v).ok()))
                    .collect(),
            })
        })
        .collect();
    summaries.sort_by(|left, right| right.created_at.cmp(&left.created_at));
    summaries
}

/// Builds the ports for one client from its owners and injected adapters.
/// How long the portable documents must be quiet before a change triggers a
/// cycle, so dragging a slider produces one sync rather than dozens.
const QUIET_PERIOD: std::time::Duration = std::time::Duration::from_secs(5);

pub(crate) struct SyncSetup<'a> {
    pub paths: &'a PathResolver,
    pub jobs: chimera_jobs::JobsClient,
    pub dirty: crate::sync::SyncDirty,
    pub application: ApplicationClient,
    pub clash: ClashConfigClient,
    pub profiles: ProfilesClient,
    pub adapters: Option<SyncAdapters>,
    pub hub: Arc<SyncStatusHub>,
    pub shutdown: tokio_util::sync::CancellationToken,
}

impl SyncSetup<'_> {
    pub(crate) async fn spawn(
        self,
        tasks: &tokio_util::task::TaskTracker,
    ) -> Result<SyncClient, Error> {
        let SyncSetup {
            paths,
            jobs,
            dirty,
            application,
            clash,
            profiles,
            adapters,
            hub,
            shutdown,
        } = self;
        let settings_path = paths.app_config_dir().join("local/sync.yaml");
        let settings_store: Arc<dyn SyncSettingsStore> = Arc::new(FileSyncSettingsStore::new(
            settings_path.into_std_path_buf(),
        ));
        let initial = settings_store.load().unwrap_or_else(|error| {
            tracing::warn!("sync settings are unreadable; sync stays disabled: {error}");
            chimera_contracts::sync::SyncSettings::default()
        });
        let state_path = paths.app_data_dir().join("sync/state.redb");
        let state_store: Arc<dyn SyncStateStore> =
            match RedbSyncStateStore::open(&state_path.into_std_path_buf()) {
                Ok(store) => Arc::new(store),
                Err(error) => {
                    tracing::warn!("sync state is unreadable; cycles are unavailable: {error}");
                    Arc::new(UnavailableStateStore)
                }
            };
        let (settings_tx, settings_rx) = tokio::sync::watch::channel(initial.clone());
        let initial_settings = initial.clone();
        let settings_watch = settings_rx.clone();
        let (remote, secrets): (
            Option<Arc<dyn chimera_contracts::sync::RemoteStoreFactory>>,
            Arc<dyn chimera_contracts::sync::SecretStore>,
        ) = match adapters {
            Some(adapters) => (Some(adapters.remote), adapters.secrets),
            None => (
                None,
                Arc::new(MissingSecrets) as Arc<dyn chimera_contracts::sync::SecretStore>,
            ),
        };
        let ports = SyncPorts {
            state: state_store,
            settings: settings_store,
            secrets,
            remote: remote.clone().unwrap_or_else(|| {
                Arc::new(NoRemoteFactory) as Arc<dyn chimera_contracts::sync::RemoteStoreFactory>
            }),
            portable: Arc::new(OwnerStatePort {
                application,
                clash,
                profiles,
                paths: paths.clone(),
            }),
            files: Arc::new(ResolverFilePort::new(paths.clone())),
            snapshots: Arc::new(FsSnapshotPort::new(paths.clone())),
            status: hub,
            paths: paths.clone(),
            shutdown: shutdown.clone(),
        };
        let client = SyncClient::spawn(
            ports,
            initial.clone(),
            remote,
            settings_tx,
            shutdown.clone(),
            tasks,
        )
        .await
        .context(StartSnafu)?;
        // A burst of local edits produces one cycle: wait for quiet, then run.
        {
            let (dirty, sync_client, mut settings, token) = (
                dirty.clone(),
                client.clone(),
                settings_watch,
                shutdown.clone(),
            );
            tasks.spawn(async move {
                let mut rx = dirty.subscribe();
                loop {
                    tokio::select! {
                        () = token.cancelled() => break,
                        event = rx.recv() => {
                            if matches!(event,Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                                break;
                            }
                            // Coalesce: keep resetting the quiet window while
                            // hints keep arriving.
                            loop {
                                tokio::select! {
                                    () = token.cancelled() => return,
                                    () = tokio::time::sleep(QUIET_PERIOD) => break,
                                    event = rx.recv() => {
                                        if matches!(event,Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                                            return;
                                        }
                                    }
                                }
                            }
                            let current = settings.borrow_and_update().clone();
                            if current.enabled
                                && current.sync_on_change
                                && let Err(failure) = sync_client.sync_scheduled().await
                            {
                                tracing::debug!("a change-triggered sync did not run: {failure}");
                            }
                        }
                    }
                }
            });
        }
        // The interval cycle is a job, so its run history and logs appear in
        // the existing jobs UI and a scheduled cycle never overlaps a manual
        // one. The facade owns registration; the actor only publishes the
        // committed settings it must follow.
        let jobs = sync::SyncJobs::new(jobs.clone());
        let (registered, mut changes, sync_client, token) =
            (jobs.clone(), settings_rx, client.clone(), shutdown.clone());
        let initial_jobs = jobs.clone();
        let initial_settings = initial_settings.clone();
        let initial_client = client.clone();
        tasks.spawn(async move {
            if let Err(error) = initial_jobs.reconcile(&initial_settings, initial_client).await {
                tracing::warn!("the sync schedule could not be registered: {error}");
            }
            loop {
                tokio::select! {
                    () = token.cancelled() => break,
                    changed = changes.changed() => {
                        if changed.is_err() {
                            break;
                        }
                        let settings = changes.borrow_and_update().clone();
                        if let Err(error) = registered.reconcile(&settings, sync_client.clone()).await {
                            tracing::warn!("the sync schedule could not be updated: {error}");
                        }
                    }
                }
            }
        });
        Ok(client)
    }
}

struct UnavailableStateStore;

impl SyncStateStore for UnavailableStateStore {
    fn load(&self) -> Result<sync::state::LoadedState, sync::state::StateError> {
        Err(sync::state::StateError::Unavailable)
    }

    fn save_baseline(
        &self,
        _meta: &sync::state::SyncMeta,
        _baseline: &BTreeMap<LogicalPath, sync::state::BaselineItem>,
        _documents: &BTreeMap<LogicalPath, PortableDocument>,
    ) -> Result<(), sync::state::StateError> {
        Err(sync::state::StateError::Unavailable)
    }

    fn save_conflicts(&self, _conflicts: &[SyncConflict]) -> Result<(), sync::state::StateError> {
        Err(sync::state::StateError::Unavailable)
    }

    fn save_blocked(
        &self,
        _blocked: &[sync::state::BlockedRecord],
    ) -> Result<(), sync::state::StateError> {
        Err(sync::state::StateError::Unavailable)
    }
}

struct MissingSecrets;

impl chimera_contracts::sync::SecretStore for MissingSecrets {
    fn load(
        &self,
    ) -> Result<
        Option<chimera_contracts::sync::ProviderSecrets>,
        chimera_contracts::sync::SecretStoreError,
    > {
        Ok(None)
    }

    fn save(
        &self,
        _secrets: &chimera_contracts::sync::ProviderSecrets,
    ) -> Result<(), chimera_contracts::sync::SecretStoreError> {
        Err(chimera_contracts::sync::SecretStoreError::Io {
            reason: "this shell has no sync credential store".to_owned(),
        })
    }

    fn clear(&self) -> Result<(), chimera_contracts::sync::SecretStoreError> {
        Ok(())
    }
}

struct NoRemoteFactory;

impl chimera_contracts::sync::RemoteStoreFactory for NoRemoteFactory {
    fn kinds(&self) -> Vec<chimera_contracts::sync::ProviderKind> {
        Vec::new()
    }

    fn open(
        &self,
        _config: &chimera_contracts::sync::ProviderConfig,
        _secrets: &chimera_contracts::sync::ProviderSecrets,
    ) -> Result<Arc<dyn chimera_contracts::sync::RemoteStore>, chimera_contracts::sync::RemoteError>
    {
        Err(chimera_contracts::sync::RemoteError::Unsupported {
            operation: "configuration sync in this shell",
        })
    }
}

/// Facade operations; each is a thin call to the typed client.
impl super::ChimeraClient {
    fn sync(&self) -> &SyncClient {
        &self.inner.sync
    }

    /// The current full sync status.
    ///
    /// # Errors
    ///
    /// [`Error::Status`] when the owner stopped.
    pub async fn sync_status(&self) -> Result<SyncStatus, Error> {
        self.sync().status().await.context(StatusSnafu)
    }

    /// A receiver that publishes every new status, for the RPC event bridge.
    #[must_use]
    pub fn subscribe_sync_status(&self) -> tokio::sync::watch::Receiver<SyncStatus> {
        self.inner.sync_status.subscribe()
    }

    /// Settings, whether credentials exist, and the compiled provider kinds.
    ///
    /// # Errors
    ///
    /// [`Error::Settings`] when the owner stopped.
    pub async fn sync_settings(&self) -> Result<sync::SettingsReply, Error> {
        self.sync().settings().await.context(SettingsSnafu)
    }

    /// Open conflicts with both values.
    ///
    /// # Errors
    ///
    /// [`Error::Conflicts`] when the owner stopped.
    pub async fn list_sync_conflicts(&self) -> Result<Vec<SyncConflict>, Error> {
        self.sync().conflicts().await.context(ConflictsSnafu)
    }

    pub fn list_sync_snapshots(&self) -> Vec<SnapshotSummary> {
        list_snapshots(&self.inner.paths)
    }

    pub async fn list_sync_devices(&self) -> Result<Vec<SyncDevice>, SyncFailure> {
        self.sync().devices().await
    }

    pub async fn test_sync_connection(
        &self,
        settings: chimera_contracts::sync::SyncSettings,
        secrets: Option<chimera_contracts::sync::ProviderSecrets>,
    ) -> Result<SyncConnectionReport, SyncFailure> {
        self.sync().test_connection(settings, secrets).await
    }

    pub async fn configure_sync(
        &self,
        settings: chimera_contracts::sync::SyncSettings,
        secrets: Option<chimera_contracts::sync::ProviderSecrets>,
    ) -> Result<(), SyncFailure> {
        self.sync().configure(settings, secrets).await
    }

    pub async fn enable_sync(&self) -> Result<CycleReport, SyncFailure> {
        self.sync().enable().await
    }

    pub async fn disable_sync(&self) -> Result<(), SyncFailure> {
        self.sync().disable().await
    }

    pub async fn sync_now(&self) -> Result<CycleReport, SyncFailure> {
        self.sync().sync_now().await
    }

    pub async fn resolve_sync_conflicts(
        &self,
        resolutions: Vec<SyncResolution>,
    ) -> Result<CycleReport, SyncFailure> {
        self.sync().resolve_conflicts(resolutions).await
    }

    pub async fn restore_sync_snapshot(&self, snapshot_id: String) -> Result<(), SyncFailure> {
        self.sync().restore_snapshot(snapshot_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sync_boundary_restores_the_document_the_owner_reads() {
        let dir = tempfile::tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            dir.path().join("config").try_into().unwrap(),
            dir.path().join("data").try_into().unwrap(),
        );
        let snapshots = FsSnapshotPort::new(paths.clone());
        let logical = LogicalPath::parse("app/clash").unwrap();
        assert_eq!(
            snapshots.physical(&logical).unwrap(),
            paths.clash_config_path().as_std_path()
        );
    }

    #[test]
    fn unavailable_storage_never_claims_a_saved_baseline() {
        assert!(UnavailableStateStore.load().is_err());
        assert!(UnavailableStateStore.save_conflicts(&[]).is_err());
    }
}
