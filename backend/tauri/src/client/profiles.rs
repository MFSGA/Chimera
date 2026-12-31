#[cfg(test)]
use crate::state::{
    mutation::MutationCoordinator,
    profiles::{
        CommitReport, ProfilesActorMessage, ProfilesError, ReorderOp,
        ports::{ProfileFsPort, ProfileMaterializationPort, SubscriptionFetcher},
    },
};
#[cfg(test)]
use camino::Utf8PathBuf;
#[cfg(test)]
use chimera_config::profile::*;
pub use chimera_core::client::profiles::ProfilesClient;
#[cfg(test)]
use std::{sync::Arc, time::Duration};
#[cfg(test)]
pub(super) async fn test_client_new(
    mutations: MutationCoordinator,
    profiles_path: Utf8PathBuf,
    fs: Arc<dyn ProfileFsPort>,
    fetcher: Arc<dyn SubscriptionFetcher>,
    materialization: Arc<dyn ProfileMaterializationPort>,
) -> anyhow::Result<ProfilesClient> {
    let shutdown = tokio_util::sync::CancellationToken::new();
    let tasks = tokio_util::task::TaskTracker::new();
    let jobs = crate::client::jobs::test_client_with_owner(shutdown.clone(), &tasks).await;
    let mut client = ProfilesClient::new_with_jobs(
        Arc::new(mutations),
        profiles_path,
        jobs,
        fs,
        fetcher,
        materialization,
        shutdown.clone(),
        &tasks,
    )
    .await?;
    client.attach_test_owner(shutdown, tasks);
    Ok(client)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::profiles::{RefreshAttemptToken, RefreshOrigin, RefreshOutcome};
    use crate::{
        service::profile_file::{ProfileFileService, SelfProxyPortSource},
        state::profiles::ports::{
            CleanupOutcome, FetchedSubscription, MaterializationReconcileReport, MockProfileFsPort,
            MockProfileMaterializationPort, MockSubscriptionFetcher, PreparedCleanup,
            PreparedMaterialization, ProfileDegradationCode, ProfileDegradationPhase,
            ProfileFsPort, ProfileMaterializationPort,
        },
        utils::path::PathResolver,
    };
    use chimera_config::profile::RemoteSyncInterval;
    use chimera_config::profile::{
        ConfigDefinition, ExternalMode, ExternalProfilePath, FileConfig, FolderId, LocalBinding,
        ManagedProfilePath, MaterializedFile, OverlayTransform, ProfileDefinition, ProfileId,
        ProfileLayout, ProfileMetadata, ProfileSource, Profiles, RemoteProfileOptions,
        ScriptRuntime, ScriptTransform, SubscriptionInfo, TransformDefinition,
    };
    use chimera_contracts::profiles::error::SubscriptionFetchError;
    use chimera_core::client::configuration::{
        ConvergenceHealth, SourceOrigin, SourceOutcome, SourceStatus,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    use struct_patch::Patch as _;
    use tempfile::{TempDir, tempdir};
    use tokio_util::{sync::CancellationToken, task::TaskTracker};

    struct NoProxyPort;

    impl SelfProxyPortSource for NoProxyPort {
        fn mixed_port(&self) -> Option<u16> {
            None
        }
    }

    fn test_materialization_port() -> Arc<dyn ProfileMaterializationPort> {
        counted_materialization_port(Arc::new(std::sync::atomic::AtomicUsize::new(0)))
    }

    fn counted_materialization_port(
        calls: Arc<std::sync::atomic::AtomicUsize>,
    ) -> Arc<dyn ProfileMaterializationPort> {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization.expect_reconcile().returning(move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(MaterializationReconcileReport::default())
        });
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("file".into())));
        materialization.expect_promote().returning(|_| Ok(()));
        materialization.expect_complete().returning(|_| Ok(()));
        materialization.expect_compensate().returning(|_| Ok(()));
        materialization
            .expect_prepare_cleanup()
            .returning(|_, _| Ok(PreparedCleanup::new("cleanup".into())));
        materialization
            .expect_activate_cleanup()
            .returning(|_| Ok(()));
        materialization
            .expect_cancel_cleanup()
            .returning(|_| Ok(()));
        materialization
            .expect_retry_cleanup()
            .returning(|_, _| Ok(CleanupOutcome::Removed));
        Arc::new(materialization)
    }

    fn failing_state_promote_materialization_port() -> Arc<dyn ProfileMaterializationPort> {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("state".into())));
        materialization
            .expect_promote()
            .returning(|_| Err(anyhow::anyhow!("disk full")));
        materialization.expect_compensate().returning(|_| Ok(()));
        Arc::new(materialization)
    }

    fn failing_cleanup_materialization_port() -> Arc<dyn ProfileMaterializationPort> {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_cleanup()
            .returning(|_, _| Ok(PreparedCleanup::new("cleanup".into())));
        materialization
            .expect_activate_cleanup()
            .returning(|_| Ok(()));
        materialization
            .expect_retry_cleanup()
            .returning(|_, _| Err(anyhow::anyhow!("disk on fire")));
        Arc::new(materialization)
    }

    fn add_placeholder_request() -> NewProfileRequest {
        NewProfileRequest {
            metadata: file_config_item("placeholder").metadata,
            definition: file_config_item("placeholder").definition,
            folder: None,
        }
    }

    fn kind_switch_script_definition() -> ProfileDefinition {
        ProfileDefinition::Transform {
            transform: TransformDefinition::Script(ScriptTransform {
                options: Default::default(),
                source: ProfileSource::Local {
                    binding: LocalBinding::Managed {
                        materialized: MaterializedFile {
                            file: ManagedProfilePath::new("client-supplied.lua").unwrap(),
                            updated_at: Some(time::OffsetDateTime::UNIX_EPOCH),
                        },
                    },
                },
                runtime: ScriptRuntime::Lua,
            }),
        }
    }

    fn assert_no_materialization_artifact_files(config_dir: &std::path::Path) {
        let root = config_dir
            .join("profiles")
            .join(".profile-materialization-v1");
        if !root.exists() {
            return;
        }
        let mut leftovers = Vec::new();
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                let file_type = entry.file_type().unwrap();
                if file_type.is_dir() {
                    stack.push(path);
                } else {
                    leftovers.push(path);
                }
            }
        }
        assert!(
            leftovers.is_empty(),
            "successful materialization must not leave private artifacts: {leftovers:?}"
        );
    }

    pub(crate) fn temp_profiles_path(dir: &TempDir) -> Utf8PathBuf {
        Utf8PathBuf::from_path_buf(dir.path().join("profiles.yaml")).expect("utf-8 temp path")
    }

    pub(crate) async fn test_client_with(fs: MockProfileFsPort) -> (ProfilesClient, TempDir) {
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            std::sync::Arc::new(fs),
            std::sync::Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .expect("profiles client should spawn");
        (client, dir)
    }

    #[tokio::test]
    async fn fresh_store_starts_with_default_profiles() {
        let (client, _dir) = test_client_with(MockProfileFsPort::new()).await;
        let snapshot = client.snapshot();
        assert!(snapshot.current.is_none());
        assert!(snapshot.items.is_empty());
        assert_eq!(snapshot.valid.len(), 3);
    }

    #[tokio::test]
    async fn writes_keep_the_schema_stamp_and_reload() {
        let (client, dir) = test_client_with(MockProfileFsPort::new()).await;
        client
            .set_valid_fields(vec!["dns".to_string()])
            .await
            .expect("set_valid_fields should commit");

        let raw = std::fs::read_to_string(temp_profiles_path(&dir)).unwrap();
        let inspected = chimera_core::format::inspect(&raw).unwrap();
        assert_eq!(
            inspected.stamp().map(|stamp| stamp.schema_revision),
            Some(4),
            "{raw}"
        );
        let revision = inspected.into_payload().get("revision").cloned();
        assert_eq!(revision, Some(serde_yaml_ng::Value::from(1)), "{raw}");

        let reloaded = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .expect("a stamped profiles.yaml should load");
        assert_eq!(reloaded.snapshot().valid, vec!["dns".to_string()]);
    }

    #[tokio::test]
    async fn materialization_reconciles_before_client_startup_returns() {
        let dir = tempdir().unwrap();
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let _client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            counted_materialization_port(Arc::clone(&calls)),
        )
        .await
        .expect("profiles client should spawn");

        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    pub(crate) fn file_config_item(uid: &str) -> chimera_config::profile::ProfileItem {
        chimera_config::profile::ProfileItem {
            uid: ProfileId(uid.into()),
            metadata: ProfileMetadata {
                name: uid.to_uppercase(),
                desc: None,
                custom_name: true,
            },
            definition: ProfileDefinition::Config {
                config: ConfigDefinition::File(FileConfig {
                    source: ProfileSource::Local {
                        binding: LocalBinding::Managed {
                            materialized: MaterializedFile {
                                file: ManagedProfilePath::new(format!("{uid}.yaml")).unwrap(),
                                updated_at: None,
                            },
                        },
                    },
                    transforms: vec![],
                }),
            },
        }
    }

    pub(crate) fn overlay_item(uid: &str) -> chimera_config::profile::ProfileItem {
        chimera_config::profile::ProfileItem {
            uid: ProfileId(uid.into()),
            metadata: ProfileMetadata {
                name: uid.to_uppercase(),
                desc: None,
                custom_name: true,
            },
            definition: ProfileDefinition::Transform {
                transform: TransformDefinition::Overlay(OverlayTransform {
                    source: ProfileSource::Local {
                        binding: LocalBinding::Managed {
                            materialized: MaterializedFile {
                                file: ManagedProfilePath::new(format!("{uid}.yaml")).unwrap(),
                                updated_at: None,
                            },
                        },
                    },
                }),
            },
        }
    }

    pub(crate) fn seeded_profiles() -> Profiles {
        let mut profiles = Profiles::default();
        profiles.append_item(file_config_item("cfg1"));
        profiles.append_item(file_config_item("cfg2"));
        profiles.append_item(overlay_item("ovl1"));
        profiles
    }

    async fn seeded_client() -> (ProfilesClient, TempDir) {
        let (client, dir) = test_client_with(MockProfileFsPort::new()).await;
        client
            .replace(seeded_profiles())
            .await
            .expect("seed replace");
        (client, dir)
    }

    pub(crate) fn remote_config_item(uid: &str) -> chimera_config::profile::ProfileItem {
        chimera_config::profile::ProfileItem {
            uid: ProfileId(uid.into()),
            metadata: ProfileMetadata {
                name: uid.to_uppercase(),
                desc: None,
                custom_name: true,
            },
            definition: ProfileDefinition::Config {
                config: ConfigDefinition::File(FileConfig {
                    source: ProfileSource::Remote {
                        materialized: MaterializedFile {
                            file: ManagedProfilePath::new(format!("{uid}.yaml")).unwrap(),
                            updated_at: None,
                        },
                        url: url::Url::parse("https://example.com/sub").unwrap(),
                        option: RemoteProfileOptions::default(),
                        subscription: SubscriptionInfo::default(),
                    },
                    transforms: vec![],
                }),
            },
        }
    }

    fn external_item(
        uid: &str,
        mode: ExternalMode,
        target: ExternalProfilePath,
    ) -> chimera_config::profile::ProfileItem {
        chimera_config::profile::ProfileItem {
            uid: ProfileId(uid.into()),
            metadata: ProfileMetadata {
                name: uid.to_uppercase(),
                desc: None,
                custom_name: true,
            },
            definition: ProfileDefinition::Config {
                config: ConfigDefinition::File(FileConfig {
                    source: ProfileSource::Local {
                        binding: LocalBinding::External {
                            materialized: MaterializedFile {
                                file: ManagedProfilePath::new(format!("{uid}.yaml")).unwrap(),
                                updated_at: None,
                            },
                            target,
                            mode,
                        },
                    },
                    transforms: vec![],
                }),
            },
        }
    }

    fn external_path(path: &std::path::Path) -> ExternalProfilePath {
        ExternalProfilePath::new(path.to_string_lossy().into_owned()).unwrap()
    }

    async fn wait_for_updated_at(client: &ProfilesClient, uid: &str) -> Arc<Profiles> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let snapshot = client.snapshot();
            let updated = snapshot
                .items
                .get(&ProfileId(uid.into()))
                .and_then(|item| item.definition.source())
                .and_then(|source| source.materialized().updated_at);
            if updated.is_some() {
                return snapshot;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "profile {uid} was not updated before timeout"
            );
            tokio::task::yield_now().await;
        }
    }

    fn ok_fetch(content: &'static str) -> MockSubscriptionFetcher {
        suggested_fetch(content, None)
    }

    fn suggested_fetch(
        content: &'static str,
        suggested_update_interval_minutes: Option<u64>,
    ) -> MockSubscriptionFetcher {
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().returning(move |_, _| {
            Ok(FetchedSubscription {
                content: content.to_string(),
                filename: None,
                subscription: SubscriptionInfo {
                    upload: Some(1),
                    ..Default::default()
                },
                suggested_update_interval_minutes,

                content_type: None,
                file_name: None,
            })
        });
        fetcher
    }

    async fn remote_seeded_client(
        fs: MockProfileFsPort,
        fetcher: MockSubscriptionFetcher,
    ) -> (ProfilesClient, TempDir) {
        remote_seeded_client_with_fetcher(fs, std::sync::Arc::new(fetcher)).await
    }

    async fn remote_seeded_client_with_fetcher(
        fs: MockProfileFsPort,
        fetcher: std::sync::Arc<dyn SubscriptionFetcher>,
    ) -> (ProfilesClient, TempDir) {
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            std::sync::Arc::new(fs),
            fetcher,
            test_materialization_port(),
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        client.replace(profiles).await.unwrap();
        (client, dir)
    }

    async fn sync_fixture(
        directory: &TempDir,
        fetcher: Arc<dyn SubscriptionFetcher>,
        capture: chimera_jobs::LogCapture,
        shutdown: &CancellationToken,
        tasks: &TaskTracker,
    ) -> ProfilesClient {
        let jobs = crate::client::jobs::start(
            directory.path().join("sync-jobs.redb"),
            capture,
            shutdown.clone(),
            tasks,
        )
        .await
        .unwrap();
        let mut client = ProfilesClient::new_with_jobs(
            Arc::new(MutationCoordinator::isolated()),
            temp_profiles_path(directory),
            jobs,
            Arc::new(MockProfileFsPort::new()),
            fetcher,
            test_materialization_port(),
            shutdown.clone(),
            tasks,
        )
        .await
        .unwrap();
        client.attach_test_owner(shutdown.clone(), tasks.clone());
        client
    }

    struct HoldingFetcher {
        started: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
        release: std::sync::Arc<tokio::sync::Notify>,
    }

    #[async_trait::async_trait]
    impl SubscriptionFetcher for HoldingFetcher {
        async fn fetch(
            &self,
            _url: &url::Url,
            _options: &RemoteProfileOptions,
        ) -> anyhow::Result<FetchedSubscription> {
            if let Some(started) = self.started.lock().unwrap().take() {
                let _ = started.send(());
            }
            self.release.notified().await;
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: None,
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: None,

                content_type: None,
                file_name: None,
            })
        }
    }

    #[tokio::test]
    async fn refresh_downloads_writes_and_commits_subscription() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            Arc::new(ok_fetch("proxies: []\n")),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        client.replace(profiles).await.unwrap();

        let report = client
            .refresh(ProfileId("r1".into()), None)
            .await
            .expect("refresh ok");
        let item = &report.snapshot.items[&ProfileId("r1".into())];
        let source = item.definition.source().unwrap();
        assert!(source.materialized().updated_at.is_some());
        match source {
            ProfileSource::Remote { subscription, .. } => {
                assert_eq!(subscription.upload, Some(1));
            }
            _ => unreachable!(),
        }
        assert!(!report.affects_current);
        assert_eq!(
            fs.read(&ManagedProfilePath::new("r1.yaml").unwrap())
                .unwrap(),
            "proxies: []\n"
        );
    }

    fn ok_fetch_named(content: &'static str, filename: &'static str) -> MockSubscriptionFetcher {
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().returning(move |_, _| {
            Ok(FetchedSubscription {
                content: content.to_string(),
                filename: Some(filename.to_string()),
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: None,

                content_type: None,
                file_name: None,
            })
        });
        fetcher
    }

    /// Seed a single remote profile (`r1`, name `R1`) with an explicit
    /// `custom_name`, backed by a fs that accepts refresh writes.
    async fn remote_client_with_custom_name(
        custom_name: bool,
        fetcher: MockSubscriptionFetcher,
    ) -> (ProfilesClient, TempDir) {
        let fs = MockProfileFsPort::new();
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            std::sync::Arc::new(fs),
            std::sync::Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let mut item = remote_config_item("r1");
        item.metadata.custom_name = custom_name;
        let mut profiles = Profiles::default();
        profiles.append_item(item);
        client.replace(profiles).await.unwrap();
        (client, dir)
    }

    fn name_of(report: &CommitReport, uid: &str) -> String {
        report.snapshot.items[&ProfileId(uid.into())]
            .metadata
            .name
            .clone()
    }

    #[tokio::test]
    async fn refresh_syncs_server_name_when_not_user_named() {
        let (client, _dir) =
            remote_client_with_custom_name(false, ok_fetch_named("proxies: []\n", "Server Name"))
                .await;
        let report = client
            .refresh(ProfileId("r1".into()), None)
            .await
            .expect("refresh ok");
        assert_eq!(name_of(&report, "r1"), "Server Name");
    }

    #[tokio::test]
    async fn refresh_keeps_name_when_user_named() {
        let (client, _dir) =
            remote_client_with_custom_name(true, ok_fetch_named("proxies: []\n", "Server Name"))
                .await;
        let report = client
            .refresh(ProfileId("r1".into()), None)
            .await
            .expect("refresh ok");
        assert_eq!(
            name_of(&report, "r1"),
            "R1",
            "a user-named profile is pinned"
        );
    }

    #[tokio::test]
    async fn rename_pins_custom_name_and_survives_refresh() {
        let (client, _dir) =
            remote_client_with_custom_name(false, ok_fetch_named("proxies: []\n", "Server Name"))
                .await;

        let mut patch = ProfileMetadata::new_empty_patch();
        patch.name = Some("My Name".into());
        let report = client
            .patch_metadata(ProfileId("r1".into()), patch)
            .await
            .expect("rename ok");
        let item = &report.snapshot.items[&ProfileId("r1".into())];
        assert_eq!(item.metadata.name, "My Name");
        assert!(item.metadata.custom_name, "rename must pin the flag");

        // The server still advertises "Server Name", but the pin must win.
        let report = client
            .refresh(ProfileId("r1".into()), None)
            .await
            .expect("refresh ok");
        assert_eq!(name_of(&report, "r1"), "My Name");
    }

    #[tokio::test]
    async fn manual_refresh_ignores_server_interval_suggestions() {
        let fs = MockProfileFsPort::new();
        let (client, _dir) =
            remote_seeded_client(fs, suggested_fetch("proxies: []\n", Some(360))).await;

        let report = client.refresh(ProfileId("r1".into()), None).await.unwrap();
        let source = report.snapshot.items[&ProfileId("r1".into())]
            .definition
            .source()
            .unwrap();
        let ProfileSource::Remote { option, .. } = source else {
            unreachable!()
        };
        assert_eq!(
            option.update_interval_minutes,
            RemoteSyncInterval::from_minutes(120)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn import_suggestion_is_committed_and_reschedules_the_timer() {
        let fetch_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let scheduled_fetch = std::sync::Arc::new(tokio::sync::Notify::new());
        let mut fetcher = MockSubscriptionFetcher::new();
        let counter = std::sync::Arc::clone(&fetch_count);
        let scheduled_notice = std::sync::Arc::clone(&scheduled_fetch);
        fetcher.expect_fetch().returning(move |_, _| {
            let call = counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            if call == 2 {
                scheduled_notice.notify_one();
            }
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: None,
                subscription: SubscriptionInfo {
                    upload: Some(call as u64),
                    ..Default::default()
                },
                suggested_update_interval_minutes: Some(if call == 1 { 1 } else { 30 }),

                content_type: None,
                file_name: None,
            })
        });
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();

        let report = client
            .import(
                url::Url::parse("https://example.com/sub").unwrap(),
                ProfileMetadata {
                    name: "imported".into(),
                    desc: None,
                    custom_name: true,
                },
                RemoteProfileOptions::default(),
                false,
            )
            .await
            .unwrap();
        let uid = report.created.clone().expect("import creates a uid");
        let source = report.snapshot.items[&uid].definition.source().unwrap();
        let ProfileSource::Remote { option, .. } = source else {
            unreachable!()
        };
        assert_eq!(
            option.update_interval_minutes,
            RemoteSyncInterval::from_minutes(1)
        );
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 1);

        client.start_producers().await.unwrap();
        tokio::time::advance(std::time::Duration::from_secs(60 + 1)).await;
        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            scheduled_fetch.notified(),
        )
        .await
        .expect("rescheduled refresh should reach the subscription fetcher");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let snapshot = client.snapshot();
            let source = snapshot.items[&uid].definition.source().unwrap();
            if matches!(source, ProfileSource::Remote { subscription, .. } if subscription.upload == Some(2))
            {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "scheduled refresh reached the fetcher but did not commit its result"
            );
            tokio::task::yield_now().await;
        }
        assert_eq!(
            fetch_count.load(std::sync::atomic::Ordering::SeqCst),
            2,
            "the committed 60-minute interval should admit one scheduled refresh"
        );
        let snapshot = client.snapshot();
        let source = snapshot.items[&uid].definition.source().unwrap();
        let ProfileSource::Remote {
            option,
            subscription,
            ..
        } = source
        else {
            unreachable!()
        };
        assert_eq!(subscription.upload, Some(2));
        assert_eq!(
            option.update_interval_minutes,
            RemoteSyncInterval::from_minutes(1),
            "scheduled refresh must ignore later server suggestions"
        );
    }

    #[tokio::test]
    async fn refresh_failure_settles_reply_with_error() {
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher
            .expect_fetch()
            .returning(|_, _| anyhow::bail!("dns exploded"));
        let (client, _dir) = remote_seeded_client(MockProfileFsPort::new(), fetcher).await;
        let err = client
            .refresh(ProfileId("r1".into()), None)
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::RefreshFailed { .. }));
        let snapshot = client.snapshot();
        let source = snapshot.items[&ProfileId("r1".into())]
            .definition
            .source()
            .unwrap();
        assert!(source.materialized().updated_at.is_none());
        let ProfileSource::Remote { option, .. } = source else {
            unreachable!()
        };
        assert_eq!(
            option.update_interval_minutes,
            RemoteSyncInterval::from_minutes(120)
        );
    }

    #[tokio::test]
    async fn failed_refresh_receipt_is_sanitized_and_pruned_on_delete() {
        use chimera_core::client::convergence::ConvergenceHealth;
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher
            .expect_fetch()
            .returning(|_, _| anyhow::bail!("https://example.invalid/token-private"));
        let (client, _dir) = remote_seeded_client(MockProfileFsPort::new(), fetcher).await;
        let uid = ProfileId("r1".into());
        assert!(client.refresh(uid.clone(), None).await.is_err());
        let ledger = client.sources();
        assert_eq!(ledger.event_seq, 1);
        assert_eq!(ledger.entries.len(), 1);
        let receipt = &ledger.entries[0];
        assert_eq!(receipt.origin, SourceOrigin::ManualRefresh);
        assert_eq!(receipt.health, ConvergenceHealth::Blocked);
        assert!(matches!(receipt.outcome, SourceOutcome::Failed { .. }));
        assert!(
            !serde_json::to_string(receipt)
                .unwrap()
                .contains("token-private")
        );
        let status = client.profile_sync_status(uid.clone()).await.unwrap();
        assert_eq!(status.source.as_ref(), Some(receipt));
        client.delete(uid).await.unwrap();
        let after = client.sources();
        assert_eq!(after.event_seq, 2);
        assert!(after.entries.is_empty());
    }

    struct HoldingFailedFetcher {
        started: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
        release: Arc<tokio::sync::Notify>,
    }

    #[async_trait::async_trait]
    impl SubscriptionFetcher for HoldingFailedFetcher {
        async fn fetch(
            &self,
            _: &url::Url,
            _: &RemoteProfileOptions,
        ) -> anyhow::Result<FetchedSubscription> {
            if let Some(started) = self.started.lock().unwrap().take() {
                let _ = started.send(());
            }
            self.release.notified().await;
            anyhow::bail!("old subscription failed")
        }
    }

    #[tokio::test]
    async fn obsolete_failed_download_is_superseded_not_a_current_source_failure() {
        use chimera_core::client::convergence::ConvergenceHealth;
        let (started, started_rx) = tokio::sync::oneshot::channel();
        let release = Arc::new(tokio::sync::Notify::new());
        let fetcher = HoldingFailedFetcher {
            started: std::sync::Mutex::new(Some(started)),
            release: release.clone(),
        };
        let (client, _dir) =
            remote_seeded_client_with_fetcher(MockProfileFsPort::new(), Arc::new(fetcher)).await;
        let uid = ProfileId("r1".into());
        let caller = client.clone();
        let pending =
            tokio::spawn(async move { caller.refresh(ProfileId("r1".into()), None).await });
        started_rx.await.unwrap();
        let mut patch = RemoteProfileOptions::new_empty_patch();
        patch.update_interval_minutes = Some(RemoteSyncInterval::from_minutes(60));
        client
            .patch_remote_options(uid.clone(), patch)
            .await
            .unwrap();
        let revision = client.snapshot().revision();
        release.notify_one();
        let error = pending.await.unwrap().unwrap_err();
        assert!(
            matches!(error, ProfilesError::ProfileChangedDuringRefresh { uid } if uid == ProfileId("r1".into()))
        );
        let ledger = client.sources();
        assert_eq!(ledger.entries.len(), 1);
        assert!(matches!(
            ledger.entries[0].outcome,
            SourceOutcome::Superseded { .. }
        ));
        assert_eq!(ledger.entries[0].health, ConvergenceHealth::Healthy);
        assert_eq!(client.snapshot().revision(), revision);
    }

    #[tokio::test]
    async fn import_is_not_committed_when_materialization_promote_fails() {
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(suggested_fetch("proxies: []\n", Some(360))),
            failing_state_promote_materialization_port(),
        )
        .await
        .unwrap();

        assert!(
            client
                .import(
                    url::Url::parse("https://example.com/sub").unwrap(),
                    ProfileMetadata {
                        name: "imported".into(),
                        desc: None,
                        custom_name: true,
                    },
                    RemoteProfileOptions::default(),
                    false,
                )
                .await
                .is_err()
        );
        assert!(
            client.snapshot().items.is_empty(),
            "state-first promote failure with full rollback must leave zero items"
        );
    }

    #[tokio::test]
    async fn refresh_rejects_non_remote_and_unknown_and_concurrent() {
        let (client, _dir) = seeded_client().await;
        let err = client
            .refresh(ProfileId("cfg1".into()), None)
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::NotARemoteProfile));
        let err = client
            .refresh(ProfileId("ghost".into()), None)
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::ProfileNotFound(_)));

        let (started, started_rx) = tokio::sync::oneshot::channel();
        let release_fetch = std::sync::Arc::new(tokio::sync::Notify::new());
        let fetcher = HoldingFetcher {
            started: std::sync::Mutex::new(Some(started)),
            release: std::sync::Arc::clone(&release_fetch),
        };
        let fs = MockProfileFsPort::new();
        let (client, _dir) =
            remote_seeded_client_with_fetcher(fs, std::sync::Arc::new(fetcher)).await;
        let c2 = client.clone();
        let first = tokio::spawn(async move { c2.refresh(ProfileId("r1".into()), None).await });
        started_rx.await.unwrap();
        assert!(matches!(
            client.refresh(ProfileId("r1".into()), None).await,
            Err(ProfilesError::ProfileSyncJobs(chimera_jobs::Error::Busy))
        ));
        release_fetch.notify_one();
        first.await.unwrap().expect("first refresh completes");
    }

    #[tokio::test]
    async fn refresh_commit_refreshed_deleted_profile_settles_reply_without_writes() {
        // A refresh that settles after Delete must not materialize content for
        // the removed profile; Delete owns its cleanup transaction.
        let (started, started_rx) = tokio::sync::oneshot::channel();
        let release_fetch = std::sync::Arc::new(tokio::sync::Notify::new());
        let fetcher = HoldingFetcher {
            started: std::sync::Mutex::new(Some(started)),
            release: std::sync::Arc::clone(&release_fetch),
        };
        let (client, _dir) = remote_seeded_client_with_fetcher(
            MockProfileFsPort::new(),
            std::sync::Arc::new(fetcher),
        )
        .await;

        let c = client.clone();
        let pending = tokio::spawn(async move { c.refresh(ProfileId("r1".into()), None).await });
        started_rx.await.unwrap();
        client.delete(ProfileId("r1".into())).await.unwrap();
        release_fetch.notify_one();

        let err = pending.await.unwrap().unwrap_err();
        assert!(
            matches!(err, ProfilesError::ProfileDeletedDuringRefresh { uid } if uid == ProfileId("r1".into()))
        );
        assert!(
            client
                .snapshot()
                .items
                .get(&ProfileId("r1".into()))
                .is_none()
        );
    }

    /// Review fix regression pin (2026-07-11): a download committed after the
    /// definition was replaced with a different URL must be discarded — no
    /// file write, no metadata update.
    #[tokio::test]
    async fn refresh_commit_is_fenced_when_url_changed_mid_download() {
        let fs = MockProfileFsPort::new();
        // The stale commit must never materialize or update metadata.
        let (started, started_rx) = tokio::sync::oneshot::channel();
        let release_fetch = std::sync::Arc::new(tokio::sync::Notify::new());
        let fetcher = HoldingFetcher {
            started: std::sync::Mutex::new(Some(started)),
            release: std::sync::Arc::clone(&release_fetch),
        };
        let (client, _dir) =
            remote_seeded_client_with_fetcher(fs, std::sync::Arc::new(fetcher)).await;

        let c = client.clone();
        let pending = tokio::spawn(async move { c.refresh(ProfileId("r1".into()), None).await });
        started_rx.await.unwrap();

        let mut replacement = remote_config_item("r1");
        if let Some(ProfileSource::Remote { url, .. }) = replacement.definition.source_mut() {
            *url = url::Url::parse("https://old.example.com/replaced").unwrap();
        }
        client
            .replace_definition(ProfileId("r1".into()), replacement.definition)
            .await
            .unwrap();
        release_fetch.notify_waiters();

        let err = pending.await.unwrap().unwrap_err();
        assert!(
            matches!(err, ProfilesError::ProfileChangedDuringRefresh { uid } if uid == ProfileId("r1".into()))
        );
        let snapshot = client.snapshot();
        let item = snapshot.items.get(&ProfileId("r1".into())).unwrap();
        let Some(chimera_config::profile::ProfileSource::Remote { materialized, .. }) =
            item.definition.source()
        else {
            panic!("seeded profile must stay remote");
        };
        assert!(
            materialized.updated_at.is_none(),
            "stale download must not stamp updated_at"
        );
    }

    #[tokio::test]
    async fn refresh_commit_is_fenced_when_same_url_definition_changes_mid_download() {
        let (started, started_rx) = tokio::sync::oneshot::channel();
        let release_fetch = Arc::new(tokio::sync::Notify::new());
        let fetcher = HoldingFetcher {
            started: std::sync::Mutex::new(Some(started)),
            release: Arc::clone(&release_fetch),
        };
        let (client, _dir) =
            remote_seeded_client_with_fetcher(MockProfileFsPort::new(), Arc::new(fetcher)).await;

        let refresh_client = client.clone();
        let pending =
            tokio::spawn(async move { refresh_client.refresh(ProfileId("r1".into()), None).await });
        started_rx.await.unwrap();
        let mut patch = RemoteProfileOptions::new_empty_patch();
        patch.update_interval_minutes = Some(RemoteSyncInterval::from_minutes(60));
        client
            .patch_remote_options(ProfileId("r1".into()), patch)
            .await
            .unwrap();
        release_fetch.notify_waiters();

        let err = pending.await.unwrap().unwrap_err();
        assert!(
            matches!(err, ProfilesError::ProfileChangedDuringRefresh { uid } if uid == ProfileId("r1".into()))
        );
        assert!(
            client.snapshot().items[&ProfileId("r1".into())]
                .definition
                .source()
                .unwrap()
                .materialized()
                .updated_at
                .is_none()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn scheduler_fires_refresh_on_interval() {
        let fs = MockProfileFsPort::new();
        let fetch_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let fetched = std::sync::Arc::new(tokio::sync::Notify::new());
        let mut fetcher = MockSubscriptionFetcher::new();
        let counter = std::sync::Arc::clone(&fetch_count);
        let fetched_notice = std::sync::Arc::clone(&fetched);
        fetcher.expect_fetch().returning(move |_, _| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            fetched_notice.notify_one();
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: None,
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: None,

                content_type: None,
                file_name: None,
            })
        });
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            std::sync::Arc::new(fs),
            std::sync::Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let mut item = remote_config_item("r1");
        if let Some(source) = item.definition.source_mut() {
            source.materialized_mut().updated_at = Some(time::OffsetDateTime::now_utc());
        }
        let mut profiles = Profiles::default();
        profiles.append_item(item);
        client.replace(profiles).await.unwrap();

        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 0);
        client.start_producers().await.unwrap();
        tokio::time::advance(std::time::Duration::from_secs(120 * 60 + 1)).await;
        tokio::time::timeout(std::time::Duration::from_secs(1), fetched.notified())
            .await
            .expect("scheduled refresh should reach the fetcher");
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 1);
        drop(client);
    }

    #[tokio::test(start_paused = true)]
    async fn scheduler_stops_refreshing_when_interval_is_patched_to_zero() {
        let fetch_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut fetcher = MockSubscriptionFetcher::new();
        let counter = Arc::clone(&fetch_count);
        fetcher.expect_fetch().returning(move |_, _| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            anyhow::bail!("count only")
        });
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        client.replace(profiles).await.unwrap();

        let mut patch = RemoteProfileOptions::new_empty_patch();
        patch.update_interval_minutes = Some(RemoteSyncInterval::DISABLED);
        client
            .patch_remote_options(ProfileId("r1".into()), patch)
            .await
            .unwrap();

        client.start_producers().await.unwrap();
        tokio::time::advance(std::time::Duration::from_secs(240 * 60)).await;
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn disabled_auto_sync_skips_startup_catch_up_but_allows_manual_refresh() {
        let dir = tempdir().unwrap();
        {
            let client = test_client_new(
                crate::state::mutation::MutationCoordinator::isolated(),
                temp_profiles_path(&dir),
                Arc::new(MockProfileFsPort::new()),
                Arc::new(MockSubscriptionFetcher::new()),
                test_materialization_port(),
            )
            .await
            .unwrap();
            let mut item = remote_config_item("r1");
            if let Some(ProfileSource::Remote {
                option,
                materialized,
                ..
            }) = item.definition.source_mut()
            {
                materialized.updated_at =
                    Some(time::OffsetDateTime::now_utc() - time::Duration::days(30));
                option.update_interval_minutes = RemoteSyncInterval::DISABLED;
            }
            let mut profiles = Profiles::default();
            profiles.append_item(item);
            client.replace(profiles).await.unwrap();
        }

        let fetch_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut fetcher = MockSubscriptionFetcher::new();
        let counter = Arc::clone(&fetch_count);
        fetcher.expect_fetch().times(1).returning(move |_, _| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: None,
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: None,

                content_type: None,
                file_name: None,
            })
        });
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();

        client.start_producers().await.unwrap();
        tokio::time::advance(std::time::Duration::from_secs(240 * 60)).await;
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 0);

        client.refresh(ProfileId("r1".into()), None).await.unwrap();
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn scheduler_reconcile_add_remove_and_kind_switch() {
        let fetch_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut fetcher = MockSubscriptionFetcher::new();
        let counter = std::sync::Arc::clone(&fetch_count);
        fetcher.expect_fetch().returning(move |_, _| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            anyhow::bail!("count only")
        });
        let (client, _dir) = remote_seeded_client(MockProfileFsPort::new(), fetcher).await;

        client
            .replace_definition(ProfileId("r1".into()), file_config_item("r1").definition)
            .await
            .unwrap();
        client.start_producers().await.unwrap();
        tokio::time::advance(std::time::Duration::from_secs(240 * 60)).await;
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 0);

        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        client.replace(profiles).await.unwrap();
        client.delete(ProfileId("r1".into())).await.unwrap();
        tokio::time::advance(std::time::Duration::from_secs(240 * 60)).await;
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn scheduler_catches_up_overdue_profiles_on_start() {
        let _explicit_test_time = crate::client::jobs::explicit_test_time();
        let fetch_count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut fetcher = MockSubscriptionFetcher::new();
        let counter = std::sync::Arc::clone(&fetch_count);
        fetcher.expect_fetch().returning(move |_, _| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            anyhow::bail!("count only")
        });
        let dir = tempdir().unwrap();
        {
            let client = test_client_new(
                crate::state::mutation::MutationCoordinator::isolated(),
                temp_profiles_path(&dir),
                std::sync::Arc::new(MockProfileFsPort::new()),
                std::sync::Arc::new(MockSubscriptionFetcher::new()),
                test_materialization_port(),
            )
            .await
            .unwrap();
            let mut item = remote_config_item("r1");
            if let Some(source) = item.definition.source_mut() {
                source.materialized_mut().updated_at =
                    Some(time::OffsetDateTime::now_utc() - time::Duration::days(30));
            }
            let mut profiles = Profiles::default();
            profiles.append_item(item);
            client.replace(profiles).await.unwrap();
        }
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            std::sync::Arc::new(MockProfileFsPort::new()),
            std::sync::Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 0);
        client
            .test_actor_ref()
            .cast(ProfilesActorMessage::RefreshRemote {
                uid: ProfileId("r1".into()),
                patch: None,
                origin: RefreshOrigin::Scheduled,
                reply: None,
            })
            .unwrap();
        round_trip(&client).await;
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 0);
        client.start_producers().await.unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while fetch_count.load(std::sync::atomic::Ordering::SeqCst) == 0 {
            assert!(
                std::time::Instant::now() < deadline,
                "startup catch-up did not begin"
            );
            tokio::task::yield_now().await;
        }
        assert_eq!(fetch_count.load(std::sync::atomic::Ordering::SeqCst), 1);
        client.start_producers().await.unwrap();
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert_eq!(
            fetch_count.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "releasing producers twice must not schedule a second catch-up"
        );
    }

    // refresh() can reject an unknown ID from its snapshot without entering
    // the mailbox. Send the request straight to the actor to fence earlier casts.
    async fn round_trip(client: &ProfilesClient) {
        let result = client
            .test_actor_ref()
            .call(
                |reply| ProfilesActorMessage::RefreshRemote {
                    uid: ProfileId("ghost".into()),
                    patch: None,
                    origin: RefreshOrigin::Manual,
                    reply: Some(reply),
                },
                Some(Duration::from_secs(5)),
            )
            .await
            .expect("profiles actor must survive");
        assert!(
            matches!(result, ractor::rpc::CallResult::Success(Err(ProfilesError::ProfileNotFound(uid))) if uid.0 == "ghost")
        );
    }

    // The first reply follows the scan. The second also follows any change
    // queued by that scan while the first request was already in the mailbox.
    async fn finish_mirror_scan(client: &ProfilesClient) {
        round_trip(client).await;
        round_trip(client).await;
    }

    fn cast(client: &ProfilesClient, message: ProfilesActorMessage) {
        client.test_actor_ref().cast(message).unwrap();
    }

    fn yaml(profiles: &Profiles) -> String {
        serde_yaml::to_string(profiles).unwrap()
    }

    /// Fails a test whose call parks instead of answering.
    async fn bounded<T>(call: impl std::future::Future<Output = T>) -> T {
        tokio::time::timeout(std::time::Duration::from_secs(10), call)
            .await
            .expect("call parked instead of answering")
    }

    /// A remote profile refreshed just now, so starting the producers does
    /// not catch it up.
    fn fresh_remote_item(uid: &str) -> chimera_config::profile::ProfileItem {
        let mut item = remote_config_item(uid);
        if let Some(source) = item.definition.source_mut() {
            source.materialized_mut().updated_at = Some(time::OffsetDateTime::now_utc());
        }
        item
    }

    async fn client_with(
        dir: &TempDir,
        fetcher: Arc<dyn SubscriptionFetcher>,
        materialization: Arc<dyn ProfileMaterializationPort>,
        items: Vec<chimera_config::profile::ProfileItem>,
    ) -> ProfilesClient {
        client_with_shutdown(
            dir,
            fetcher,
            materialization,
            items,
            &CancellationToken::new(),
            &TaskTracker::new(),
        )
        .await
    }

    /// The same client, drained once `shutdown` is cancelled.
    async fn client_with_shutdown(
        dir: &TempDir,
        fetcher: Arc<dyn SubscriptionFetcher>,
        materialization: Arc<dyn ProfileMaterializationPort>,
        items: Vec<chimera_config::profile::ProfileItem>,
        shutdown: &CancellationToken,
        tasks: &TaskTracker,
    ) -> ProfilesClient {
        let jobs = crate::client::jobs::test_client_with_owner(shutdown.clone(), tasks).await;
        let mut client = ProfilesClient::new_with_jobs(
            Arc::new(crate::state::mutation::MutationCoordinator::isolated()),
            temp_profiles_path(dir),
            jobs,
            Arc::new(MockProfileFsPort::new()),
            fetcher,
            materialization,
            shutdown.clone(),
            tasks,
        )
        .await
        .unwrap();
        client.attach_test_owner(shutdown.clone(), tasks.clone());
        let mut profiles = Profiles::default();
        for item in items {
            profiles.append_item(item);
        }
        client.replace(profiles).await.unwrap();
        client
    }

    /// Parks every fetch until released. Reports each start, and counts the
    /// parked fetches that were dropped instead of finishing.
    struct ParkedFetcher {
        started: tokio::sync::mpsc::UnboundedSender<()>,
        release: Arc<tokio::sync::Notify>,
        dropped: Arc<AtomicUsize>,
    }

    struct Parked(Option<Arc<AtomicUsize>>);

    impl Drop for Parked {
        fn drop(&mut self) {
            if let Some(dropped) = self.0.take() {
                dropped.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    impl ParkedFetcher {
        fn new() -> (
            Arc<Self>,
            tokio::sync::mpsc::UnboundedReceiver<()>,
            Arc<tokio::sync::Notify>,
            Arc<AtomicUsize>,
        ) {
            let (started, started_rx) = tokio::sync::mpsc::unbounded_channel();
            let release = Arc::new(tokio::sync::Notify::new());
            let dropped = Arc::new(AtomicUsize::new(0));
            (
                Arc::new(Self {
                    started,
                    release: Arc::clone(&release),
                    dropped: Arc::clone(&dropped),
                }),
                started_rx,
                release,
                dropped,
            )
        }
    }

    #[async_trait::async_trait]
    impl SubscriptionFetcher for ParkedFetcher {
        async fn fetch(
            &self,
            _url: &url::Url,
            _options: &RemoteProfileOptions,
        ) -> anyhow::Result<FetchedSubscription> {
            let mut parked = Parked(Some(Arc::clone(&self.dropped)));
            let _ = self.started.send(());
            self.release.notified().await;
            parked.0 = None;
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: None,
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: None,
                content_type: None,
                file_name: None,
            })
        }
    }

    /// P2: held producers still admit a manual refresh and an import.
    #[tokio::test]
    async fn held_producers_admit_manual_refresh_and_import() {
        let dir = tempdir().unwrap();
        let client = client_with(
            &dir,
            Arc::new(ok_fetch("proxies: []\n")),
            test_materialization_port(),
            vec![remote_config_item("r1")],
        )
        .await;

        bounded(client.refresh(ProfileId("r1".into()), None))
            .await
            .expect("manual refresh while held");
        let report = bounded(client.import(
            url::Url::parse("https://example.com/subs/held.yaml").unwrap(),
            import_metadata("held", true),
            RemoteProfileOptions::default(),
            false,
        ))
        .await
        .expect("import while held");
        assert_eq!(report.snapshot.items.len(), 2);
    }

    /// P3: the shutdown aborts every pending download and waits for it, tells
    /// its caller the application is shutting down, and a completion that
    /// reaches the actor after the cancel commits nothing even though the
    /// definition is unchanged.
    #[tokio::test]
    async fn the_shutdown_aborts_pending_downloads_and_refuses_their_late_completions() {
        let (fetcher, mut started, _release, dropped) = ParkedFetcher::new();
        let dir = tempdir().unwrap();
        let (shutdown, tasks) = (CancellationToken::new(), TaskTracker::new());
        let client = client_with_shutdown(
            &dir,
            fetcher,
            test_materialization_port(),
            vec![fresh_remote_item("r1")],
            &shutdown,
            &tasks,
        )
        .await;
        client.start_producers().await.unwrap();

        let refresh_client = client.clone();
        let manual =
            tokio::spawn(async move { refresh_client.refresh(ProfileId("r1".into()), None).await });
        let import_client = client.clone();
        let import = tokio::spawn(async move {
            import_client
                .import(
                    url::Url::parse("https://example.com/subs/stopped.yaml").unwrap(),
                    import_metadata("stopped", true),
                    RemoteProfileOptions::default(),
                    false,
                )
                .await
        });
        bounded(started.recv()).await.unwrap();
        bounded(started.recv()).await.unwrap();
        let before = yaml(&client.snapshot());
        let definition = client.snapshot().items[&ProfileId("r1".into())]
            .definition
            .clone();

        shutdown.cancel();
        // Queued before this test yields, so ahead of the drain: only the
        // entry check keeps it from committing.
        cast(
            &client,
            ProfilesActorMessage::CommitRefreshed {
                uid: ProfileId("r1".into()),
                token: RefreshAttemptToken::nth(1),
                url: url::Url::parse("https://example.com/sub").unwrap(),
                definition_fingerprint: serde_yaml::to_string(&definition).unwrap(),
                outcome: RefreshOutcome::Succeeded {
                    subscription: SubscriptionInfo::default(),
                    suggested_update_interval_minutes: None,
                    content: "proxies: []\n".into(),
                    filename: None,
                },
            },
        );
        tasks.close();
        bounded(tasks.wait()).await;

        assert_eq!(dropped.load(Ordering::SeqCst), 2, "both downloads aborted");
        assert!(matches!(
            bounded(manual).await.unwrap(),
            Err(ProfilesError::ShuttingDown)
        ));
        assert!(matches!(
            bounded(import).await.unwrap(),
            Err(ProfilesError::ShuttingDown)
        ));
        assert_eq!(yaml(&client.snapshot()), before);
        assert!(client.sources().entries.is_empty());
    }

    /// P5: a completion carrying another attempt's token commits nothing and
    /// leaves the pending attempt in place; the attempt's own completion
    /// still settles it.
    #[tokio::test]
    async fn refresh_completion_must_carry_the_pending_attempt_token() {
        let (fetcher, mut started, release, _dropped) = ParkedFetcher::new();
        let dir = tempdir().unwrap();
        let client = client_with(
            &dir,
            fetcher,
            test_materialization_port(),
            vec![fresh_remote_item("r1")],
        )
        .await;
        let refresh_client = client.clone();
        let pending =
            tokio::spawn(async move { refresh_client.refresh(ProfileId("r1".into()), None).await });
        bounded(started.recv()).await.unwrap();
        let before = yaml(&client.snapshot());

        let definition = client.snapshot().items[&ProfileId("r1".into())]
            .definition
            .clone();
        cast(
            &client,
            ProfilesActorMessage::CommitRefreshed {
                uid: ProfileId("r1".into()),
                token: RefreshAttemptToken::nth(2),
                url: url::Url::parse("https://example.com/sub").unwrap(),
                definition_fingerprint: serde_yaml::to_string(&definition).unwrap(),
                outcome: RefreshOutcome::Succeeded {
                    subscription: SubscriptionInfo {
                        upload: Some(42),
                        ..Default::default()
                    },
                    suggested_update_interval_minutes: None,
                    content: "proxies: []\n".into(),
                    filename: None,
                },
            },
        );
        // Ref's test-only refresh calls the actor directly. Check that fence
        // as well as the Jobs admission guard on the application path.
        let uid = ProfileId("r1".into());
        let result = bounded(client.test_actor_ref().call(
            |reply| ProfilesActorMessage::RefreshRemote {
                uid: uid.clone(),
                patch: None,
                origin: RefreshOrigin::Manual,
                reply: Some(reply),
            },
            None,
        ))
        .await
        .unwrap();
        assert!(matches!(
            result,
            ractor::rpc::CallResult::Success(Err(ProfilesError::RefreshInProgress { uid: active })) if active == uid
        ));
        assert!(matches!(
            bounded(client.refresh(uid, None)).await,
            Err(ProfilesError::ProfileSyncJobs(chimera_jobs::Error::Busy))
        ));
        assert_eq!(yaml(&client.snapshot()), before);
        assert!(client.sources().entries.is_empty());

        release.notify_waiters();
        let report = bounded(pending)
            .await
            .unwrap()
            .expect("its own completion commits");
        let ProfileSource::Remote { subscription, .. } = report.snapshot.items
            [&ProfileId("r1".into())]
            .definition
            .source()
            .unwrap()
        else {
            unreachable!()
        };
        assert_eq!(subscription.upload, None, "the foreign payload was dropped");
    }

    async fn wait_for_source(
        client: &ProfilesClient,
        uid: &str,
        accept: impl Fn(&SourceStatus) -> bool,
    ) -> SourceStatus {
        let mut sources = client.subscribe_sources();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                let found = sources
                    .borrow_and_update()
                    .entries
                    .iter()
                    .find(|status| status.profile.0 == uid && accept(status))
                    .cloned();
                if let Some(status) = found {
                    return status;
                }
                sources.changed().await.expect("profiles actor is alive");
            }
        })
        .await
        .unwrap_or_else(|_| {
            let last = client.sources();
            let health = last
                .entries
                .iter()
                .find(|entry| entry.profile.0 == uid)
                .map(|entry| entry.health);
            panic!(
                "no matching receipt for {uid} within 5s, seq={}, health={health:?}, revision={}",
                last.event_seq,
                client.snapshot().revision()
            );
        })
    }

    /// Counts the commits that staged content and refuses to promote them,
    /// so a test can tell content refused before the source transaction from
    /// content the transaction itself refused.
    fn refusing_materialization_port(
        staged: Arc<AtomicUsize>,
    ) -> Arc<dyn ProfileMaterializationPort> {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(move |_, _, _| {
                staged.fetch_add(1, Ordering::SeqCst);
                Ok(PreparedMaterialization::new("file".into()))
            });
        materialization
            .expect_promote()
            .returning(|_| Err(anyhow::anyhow!("disk full")));
        materialization.expect_compensate().returning(|_| Ok(()));
        Arc::new(materialization)
    }

    fn rejected_external(status: &SourceStatus) -> bool {
        matches!(
            &status.outcome,
            SourceOutcome::Rejected { code, .. } if code == SourceOutcome::EXTERNAL_SOURCE_REJECTED
        )
    }

    /// A Mirror profile over a real file service. Its managed copy already
    /// matches the target, as after a first sync, so starting the producers
    /// finds nothing to catch up. The watcher is live once the producers
    /// start, so a test writes the target only while the outcome of every
    /// event is the same.
    struct ExternalFixture {
        client: ProfilesClient,
        target: std::path::PathBuf,
        mirrored: std::path::PathBuf,
        _dirs: [TempDir; 3],
    }

    impl ExternalFixture {
        async fn new(materialization: Option<Arc<dyn ProfileMaterializationPort>>) -> Self {
            let config_dir = tempdir().unwrap();
            let data_dir = tempdir().unwrap();
            let target_dir = tempdir().unwrap();
            let target = target_dir.path().join("external.yaml");
            std::fs::write(&target, "proxies: []\n").unwrap();
            let paths = PathResolver::with_base_dirs(
                config_dir.path().to_path_buf(),
                data_dir.path().to_path_buf(),
            );
            let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
            let client = test_client_new(
                crate::state::mutation::MutationCoordinator::isolated(),
                temp_profiles_path(&config_dir),
                fs.clone() as Arc<dyn ProfileFsPort>,
                Arc::new(MockSubscriptionFetcher::new()),
                materialization.unwrap_or(fs as Arc<dyn ProfileMaterializationPort>),
            )
            .await
            .unwrap();
            let mut profiles = Profiles::default();
            profiles.append_item(external_item(
                "ext1",
                ExternalMode::Mirror,
                external_path(&target),
            ));
            client.replace(profiles).await.unwrap();
            let mirrored = config_dir.path().join("profiles").join("ext1.yaml");
            std::fs::create_dir_all(mirrored.parent().unwrap()).unwrap();
            std::fs::write(&mirrored, "proxies: []\n").unwrap();
            Self {
                client,
                target,
                mirrored,
                _dirs: [config_dir, data_dir, target_dir],
            }
        }
    }

    /// P1: an external file event is dropped while held and applied once the
    /// producers run.
    #[tokio::test]
    async fn external_file_events_wait_for_start() {
        let fixture = ExternalFixture::new(None).await;
        std::fs::write(&fixture.target, "proxies: []\n# edited\n").unwrap();
        let before = yaml(&fixture.client.snapshot());

        cast(
            &fixture.client,
            ProfilesActorMessage::ExternalFileChanged {
                uid: ProfileId("ext1".into()),
            },
        );
        round_trip(&fixture.client).await;
        assert_eq!(yaml(&fixture.client.snapshot()), before);
        assert_eq!(
            std::fs::read_to_string(&fixture.mirrored).unwrap(),
            "proxies: []\n"
        );
        assert!(fixture.client.sources().entries.is_empty());
        assert!(
            fixture.client.snapshot().items[&ProfileId("ext1".into())]
                .definition
                .source()
                .unwrap()
                .materialized()
                .updated_at
                .is_none()
        );

        fixture.client.start_producers().await.unwrap();
        cast(
            &fixture.client,
            ProfilesActorMessage::ExternalFileChanged {
                uid: ProfileId("ext1".into()),
            },
        );
        let status = wait_for_source(&fixture.client, "ext1", |status| {
            matches!(status.outcome, SourceOutcome::Committed { .. })
        })
        .await;
        assert_eq!(status.origin, SourceOrigin::ExternalFile);
        assert!(
            std::fs::read_to_string(&fixture.mirrored)
                .unwrap()
                .contains("# edited")
        );
    }

    /// An edit made while the application was closed reaches no watcher, so the
    /// producers compare the target with the managed copy when they start.
    #[tokio::test]
    async fn mirror_edited_while_closed_is_synced_on_start() {
        let fixture = ExternalFixture::new(None).await;
        std::fs::write(&fixture.target, "proxies: []\n# edited while closed\n").unwrap();

        fixture.client.start_producers().await.unwrap();

        let status = wait_for_source(&fixture.client, "ext1", |status| {
            matches!(status.outcome, SourceOutcome::Committed { .. })
        })
        .await;
        assert_eq!(status.origin, SourceOrigin::ExternalFile);
        assert!(
            std::fs::read_to_string(&fixture.mirrored)
                .unwrap()
                .contains("# edited while closed")
        );
    }

    async fn open_mirror_client(
        config_dir: &TempDir,
        data_dir: &TempDir,
        shutdown: &CancellationToken,
        tasks: &TaskTracker,
    ) -> ProfilesClient {
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let jobs = crate::client::jobs::start(
            paths.jobs_path(),
            crate::client::jobs::capture(),
            shutdown.clone(),
            tasks,
        )
        .await
        .unwrap();
        let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
        let mut client = ProfilesClient::new_with_jobs(
            Arc::new(MutationCoordinator::isolated()),
            temp_profiles_path(config_dir),
            jobs,
            fs.clone(),
            Arc::new(MockSubscriptionFetcher::new()),
            fs,
            shutdown.clone(),
            tasks,
        )
        .await
        .unwrap();
        client.attach_test_owner(shutdown.clone(), tasks.clone());
        client
    }

    #[tokio::test]
    async fn mirror_reopens_committed_content_after_an_offline_edit() {
        let config = tempdir().unwrap();
        let data = tempdir().unwrap();
        let external = tempdir().unwrap();
        let target = external.path().join("external.yaml");
        let mirrored = config.path().join("profiles/ext1.yaml");
        let original = "proxies: []\n";
        let edited = "mode: rule\nproxies: []\n# offline edit\n";
        std::fs::write(&target, original).unwrap();

        let mut saved_revision = None;
        let uid = ProfileId("ext1".into());
        for startup in 0..3 {
            let shutdown = CancellationToken::new();
            let tasks = TaskTracker::new();
            let client = open_mirror_client(&config, &data, &shutdown, &tasks).await;
            if startup == 0 {
                let mut profiles = Profiles::default();
                profiles.append_item(external_item(
                    "ext1",
                    ExternalMode::Mirror,
                    external_path(&target),
                ));
                client.replace(profiles).await.unwrap();
                std::fs::create_dir_all(mirrored.parent().unwrap()).unwrap();
                std::fs::write(&mirrored, original).unwrap();
            }
            let before = client.snapshot().revision();
            if let Some(revision) = saved_revision {
                assert_eq!(before, revision, "reopened the previous commit");
            }
            if startup == 1 {
                assert_eq!(std::fs::read_to_string(&mirrored).unwrap(), original);
            }
            client.start_producers().await.unwrap();
            finish_mirror_scan(&client).await;
            let expected = if startup == 0 { original } else { edited };
            assert_eq!(std::fs::read_to_string(&target).unwrap(), expected);
            assert_eq!(std::fs::read_to_string(&mirrored).unwrap(), expected);
            let snapshot = client.snapshot();
            assert_eq!(snapshot.revision(), before + u64::from(startup == 1));
            let updated = snapshot.items[&uid]
                .definition
                .source()
                .unwrap()
                .materialized()
                .updated_at;
            assert_eq!(updated.is_some(), startup != 0);
            assert_eq!(client.sources().entries.len(), usize::from(startup == 1));
            saved_revision = Some(snapshot.revision());
            drop(client);
            shutdown.cancel();
            tasks.close();
            tokio::time::timeout(Duration::from_secs(5), tasks.wait())
                .await
                .expect("actor and jobs owner stopped");
            if startup == 0 {
                std::fs::write(&target, edited).unwrap();
            }
        }
    }

    #[tokio::test]
    async fn mirror_registration_acknowledges_before_a_slow_startup_comparison() {
        let config = tempdir().unwrap();
        let target_dir = tempdir().unwrap();
        let target = target_dir.path().join("external.yaml");
        std::fs::write(&target, "proxies: []\n").unwrap();
        let (entered, reading) = tokio::sync::oneshot::channel();
        let (release, resume) = std::sync::mpsc::channel();
        let mut fs = MockProfileFsPort::new();
        fs.expect_read_external().times(1).return_once(move |_| {
            entered.send(()).unwrap();
            resume
                .recv_timeout(Duration::from_secs(5))
                .expect("test releases the read");
            Ok("proxies: []\n".into())
        });
        fs.expect_read()
            .times(1)
            .return_once(|_| Ok("proxies: []\n".into()));
        let client = test_client_new(
            MutationCoordinator::isolated(),
            temp_profiles_path(&config),
            Arc::new(fs),
            Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(external_item(
            "ext1",
            ExternalMode::Mirror,
            external_path(&target),
        ));
        client.replace(profiles).await.unwrap();
        let (reply, mut registration) = tokio::sync::oneshot::channel();
        cast(
            &client,
            ProfilesActorMessage::StartProducers {
                reply: reply.into(),
            },
        );
        tokio::time::timeout(Duration::from_secs(5), reading)
            .await
            .unwrap()
            .unwrap();
        let registered = registration.try_recv();
        release.send(()).unwrap();
        round_trip(&client).await;
        registered
            .expect("startup waited for the mirror read")
            .unwrap();
        assert!(client.sources().entries.is_empty());
    }

    #[tokio::test]
    async fn mirror_stale_copy_is_repaired_without_a_target_event() {
        let fixture = ExternalFixture::new(None).await;
        // Change only the managed copy. The watcher never observes this path.
        std::fs::write(&fixture.mirrored, "proxies: []\n# stale\n").unwrap();
        assert!(fixture.client.sources().entries.is_empty());
        let revision = fixture.client.snapshot().revision();
        fixture.client.start_producers().await.unwrap();
        finish_mirror_scan(&fixture.client).await;

        assert_eq!(
            std::fs::read_to_string(&fixture.mirrored).unwrap(),
            "proxies: []\n"
        );
        assert_eq!(
            std::fs::read_to_string(&fixture.target).unwrap(),
            "proxies: []\n"
        );
        assert_eq!(fixture.client.snapshot().revision(), revision + 1);
        let sources = fixture.client.sources();
        assert_eq!(sources.entries.len(), 1);
        let status = &sources.entries[0];
        assert_eq!(status.profile.0, "ext1");
        assert_eq!(status.origin, SourceOrigin::ExternalFile);
        assert!(matches!(status.outcome, SourceOutcome::Committed { .. }));
        fixture.client.start_producers().await.unwrap();
        finish_mirror_scan(&fixture.client).await;
        assert_eq!(fixture.client.sources(), sources);
        assert_eq!(fixture.client.snapshot().revision(), revision + 1);
    }

    #[tokio::test]
    async fn mirror_without_a_managed_copy_is_synced_on_start() {
        let fixture = ExternalFixture::new(None).await;
        std::fs::remove_file(&fixture.mirrored).unwrap();

        fixture.client.start_producers().await.unwrap();

        wait_for_source(&fixture.client, "ext1", |status| {
            matches!(status.outcome, SourceOutcome::Committed { .. })
        })
        .await;
        assert_eq!(
            std::fs::read_to_string(&fixture.mirrored).unwrap(),
            "proxies: []\n"
        );
    }

    #[tokio::test]
    async fn mirror_matching_its_managed_copy_is_left_alone_on_start() {
        let fixture = ExternalFixture::new(None).await;
        let before = yaml(&fixture.client.snapshot());

        fixture.client.start_producers().await.unwrap();
        finish_mirror_scan(&fixture.client).await;

        assert!(fixture.client.sources().entries.is_empty());
        assert_eq!(yaml(&fixture.client.snapshot()), before);
    }

    #[tokio::test]
    async fn mirror_invalid_offline_edit_preserves_both_files_and_the_last_commit() {
        let fixture = ExternalFixture::new(None).await;
        let invalid = "proxies: [private-fixture-marker\n";
        std::fs::write(&fixture.target, invalid).unwrap();
        let before = yaml(&fixture.client.snapshot());
        let stored = temp_profiles_path(&fixture._dirs[0]);
        let document = std::fs::read(&stored).unwrap();
        fixture.client.start_producers().await.unwrap();
        finish_mirror_scan(&fixture.client).await;
        let sources = fixture.client.sources();
        assert_eq!(sources.entries.len(), 1);
        let status = &sources.entries[0];
        assert!(rejected_external(status));
        assert_eq!(status.health, ConvergenceHealth::Blocked);
        assert!(
            !serde_json::to_string(status)
                .unwrap()
                .contains("private-fixture-marker")
        );
        assert_eq!(yaml(&fixture.client.snapshot()), before);
        assert_eq!(std::fs::read(&stored).unwrap(), document);
        assert_eq!(std::fs::read_to_string(&fixture.target).unwrap(), invalid);
        assert_eq!(
            std::fs::read_to_string(&fixture.mirrored).unwrap(),
            "proxies: []\n"
        );
    }

    #[tokio::test]
    async fn unreadable_mirror_target_is_reported_on_start() {
        let fixture = ExternalFixture::new(None).await;
        std::fs::remove_file(&fixture.target).unwrap();

        fixture.client.start_producers().await.unwrap();

        let status = wait_for_source(&fixture.client, "ext1", |status| {
            matches!(status.outcome, SourceOutcome::Failed { .. })
        })
        .await;
        assert_eq!(status.origin, SourceOrigin::ExternalFile);
        assert!(!fixture.target.exists());
        assert_eq!(
            std::fs::read_to_string(&fixture.mirrored).unwrap(),
            "proxies: []\n"
        );
    }

    /// R4 (V33): Mirror content that fails validation is Rejected before it
    /// reaches the source transaction; the external file keeps what the user
    /// wrote and nothing is applied.
    #[tokio::test]
    async fn invalid_external_content_is_rejected_and_left_untouched() {
        let staged = Arc::new(AtomicUsize::new(0));
        let fixture =
            ExternalFixture::new(Some(refusing_materialization_port(Arc::clone(&staged)))).await;
        let before = yaml(&fixture.client.snapshot());
        fixture.client.start_producers().await.unwrap();
        finish_mirror_scan(&fixture.client).await;
        assert!(fixture.client.sources().entries.is_empty());

        std::fs::write(&fixture.target, "mode: rule\n").unwrap();
        cast(
            &fixture.client,
            ProfilesActorMessage::ExternalFileChanged {
                uid: ProfileId("ext1".into()),
            },
        );
        let status = wait_for_source(&fixture.client, "ext1", rejected_external).await;
        assert!(matches!(
            &status.outcome,
            SourceOutcome::Rejected { message, .. } if message.contains("proxies")
        ));
        assert_eq!(status.health, ConvergenceHealth::Blocked);
        assert_eq!(
            staged.load(Ordering::SeqCst),
            0,
            "invalid content never reaches the source transaction"
        );
        assert_eq!(
            std::fs::read_to_string(&fixture.target).unwrap(),
            "mode: rule\n"
        );
        assert_eq!(yaml(&fixture.client.snapshot()), before);
    }

    /// R5 (V33): valid external content that the source transaction refuses
    /// is Rejected the same way, with the external file untouched.
    #[tokio::test]
    async fn external_content_refused_by_the_source_transaction_is_rejected() {
        let staged = Arc::new(AtomicUsize::new(0));
        let fixture =
            ExternalFixture::new(Some(refusing_materialization_port(Arc::clone(&staged)))).await;
        let before = yaml(&fixture.client.snapshot());
        fixture.client.start_producers().await.unwrap();
        finish_mirror_scan(&fixture.client).await;
        assert!(fixture.client.sources().entries.is_empty());

        std::fs::write(&fixture.target, "proxies: []\n# edited\n").unwrap();
        cast(
            &fixture.client,
            ProfilesActorMessage::ExternalFileChanged {
                uid: ProfileId("ext1".into()),
            },
        );
        let status = wait_for_source(&fixture.client, "ext1", rejected_external).await;
        assert_eq!(status.health, ConvergenceHealth::Blocked);
        assert!(
            staged.load(Ordering::SeqCst) >= 1,
            "valid content reaches the source transaction before it is refused"
        );
        assert_eq!(
            std::fs::read_to_string(&fixture.target).unwrap(),
            "proxies: []\n# edited\n"
        );
        assert_eq!(yaml(&fixture.client.snapshot()), before);
    }

    async fn wait_for_external_update(client: &ProfilesClient, uid: &str) -> Arc<Profiles> {
        // A timestamp alone cannot distinguish a startup repair from a live
        // event. These fixtures add the profile after startup with no receipt.
        let receipt = wait_for_source(client, uid, |_| true).await;
        assert_eq!(receipt.origin, SourceOrigin::ExternalFile);
        assert!(
            matches!(receipt.outcome, SourceOutcome::Committed { .. }),
            "external change did not commit, health was {:?}",
            receipt.health
        );
        let snapshot = client.snapshot();
        assert!(
            snapshot.items[&ProfileId(uid.into())]
                .definition
                .source()
                .unwrap()
                .materialized()
                .updated_at
                .is_some()
        );
        snapshot
    }

    #[tokio::test]
    async fn external_mirror_change_syncs_copy_and_bumps_updated_at() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let target_dir = tempdir().unwrap();
        let target_path = target_dir.path().join("external.yaml");
        std::fs::write(&target_path, "proxies: []\n").unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = std::sync::Arc::new(ProfileFileService::new(
            paths,
            std::sync::Arc::new(NoProxyPort),
        ));
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            std::sync::Arc::new(MockSubscriptionFetcher::new()),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();
        client.start_producers().await.unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(external_item(
            "ext1",
            ExternalMode::Mirror,
            external_path(&target_path),
        ));
        client.replace(profiles).await.unwrap();
        assert!(client.sources().entries.is_empty());

        let mirrored = config_dir.path().join("profiles").join("ext1.yaml");
        // A real target edit, with no synthetic actor event or startup comparison.
        std::fs::write(&target_path, "proxies: []\n# touched\n").unwrap();

        let snapshot = wait_for_external_update(&client, "ext1").await;
        assert!(
            snapshot.items[&ProfileId("ext1".into())]
                .definition
                .source()
                .unwrap()
                .materialized()
                .updated_at
                .is_some()
        );
        let content = std::fs::read_to_string(mirrored).unwrap();
        assert!(content.contains("# touched"));
    }

    #[tokio::test]
    async fn external_symlink_change_bumps_updated_at_without_copy() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let target_dir = tempdir().unwrap();
        let target_path = target_dir.path().join("external.yaml");
        std::fs::write(&target_path, "proxies: []\n").unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = std::sync::Arc::new(ProfileFileService::new(
            paths,
            std::sync::Arc::new(NoProxyPort),
        ));
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            std::sync::Arc::new(MockSubscriptionFetcher::new()),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();
        client.start_producers().await.unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(external_item(
            "ext1",
            ExternalMode::Symlink,
            external_path(&target_path),
        ));
        client.replace(profiles).await.unwrap();
        assert!(client.sources().entries.is_empty());
        let managed = config_dir.path().join("profiles/ext1.yaml");
        assert_eq!(
            std::fs::symlink_metadata(&managed).unwrap_err().kind(),
            std::io::ErrorKind::NotFound
        );

        std::fs::write(&target_path, "proxies: []\n# touched\n").unwrap();
        wait_for_external_update(&client, "ext1").await;
        assert_eq!(
            std::fs::read_to_string(&target_path).unwrap(),
            "proxies: []\n# touched\n"
        );
        assert_eq!(
            std::fs::symlink_metadata(&managed).unwrap_err().kind(),
            std::io::ErrorKind::NotFound
        );
    }

    #[derive(Default)]
    struct ExternalCommitGate {
        checks: AtomicUsize,
        versions: std::sync::Mutex<Vec<chimera_core::state::Version>>,
    }

    #[async_trait::async_trait]
    impl crate::state::mutation::RuntimeGate for ExternalCommitGate {
        async fn check(
            &self,
            candidate: crate::state::mutation::RuntimeCandidate,
        ) -> Result<(), Arc<chimera_contracts::runtime_error::RuntimeError>> {
            assert_eq!(candidate.staged["ext1.yaml"], "proxies: []\n# touched\n");
            let crate::state::mutation::DomainChange::Profiles { candidate } = candidate.change
            else {
                panic!("external commit requires a Profiles candidate")
            };
            assert_eq!(candidate.current, Some(ProfileId("ext1".into())));
            self.checks.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn committed(
            &self,
            domain: chimera_contracts::mutation::ConfigDomain,
            version: chimera_core::state::Version,
        ) {
            assert_eq!(domain, chimera_contracts::mutation::ConfigDomain::Profiles);
            self.versions.lock().unwrap().push(version);
        }
    }

    #[tokio::test]
    async fn external_background_commit_does_not_bypass_the_mutation_participant() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let target_dir = tempdir().unwrap();
        let target_path = target_dir.path().join("external.yaml");
        std::fs::write(&target_path, "proxies: []\n").unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = std::sync::Arc::new(ProfileFileService::new(
            paths,
            std::sync::Arc::new(NoProxyPort),
        ));
        let mutations = MutationCoordinator::isolated();
        let client = test_client_new(
            mutations.clone(),
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            std::sync::Arc::new(MockSubscriptionFetcher::new()),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();
        client.start_producers().await.unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(external_item(
            "ext1",
            ExternalMode::Mirror,
            external_path(&target_path),
        ));
        profiles.set_current(Some(ProfileId("ext1".into())));
        client.replace(profiles).await.unwrap();
        assert!(client.sources().entries.is_empty());
        let gate = Arc::new(ExternalCommitGate::default());
        mutations.install_test_runtime_gate(gate.clone());

        std::fs::write(&target_path, "proxies: []\n# touched\n").unwrap();
        let snapshot = wait_for_external_update(&client, "ext1").await;
        assert_eq!(snapshot.current, Some(ProfileId("ext1".into())));
        assert!(matches!(
            &client.sources().entries[0].outcome,
            SourceOutcome::Committed {
                operation_id: Some(_),
                ..
            }
        ));
        let version = client.snapshot_handle().load().version;
        let committed = gate.versions.lock().unwrap();
        assert_eq!(committed.last(), Some(&version));
        assert_eq!(gate.checks.load(Ordering::SeqCst), committed.len());
        let content =
            std::fs::read_to_string(config_dir.path().join("profiles").join("ext1.yaml")).unwrap();
        assert!(content.contains("# touched"));
    }

    #[tokio::test]
    async fn external_watcher_smoke_mirror_real_file_event() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let target_dir = tempdir().unwrap();
        let target_path = target_dir.path().join("external.yaml");
        std::fs::write(&target_path, "proxies: []\n").unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = std::sync::Arc::new(ProfileFileService::new(
            paths,
            std::sync::Arc::new(NoProxyPort),
        ));
        let profiles_path =
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            profiles_path,
            fs.clone() as Arc<dyn ProfileFsPort>,
            std::sync::Arc::new(MockSubscriptionFetcher::new()),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();
        client.start_producers().await.unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(external_item(
            "ext1",
            ExternalMode::Mirror,
            external_path(&target_path),
        ));
        client.replace(profiles).await.unwrap();
        assert!(client.sources().entries.is_empty());

        tokio::fs::write(&target_path, "mode: rule\nproxies: []\n")
            .await
            .unwrap();

        let snapshot = wait_for_external_update(&client, "ext1").await;
        assert!(
            snapshot.items[&ProfileId("ext1".into())]
                .definition
                .source()
                .unwrap()
                .materialized()
                .updated_at
                .is_some()
        );
        let content = std::fs::read_to_string(config_dir.path().join("profiles").join("ext1.yaml"))
            .expect("real external watcher event should mirror the changed file");
        assert!(content.contains("mode: rule"));
    }

    #[tokio::test]
    async fn set_current_commits_and_reports_affects_current() {
        let (client, dir) = seeded_client().await;
        let report = client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .expect("activate cfg1");
        assert!(report.affects_current);
        assert_eq!(report.snapshot.current, Some(ProfileId("cfg1".into())));
        assert_eq!(report.snapshot.revision(), 2);

        let report = client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        assert!(!report.affects_current);
        assert_eq!(report.snapshot.revision(), 3);

        drop(client);
        let (client, _dir2) = {
            let path = temp_profiles_path(&dir);
            let client = test_client_new(
                crate::state::mutation::MutationCoordinator::isolated(),
                path,
                std::sync::Arc::new(MockProfileFsPort::new()),
                std::sync::Arc::new(MockSubscriptionFetcher::new()),
                test_materialization_port(),
            )
            .await
            .unwrap();
            (client, dir)
        };
        assert_eq!(client.snapshot().current, Some(ProfileId("cfg1".into())));
    }

    #[tokio::test]
    async fn set_current_if_none_only_activates_when_empty() {
        let (client, _dir) = seeded_client().await;

        // Empty current -> activates and reports the change.
        let report = client
            .set_current_if_none(ProfileId("cfg1".into()))
            .await
            .expect("call ok")
            .expect("activated when current was empty");
        assert!(report.affects_current);
        assert_eq!(report.snapshot.current, Some(ProfileId("cfg1".into())));

        // A current already exists -> does NOT activate (returns None) and
        // leaves the existing selection untouched.
        let skipped = client
            .set_current_if_none(ProfileId("cfg2".into()))
            .await
            .expect("call ok");
        assert!(skipped.is_none(), "must not overwrite an existing current");
        assert_eq!(client.snapshot().current, Some(ProfileId("cfg1".into())));
    }

    #[tokio::test]
    async fn set_current_rejects_missing_and_transform_targets() {
        let (client, _dir) = seeded_client().await;
        let err = client
            .set_current(Some(ProfileId("ghost".into())))
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::ValidationFailed(_)));
        let err = client
            .set_current(Some(ProfileId("ovl1".into())))
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::ValidationFailed(_)));
        assert!(client.snapshot().current.is_none());
    }

    #[tokio::test]
    async fn set_global_transforms_validates_kind_and_reports_change() {
        let (client, _dir) = seeded_client().await;
        let report = client
            .set_global_transforms(vec![ProfileId("ovl1".into())])
            .await
            .expect("set transforms");
        assert!(report.affects_current);

        let err = client
            .set_global_transforms(vec![ProfileId("cfg1".into())])
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::ValidationFailed(_)));
    }

    #[tokio::test]
    async fn set_valid_fields_commits_and_always_affects_current() {
        let (client, _dir) = seeded_client().await;
        let report = client
            .set_valid_fields(vec!["dns".into(), "tun".into()])
            .await
            .expect("set valid fields");
        assert!(
            report.affects_current,
            "whitelist change must trigger rebuild"
        );
        assert_eq!(
            report.snapshot.valid,
            vec!["dns".to_string(), "tun".to_string()]
        );
    }

    #[tokio::test]
    async fn add_generates_uid_canonical_path_and_writes_initial_file() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            Arc::new(MockSubscriptionFetcher::new()),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();

        let report = client
            .add(
                NewProfileRequest {
                    metadata: ProfileMetadata {
                        name: "New".into(),
                        desc: None,
                        custom_name: true,
                    },
                    definition: file_config_item("placeholder").definition,
                    folder: None,
                },
                Some("proxies: []\n".to_string()),
            )
            .await
            .expect("add should succeed");

        assert!(!report.affects_current);
        assert!(report.degradations.is_empty());
        let created = report
            .created
            .clone()
            .expect("add must report the server-generated uid");
        assert!(report.snapshot.items.contains_key(&created));
        let snapshot = report.snapshot;
        assert_eq!(snapshot.items.len(), 1);
        let (uid, item) = snapshot.items.first().unwrap();
        assert!(uid.0.starts_with('c'), "config uid prefixed with c: {uid}");
        let file = item
            .definition
            .source()
            .unwrap()
            .materialized()
            .file
            .as_str();
        assert_eq!(file, format!("{uid}.yaml"));
        assert_eq!(
            std::fs::read_to_string(config_dir.path().join("profiles").join(file)).unwrap(),
            "proxies: []\n"
        );
    }

    #[tokio::test]
    async fn add_promotion_failure_rolls_back_before_reporting_created() {
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            failing_state_promote_materialization_port(),
        )
        .await
        .unwrap();

        let err = client
            .add(
                NewProfileRequest {
                    metadata: file_config_item("placeholder").metadata,
                    definition: file_config_item("placeholder").definition,
                    folder: None,
                },
                Some("proxies: []\n".to_string()),
            )
            .await
            .expect_err("promote failure must fail Add");
        assert!(matches!(err, ProfilesError::SourceTransaction { .. }));
        assert!(client.snapshot().items.is_empty());
    }

    /// Promotion is before the source CAS: losing the config directory while
    /// promoting must not make a forward source snapshot visible.
    #[tokio::test]
    async fn add_promote_failure_never_publishes_source_when_config_directory_disappears() {
        let root = tempdir().unwrap();
        let live = root.path().join("live");
        std::fs::create_dir(&live).unwrap();
        let profiles_path =
            Utf8PathBuf::from_path_buf(live.join("profiles.yaml")).expect("utf-8 temp path");
        let dead = root.path().join("dead");
        let durable_forward = dead.join("profiles.yaml");

        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("state".into())));
        let live_for_promote = live.clone();
        let dead_for_promote = dead.clone();
        materialization.expect_promote().returning(move |_| {
            // Simulate losing the config directory before the source CAS.
            std::fs::rename(&live_for_promote, &dead_for_promote)
                .expect("move profiles parent aside before source CAS");
            Err(anyhow::anyhow!("disk full"))
        });
        let compensate_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        {
            let compensate_calls = Arc::clone(&compensate_calls);
            materialization.expect_compensate().returning(move |_| {
                compensate_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            });
        }

        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            profiles_path,
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();

        let error = client
            .add(add_placeholder_request(), Some("proxies: []\n".into()))
            .await
            .expect_err("promotion failure must reject before the source CAS");
        assert!(matches!(error, ProfilesError::SourceTransaction { .. }));
        assert!(client.snapshot().items.is_empty());
        assert!(
            !durable_forward.exists(),
            "no source was persisted before promotion"
        );
        assert_eq!(
            compensate_calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
    }

    #[tokio::test]
    async fn add_prepare_failure_has_zero_commit() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        let promote_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let compensate_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Err(anyhow::anyhow!("staging refused")));
        {
            let promote_calls = Arc::clone(&promote_calls);
            materialization.expect_promote().returning(move |_| {
                promote_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            });
        }
        {
            let compensate_calls = Arc::clone(&compensate_calls);
            materialization.expect_compensate().returning(move |_| {
                compensate_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            });
        }

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();

        let err = client
            .add(add_placeholder_request(), Some("proxies: []\n".into()))
            .await
            .expect_err("prepare failure must fail Add");
        let message = err.to_string();
        assert!(
            matches!(err, ProfilesError::Materialization(_))
                && message.contains("prepare materialization"),
            "prepare-phase failure expected, got: {message}"
        );
        assert!(client.snapshot().items.is_empty());
        assert_eq!(promote_calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            compensate_calls.load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }

    #[tokio::test]
    async fn add_promote_and_compensate_failure_reports_compound_error() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("state".into())));
        materialization
            .expect_promote()
            .returning(|_| Err(anyhow::anyhow!("disk full")));
        let compensate_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        {
            let compensate_calls = Arc::clone(&compensate_calls);
            materialization.expect_compensate().returning(move |_| {
                compensate_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Err(anyhow::anyhow!("cannot restore"))
            });
        }

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();

        let err = client
            .add(add_placeholder_request(), Some("proxies: []\n".into()))
            .await
            .expect_err("compound materialization failure");
        let message = err.to_string();
        assert!(
            message.contains("disk full") && message.contains("cannot restore"),
            "compound error must mention promotion and compensate failures: {message}"
        );
        assert_eq!(
            compensate_calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert!(client.snapshot().items.is_empty());
    }

    #[tokio::test]
    async fn add_complete_failure_returns_committed_degradation() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("state".into())));
        materialization.expect_promote().returning(|_| Ok(()));
        materialization
            .expect_complete()
            .returning(|_| Err(anyhow::anyhow!("journal stuck")));

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();

        let report = client
            .add(add_placeholder_request(), Some("proxies: []\n".into()))
            .await
            .expect("complete failure is committed-degraded");
        assert!(report.created.is_some());
        assert_eq!(report.snapshot.items.len(), 1);
        let created = report.created.clone().unwrap();
        assert!(
            client.snapshot().items.contains_key(&created),
            "complete degradation must leave the committed item durable"
        );
        assert_eq!(report.degradations.len(), 1);
        assert_eq!(
            report.degradations[0].phase,
            ProfileDegradationPhase::Reconcile
        );
        assert_eq!(
            report.degradations[0].code,
            ProfileDegradationCode::MaterializationDeferred
        );
        assert!(report.degradations[0].code.retryable());
    }

    #[tokio::test]
    async fn replace_definition_prepare_cleanup_failure_compensates_new_and_preserves_old() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("new".into())));
        materialization
            .expect_prepare_cleanup()
            .returning(|_, _| Err(anyhow::anyhow!("cleanup journal refused")));
        let compensate_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        {
            let compensate_calls = Arc::clone(&compensate_calls);
            materialization.expect_compensate().returning(move |_| {
                compensate_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            });
        }

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(file_config_item("cfg2"));
        client.replace(profiles).await.unwrap();

        let err = client
            .replace_definition(ProfileId("cfg2".into()), kind_switch_script_definition())
            .await
            .expect_err("prepare-cleanup failure must fail ReplaceDefinition");
        assert!(matches!(err, ProfilesError::Materialization(_)));
        assert_eq!(
            compensate_calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        let snapshot = client.snapshot();
        let item = &snapshot.items[&ProfileId("cfg2".into())];
        match &item.definition {
            ProfileDefinition::Config { config } => {
                assert_eq!(
                    config.source().unwrap().materialized().file.as_str(),
                    "cfg2.yaml"
                );
            }
            other => panic!("old definition must be preserved, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn replace_definition_promote_failure_cancels_cleanup_and_rolls_back() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("new".into())));
        materialization
            .expect_prepare_cleanup()
            .returning(|_, _| Ok(PreparedCleanup::new("old".into())));
        materialization
            .expect_promote()
            .returning(|_| Err(anyhow::anyhow!("disk full")));
        let cancel_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let compensate_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        {
            let cancel_calls = Arc::clone(&cancel_calls);
            materialization.expect_cancel_cleanup().returning(move |_| {
                cancel_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            });
        }
        {
            let compensate_calls = Arc::clone(&compensate_calls);
            materialization.expect_compensate().returning(move |_| {
                compensate_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            });
        }

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(file_config_item("cfg2"));
        client.replace(profiles).await.unwrap();

        let err = client
            .replace_definition(ProfileId("cfg2".into()), kind_switch_script_definition())
            .await
            .expect_err("promote failure must roll back ReplaceDefinition");
        assert!(matches!(err, ProfilesError::SourceTransaction { .. }));
        assert_eq!(cancel_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            compensate_calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        let snapshot = client.snapshot();
        let item = &snapshot.items[&ProfileId("cfg2".into())];
        match &item.definition {
            ProfileDefinition::Config { config } => {
                assert_eq!(
                    config.source().unwrap().materialized().file.as_str(),
                    "cfg2.yaml"
                );
            }
            other => panic!("old definition must be restored, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn refresh_promote_failure_compensates_without_advancing_metadata() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("file".into())));
        materialization
            .expect_promote()
            .returning(|_| Err(anyhow::anyhow!("disk full")));
        let compensate_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        {
            let compensate_calls = Arc::clone(&compensate_calls);
            materialization.expect_compensate().returning(move |_| {
                compensate_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            });
        }

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(ok_fetch("proxies: []\n")),
            Arc::new(materialization),
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        client.replace(profiles).await.unwrap();

        let err = client
            .refresh(ProfileId("r1".into()), None)
            .await
            .expect_err("refresh promote failure");
        assert!(matches!(err, ProfilesError::SourceTransaction { .. }));
        assert_eq!(
            compensate_calls.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        let snapshot = client.snapshot();
        let source = snapshot.items[&ProfileId("r1".into())]
            .definition
            .source()
            .unwrap();
        assert!(source.materialized().updated_at.is_none());
    }

    #[tokio::test]
    async fn refresh_complete_failure_commits_with_degradation() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_file_first()
            .returning(|_, _, _| Ok(PreparedMaterialization::new("file".into())));
        materialization.expect_promote().returning(|_| Ok(()));
        materialization
            .expect_complete()
            .returning(|_| Err(anyhow::anyhow!("journal stuck")));

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(ok_fetch("proxies: []\n")),
            Arc::new(materialization),
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        client.replace(profiles).await.unwrap();

        let report = client
            .refresh(ProfileId("r1".into()), None)
            .await
            .expect("complete failure is committed-degraded");
        assert_eq!(report.degradations.len(), 1);
        assert_eq!(
            report.degradations[0].phase,
            ProfileDegradationPhase::Reconcile
        );
        assert_eq!(
            report.degradations[0].code,
            ProfileDegradationCode::MaterializationDeferred
        );
        assert!(report.degradations[0].code.retryable());
        assert!(
            report.snapshot.items[&ProfileId("r1".into())]
                .definition
                .source()
                .unwrap()
                .materialized()
                .updated_at
                .is_some()
        );
    }

    #[tokio::test]
    async fn delete_prepare_failure_preserves_item() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_cleanup()
            .returning(|_, _| Err(anyhow::anyhow!("cleanup journal refused")));

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();
        client.replace(seeded_profiles()).await.unwrap();

        let err = client
            .delete(ProfileId("cfg2".into()))
            .await
            .expect_err("prepare-cleanup failure must fail Delete");
        assert!(matches!(err, ProfilesError::Materialization(_)));
        assert!(
            client
                .snapshot()
                .items
                .contains_key(&ProfileId("cfg2".into()))
        );
    }

    #[tokio::test]
    async fn delete_activate_failure_commits_deletion_with_cleanup_degradation() {
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization
            .expect_prepare_cleanup()
            .returning(|_, _| Ok(PreparedCleanup::new("cleanup".into())));
        materialization
            .expect_activate_cleanup()
            .returning(|_| Err(anyhow::anyhow!("activate refused")));
        let retry_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        {
            let retry_calls = Arc::clone(&retry_calls);
            materialization
                .expect_retry_cleanup()
                .returning(move |_, _| {
                    retry_calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok(CleanupOutcome::Removed)
                });
        }

        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();
        client.replace(seeded_profiles()).await.unwrap();

        let report = client
            .delete(ProfileId("cfg2".into()))
            .await
            .expect("activate failure is committed-degraded");
        assert!(
            report
                .snapshot
                .items
                .get(&ProfileId("cfg2".into()))
                .is_none()
        );
        assert_eq!(report.degradations.len(), 1);
        assert_eq!(
            report.degradations[0].phase,
            ProfileDegradationPhase::Cleanup
        );
        assert_eq!(
            report.degradations[0].code,
            ProfileDegradationCode::CleanupDeferred
        );
        assert_eq!(retry_calls.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn caller_aborted_refresh_eventually_settles_and_does_not_leave_pending_stuck() {
        let (started, started_rx) = tokio::sync::oneshot::channel();
        let (allow_wait, allow_wait_rx) = tokio::sync::oneshot::channel();
        let release_fetch = Arc::new(tokio::sync::Notify::new());
        let holds_remaining = Arc::new(std::sync::atomic::AtomicUsize::new(1));
        struct FirstHoldFetcher {
            started: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
            allow_wait: std::sync::Mutex<Option<tokio::sync::oneshot::Receiver<()>>>,
            release: Arc<tokio::sync::Notify>,
            holds_remaining: Arc<std::sync::atomic::AtomicUsize>,
        }
        #[async_trait::async_trait]
        impl SubscriptionFetcher for FirstHoldFetcher {
            async fn fetch(
                &self,
                _url: &url::Url,
                _options: &RemoteProfileOptions,
            ) -> anyhow::Result<FetchedSubscription> {
                let should_hold = self
                    .holds_remaining
                    .fetch_update(
                        std::sync::atomic::Ordering::SeqCst,
                        std::sync::atomic::Ordering::SeqCst,
                        |n| n.checked_sub(1),
                    )
                    .map(|prev| prev == 1)
                    .unwrap_or(false);
                if should_hold {
                    if let Some(started) = self.started.lock().unwrap().take() {
                        let _ = started.send(());
                    }
                    let allow_wait = self.allow_wait.lock().unwrap().take();
                    if let Some(allow_wait) = allow_wait {
                        let _ = allow_wait.await;
                    }
                    self.release.notified().await;
                }
                Ok(FetchedSubscription {
                    content: "proxies: []\n".into(),
                    filename: None,
                    subscription: SubscriptionInfo {
                        upload: Some(1),
                        ..Default::default()
                    },
                    suggested_update_interval_minutes: None,

                    content_type: None,
                    file_name: None,
                })
            }
        }
        let fetcher = FirstHoldFetcher {
            started: std::sync::Mutex::new(Some(started)),
            allow_wait: std::sync::Mutex::new(Some(allow_wait_rx)),
            release: Arc::clone(&release_fetch),
            holds_remaining,
        };
        let (client, _dir) =
            remote_seeded_client_with_fetcher(MockProfileFsPort::new(), Arc::new(fetcher)).await;

        let refresh_client = client.clone();
        let pending =
            tokio::spawn(async move { refresh_client.refresh(ProfileId("r1".into()), None).await });
        started_rx.await.unwrap();
        pending.abort();
        let join_err = pending.await.expect_err("aborted refresh join must fail");
        assert!(
            join_err.is_cancelled(),
            "caller-aborted refresh must cancel the waiting call future"
        );

        // Release before allowing fetch to register, proving the one-shot permit is retained.
        release_fetch.notify_one();
        allow_wait.send(()).unwrap();

        // Observe the owned job without repeatedly submitting refresh requests.
        // The job finishes only after CommitRefreshed has settled its actor call.
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let active_count = client
                .profile_sync_status(ProfileId("r1".into()))
                .await
                .unwrap()
                .active
                .len();
            if active_count == 0 {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "aborted refresh job remained active ({active_count} active run(s))"
            );
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }

        let report = client
            .refresh(ProfileId("r1".into()), None)
            .await
            .expect("subsequent refresh must succeed after the aborted job settles");
        assert!(
            report.snapshot.items[&ProfileId("r1".into())]
                .definition
                .source()
                .unwrap()
                .materialized()
                .updated_at
                .is_some()
        );
    }

    #[tokio::test]
    async fn add_success_leaves_no_materialization_staging_leftovers() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            Arc::new(MockSubscriptionFetcher::new()),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();

        let report = client
            .add(add_placeholder_request(), Some("proxies: []\n".into()))
            .await
            .expect("add success");
        assert!(report.degradations.is_empty());
        let created = report.created.expect("created uid");
        let file = report.snapshot.items[&created]
            .definition
            .source()
            .unwrap()
            .materialized()
            .file
            .as_str();
        assert_eq!(
            std::fs::read_to_string(config_dir.path().join("profiles").join(file)).unwrap(),
            "proxies: []\n"
        );
        assert_no_materialization_artifact_files(config_dir.path());
    }

    #[tokio::test]
    async fn refresh_persist_failure_restores_previous_materialized_bytes() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
        let profiles_path =
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            profiles_path.clone(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            Arc::new(ok_fetch("proxies:\n  - name: new\n")),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        client.replace(profiles).await.unwrap();
        let path = ManagedProfilePath::new("r1.yaml").unwrap();
        fs.write_atomic(&path, "proxies:\n  - name: old\n").unwrap();

        std::fs::remove_file(&profiles_path).unwrap();
        std::fs::create_dir(&profiles_path).unwrap();
        assert!(matches!(
            client.refresh(ProfileId("r1".into()), None).await,
            Err(ProfilesError::SourceTransaction { .. })
        ));
        assert_eq!(
            fs.read(&path).unwrap(),
            "proxies:\n  - name: old\n",
            "file-first compensation must restore old bytes after metadata CAS failure"
        );
    }

    #[tokio::test]
    async fn add_script_transform_uses_runtime_extension() {
        let (client, _dir) = test_client_with(MockProfileFsPort::new()).await;
        let mut item = overlay_item("placeholder");
        item.definition = ProfileDefinition::Transform {
            transform: TransformDefinition::Script(ScriptTransform {
                options: Default::default(),
                source: overlay_item("p").definition.source().unwrap().clone(),
                runtime: ScriptRuntime::Lua,
            }),
        };
        let report = client
            .add(
                NewProfileRequest {
                    metadata: item.metadata.clone(),
                    definition: item.definition,
                    folder: None,
                },
                Some("-- lua".to_string()),
            )
            .await
            .unwrap();
        let (uid, _) = report.snapshot.items.first().unwrap();
        assert!(uid.0.starts_with('t'), "transform uid prefixed with t");
    }

    #[tokio::test]
    async fn delete_enforces_reference_protection() {
        let (client, _dir) = seeded_client().await;
        client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        let err = client.delete(ProfileId("cfg1".into())).await.unwrap_err();
        assert!(matches!(err, ProfilesError::ProfileInUse { .. }));

        client
            .set_global_transforms(vec![ProfileId("ovl1".into())])
            .await
            .unwrap();
        let err = client.delete(ProfileId("ovl1".into())).await.unwrap_err();
        assert!(matches!(err, ProfilesError::ProfileInUse { .. }));

        let err = client.delete(ProfileId("ghost".into())).await.unwrap_err();
        assert!(matches!(err, ProfilesError::ProfileNotFound(_)));
    }

    #[tokio::test]
    async fn delete_unreferenced_managed_profile_removes_file() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            Arc::new(MockSubscriptionFetcher::new()),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(file_config_item("cfg2"));
        client.replace(profiles).await.unwrap();
        let path = ManagedProfilePath::new("cfg2.yaml").unwrap();
        fs.write_atomic(&path, "proxies: []\n").unwrap();

        let report = client
            .delete(ProfileId("cfg2".into()))
            .await
            .expect("delete cfg2");
        assert!(!report.affects_current);
        assert!(
            report
                .snapshot
                .items
                .get(&ProfileId("cfg2".into()))
                .is_none()
        );
        assert!(
            fs.read(&path).is_err(),
            "cleanup must remove the managed file"
        );
    }

    #[tokio::test]
    async fn delete_cleanup_failure_degrades_to_warning() {
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            failing_cleanup_materialization_port(),
        )
        .await
        .unwrap();
        client.replace(seeded_profiles()).await.unwrap();
        let report = client
            .delete(ProfileId("cfg2".into()))
            .await
            .expect("delete commits anyway");
        assert_eq!(report.degradations.len(), 1);
        assert!(
            report
                .snapshot
                .items
                .get(&ProfileId("cfg2".into()))
                .is_none()
        );
    }

    #[tokio::test]
    async fn proxy_group_layout_is_profile_scoped_persisted_and_not_a_runtime_change() {
        use chimera_config::profile::{ProxyGroupFolder, ProxyGroupLayout};

        let (client, dir) = seeded_client().await;
        let before = client.snapshot().revision();
        let layout = ProxyGroupLayout {
            ungrouped: vec!["Auto".into()],
            folders: vec![ProxyGroupFolder {
                id: FolderId("f1".into()),
                name: "Streaming".into(),
                members: vec!["Netflix".into()],
            }],
        };
        let report = client
            .set_proxy_group_layout(ProfileId("cfg1".into()), layout.clone())
            .await
            .unwrap();
        assert_eq!(report.snapshot.revision(), before + 1);
        assert!(!report.affects_current);
        assert_eq!(
            report
                .snapshot
                .proxy_group_layouts
                .get(&ProfileId("cfg1".into())),
            Some(&layout),
        );
        assert!(
            report
                .snapshot
                .proxy_group_layouts
                .get(&ProfileId("cfg2".into()))
                .is_none()
        );

        let persisted: Profiles =
            serde_yaml_ng::from_slice(&std::fs::read(temp_profiles_path(&dir)).unwrap()).unwrap();
        assert_eq!(
            persisted.proxy_group_layouts,
            report.snapshot.proxy_group_layouts
        );

        let empty = client
            .set_proxy_group_layout(ProfileId("cfg1".into()), ProxyGroupLayout::default())
            .await
            .unwrap();
        assert_eq!(empty.snapshot.revision(), before + 2);
        assert!(
            !empty
                .snapshot
                .proxy_group_layouts
                .contains_key(&ProfileId("cfg1".into()))
        );
    }

    #[tokio::test]
    async fn create_proxy_group_folder_moves_members_once_and_rejects_invalid_profiles() {
        use chimera_config::profile::{ProxyGroupFolder, ProxyGroupLayout};

        let (client, dir) = seeded_client().await;
        client
            .set_proxy_group_layout(
                ProfileId("cfg1".into()),
                ProxyGroupLayout {
                    ungrouped: vec!["Auto".into(), "Netflix".into()],
                    folders: vec![ProxyGroupFolder {
                        id: FolderId("f1".into()),
                        name: "Old".into(),
                        members: vec!["JP".into()],
                    }],
                },
            )
            .await
            .unwrap();
        let before = client.snapshot().revision();
        let (report, folder_id) = client
            .create_proxy_group_folder(
                ProfileId("cfg1".into()),
                "Streaming".into(),
                vec!["Netflix".into(), "JP".into()],
            )
            .await
            .unwrap();
        assert!(folder_id.0.starts_with('f'));
        assert_ne!(folder_id, FolderId("f1".into()));
        assert_eq!(report.snapshot.revision(), before + 1);
        assert!(!report.affects_current);
        let current = &report.snapshot.proxy_group_layouts[&ProfileId("cfg1".into())];
        assert_eq!(current.ungrouped, vec!["Auto"]);
        assert!(current.folders[0].members.is_empty());
        assert_eq!(current.folders[1].members, vec!["Netflix", "JP"]);

        let committed = std::fs::read(temp_profiles_path(&dir)).unwrap();
        for uid in ["missing", "ovl1"] {
            let error = client
                .create_proxy_group_folder(
                    ProfileId(uid.into()),
                    "Rejected".into(),
                    vec!["Proxy".into()],
                )
                .await
                .unwrap_err();
            assert!(matches!(error, ProfilesError::ValidationFailed(_)));
            assert_eq!(client.snapshot().revision(), before + 1);
            assert_eq!(std::fs::read(temp_profiles_path(&dir)).unwrap(), committed);
        }
    }

    fn test_folder(
        folder: &str,
        name: &str,
        members: &[&str],
    ) -> chimera_config::profile::ProfileFolder {
        chimera_config::profile::ProfileFolder {
            id: FolderId(folder.into()),
            name: name.into(),
            members: members.iter().map(|uid| ProfileId((*uid).into())).collect(),
        }
    }

    fn profile_order(profiles: &Profiles) -> Vec<&str> {
        profiles.items.keys().map(|uid| uid.0.as_str()).collect()
    }

    #[test]
    fn legacy_new_profile_request_without_folder_defaults_to_no_folder() {
        let item = file_config_item("legacy");
        // Serialize existing metadata/definition rather than requiring the old
        // client to know the new folder property.
        let input = serde_json::json!({
            "metadata": item.metadata,
            "definition": item.definition,
        });
        let decoded: NewProfileRequest = serde_json::from_value(input).unwrap();
        assert_eq!(decoded.folder, None);
    }

    #[tokio::test]
    async fn add_joins_requested_folder_in_same_commit_and_persists() {
        let (client, dir) = seeded_client().await;
        client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Work", &["cfg1"])],
                ungrouped: vec![ProfileId("cfg2".into())],
            })
            .await
            .unwrap();
        let before = client.snapshot().revision();
        let mut request = add_placeholder_request();
        request.folder = Some(FolderId("f1".into()));
        let report = client
            .add(request, Some("proxies: []\n".into()))
            .await
            .unwrap();
        let uid = report.created.expect("new Config UID");
        assert_eq!(report.snapshot.revision(), before + 1);
        assert_eq!(
            report.snapshot.folders[0].members,
            vec![ProfileId("cfg1".into()), uid.clone()]
        );
        assert!(report.snapshot.validate().is_ok());
        let file = std::fs::read_to_string(temp_profiles_path(&dir)).unwrap();
        assert!(file.contains(&uid.0), "{file}");
        let recovered: Profiles = serde_yaml_ng::from_str(&file).unwrap();
        assert_eq!(recovered.folders, report.snapshot.folders);
    }

    #[tokio::test]
    async fn add_to_missing_folder_has_no_commit_or_new_file() {
        let (client, dir) = seeded_client().await;
        let before = client.snapshot();
        let original = std::fs::read(temp_profiles_path(&dir)).unwrap();
        let mut request = add_placeholder_request();
        request.folder = Some(FolderId("missing".into()));
        let error = client
            .add(request, Some("proxies: []\n".into()))
            .await
            .unwrap_err();
        assert!(matches!(error, ProfilesError::ValidationFailed(ref errors)
            if errors.iter().any(|item| matches!(item,
                chimera_config::profile::ProfileValidationError::FolderNotFound { .. }))));
        let after = client.snapshot();
        assert_eq!(after.revision(), before.revision());
        assert_eq!(after.items.len(), before.items.len());
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).unwrap(), original);
    }

    #[tokio::test]
    async fn add_transform_into_folder_fails_atomically() {
        let (client, dir) = seeded_client().await;
        client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Work", &[])],
                ungrouped: vec![ProfileId("cfg1".into()), ProfileId("cfg2".into())],
            })
            .await
            .unwrap();
        let original = std::fs::read(temp_profiles_path(&dir)).unwrap();
        let mut request = add_placeholder_request();
        request.definition = overlay_item("placeholder").definition;
        request.folder = Some(FolderId("f1".into()));
        assert!(matches!(
            client.add(request, Some("rules: []\n".into())).await,
            Err(ProfilesError::ValidationFailed(_))
        ));
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).unwrap(), original);
    }

    #[tokio::test]
    async fn set_layout_commits_folders_and_order_in_one_revision_and_persists() {
        let (client, dir) = seeded_client().await;
        let before = client.snapshot().revision();
        let report = client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Work", &["cfg2", "cfg1"])],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        assert_eq!(report.snapshot.revision(), before + 1);
        assert_eq!(
            report.snapshot.folders,
            vec![test_folder("f1", "Work", &["cfg2", "cfg1"])]
        );
        assert_eq!(
            profile_order(&report.snapshot),
            vec!["cfg2", "cfg1", "ovl1"]
        );
        assert!(!report.affects_current);
        assert_eq!(client.snapshot().revision(), report.snapshot.revision());
        let written = std::fs::read_to_string(temp_profiles_path(&dir)).unwrap();
        assert!(written.contains("folders:"), "{written}");
        let reloaded: Profiles = serde_yaml_ng::from_str(&written).unwrap();
        assert_eq!(reloaded.folders, report.snapshot.folders);
        assert_eq!(profile_order(&reloaded), profile_order(&report.snapshot));
    }

    #[tokio::test]
    async fn set_layout_rejects_invalid_candidates_without_writing() {
        let (client, dir) = seeded_client().await;
        let before = client.snapshot();
        let persisted = std::fs::read(temp_profiles_path(&dir)).unwrap();
        for layout in [
            ProfileLayout {
                folders: vec![test_folder("f1", "Work", &["cfg1"])],
                ungrouped: vec![],
            },
            ProfileLayout {
                folders: vec![test_folder("f1", "Work", &["cfg1", "cfg1"])],
                ungrouped: vec![ProfileId("cfg2".into())],
            },
            ProfileLayout {
                folders: vec![test_folder("f1", "Work", &["ovl1"])],
                ungrouped: vec![ProfileId("cfg1".into()), ProfileId("cfg2".into())],
            },
            ProfileLayout {
                folders: vec![test_folder("f1", " ", &[])],
                ungrouped: vec![ProfileId("cfg1".into()), ProfileId("cfg2".into())],
            },
            ProfileLayout {
                folders: vec![],
                ungrouped: vec![
                    ProfileId("cfg1".into()),
                    ProfileId("cfg2".into()),
                    ProfileId("ghost".into()),
                ],
            },
        ] {
            let error = client.set_layout(layout).await.unwrap_err();
            assert!(
                matches!(error, ProfilesError::ValidationFailed(_)),
                "{error:?}"
            );
            let now = client.snapshot();
            assert_eq!(now.revision(), before.revision());
            assert_eq!(now.folders, before.folders);
            assert_eq!(profile_order(&now), profile_order(&before));
            assert_eq!(std::fs::read(temp_profiles_path(&dir)).unwrap(), persisted);
        }
    }

    #[tokio::test]
    async fn set_layout_moves_members_between_existing_folders_in_one_commit() {
        let (client, _dir) = seeded_client().await;
        client
            .set_layout(ProfileLayout {
                folders: vec![
                    test_folder("f1", "A", &["cfg1"]),
                    test_folder("f2", "B", &["cfg2"]),
                ],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        let before = client.snapshot().revision();
        let report = client
            .set_layout(ProfileLayout {
                folders: vec![
                    test_folder("f1", "A", &[]),
                    test_folder("f2", "B", &["cfg2", "cfg1"]),
                ],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        assert_eq!(report.snapshot.revision(), before + 1);
        assert_eq!(
            profile_order(&report.snapshot),
            vec!["cfg2", "cfg1", "ovl1"]
        );
        assert_eq!(
            report.snapshot.folders[1].members,
            vec![ProfileId("cfg2".into()), ProfileId("cfg1".into())]
        );
    }

    #[tokio::test]
    async fn create_folder_moves_members_out_of_old_folder_and_commits_once() {
        let (client, _dir) = seeded_client().await;
        client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Old", &["cfg1", "cfg2"])],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        let before = client.snapshot().revision();
        let (report, minted_id) = client
            .create_folder("New".into(), vec![ProfileId("cfg2".into())])
            .await
            .unwrap();
        assert_eq!(report.snapshot.revision(), before + 1);
        assert!(minted_id.0.starts_with('f'));
        assert_ne!(minted_id, FolderId("f1".into()));
        assert_eq!(
            report.snapshot.folders,
            vec![
                test_folder("f1", "Old", &["cfg1"]),
                test_folder(&minted_id.0, "New", &["cfg2"]),
            ]
        );
        assert_eq!(
            profile_order(&report.snapshot),
            vec!["cfg1", "cfg2", "ovl1"]
        );
        assert!(!report.affects_current);
    }

    #[tokio::test]
    async fn create_folder_rejects_invalid_names_and_members_without_committing() {
        let (client, dir) = seeded_client().await;
        let before = client.snapshot();
        let stored = std::fs::read(temp_profiles_path(&dir)).unwrap();
        for (name, members) in [
            ("  ", vec![ProfileId("cfg1".into())]),
            ("Bad", vec![ProfileId("ovl1".into())]),
            ("Bad", vec![ProfileId("ghost".into())]),
            (
                "Bad",
                vec![ProfileId("cfg1".into()), ProfileId("cfg1".into())],
            ),
        ] {
            let error = client
                .create_folder(name.into(), members)
                .await
                .unwrap_err();
            assert!(
                matches!(error, ProfilesError::ValidationFailed(_)),
                "{error:?}"
            );
            assert_eq!(client.snapshot().revision(), before.revision());
            assert_eq!(client.snapshot().folders, before.folders);
            assert_eq!(std::fs::read(temp_profiles_path(&dir)).unwrap(), stored);
        }
    }

    #[tokio::test]
    async fn delete_config_removes_folder_member_without_deleting_folder() {
        let (client, _dir) = seeded_client().await;
        client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Work", &["cfg1", "cfg2"])],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        client
            .set_proxy_group_layout(
                ProfileId("cfg1".into()),
                ProxyGroupLayout {
                    folders: vec![],
                    ungrouped: vec!["Proxy".into()],
                },
            )
            .await
            .unwrap();
        let report = client.delete(ProfileId("cfg1".into())).await.unwrap();
        assert_eq!(
            report.snapshot.folders,
            vec![test_folder("f1", "Work", &["cfg2"])]
        );
        assert!(
            !report
                .snapshot
                .proxy_group_layouts
                .contains_key(&ProfileId("cfg1".into()))
        );
        assert!(report.snapshot.validate().is_ok());
    }

    #[tokio::test]
    async fn old_reorder_api_preserves_folder_metadata_and_new_layout_can_restore_order() {
        let (client, _dir) = seeded_client().await;
        client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Work", &["cfg1", "cfg2"])],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        let report = client
            .reorder(ReorderOp::ByList(vec![
                ProfileId("ovl1".into()),
                ProfileId("cfg2".into()),
                ProfileId("cfg1".into()),
            ]))
            .await
            .unwrap();
        assert_eq!(
            profile_order(&report.snapshot),
            vec!["ovl1", "cfg2", "cfg1"]
        );
        assert_eq!(
            report.snapshot.folders,
            vec![test_folder("f1", "Work", &["cfg1", "cfg2"])]
        );
        let report = client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Work", &["cfg2", "cfg1"])],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        assert_eq!(
            profile_order(&report.snapshot),
            vec!["cfg2", "cfg1", "ovl1"]
        );
    }

    #[tokio::test]
    async fn reorder_move_and_by_list() {
        let (client, dir) = seeded_client().await;
        let report = client
            .reorder(ReorderOp::Move {
                active: ProfileId("cfg2".into()),
                over: ProfileId("cfg1".into()),
            })
            .await
            .unwrap();
        assert!(!report.affects_current);
        let uids: Vec<_> = report.snapshot.items.keys().map(|u| u.0.clone()).collect();
        assert_eq!(uids, vec!["cfg2", "cfg1", "ovl1"]);

        let report = client
            .reorder(ReorderOp::ByList(vec![
                ProfileId("ovl1".into()),
                ProfileId("cfg1".into()),
                ProfileId("cfg2".into()),
            ]))
            .await
            .unwrap();
        let uids: Vec<_> = report.snapshot.items.keys().map(|u| u.0.clone()).collect();
        assert_eq!(uids, vec!["ovl1", "cfg1", "cfg2"]);

        let before = client.snapshot();
        let persisted = std::fs::read(temp_profiles_path(&dir)).unwrap();
        let err = client
            .reorder(ReorderOp::ByList(vec![ProfileId("cfg1".into())]))
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            ProfilesError::ReorderListSizeMismatch {
                expected: 3,
                got: 1
            }
        ));

        let err = client
            .reorder(ReorderOp::ByList(vec![
                ProfileId("cfg1".into()),
                ProfileId("cfg1".into()),
                ProfileId("ovl1".into()),
            ]))
            .await
            .unwrap_err();
        assert!(
            matches!(err, ProfilesError::ReorderListDuplicate { uid } if uid == ProfileId("cfg1".into()))
        );
        assert_eq!(client.snapshot().revision(), before.revision());
        assert_eq!(profile_order(&client.snapshot()), profile_order(&before));
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).unwrap(), persisted);
    }

    #[tokio::test]
    async fn metadata_and_order_commit_source_only_while_active_changes_request_runtime_reconcile()
    {
        let (client, dir) = seeded_client().await;
        let selected = client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        assert!(
            selected.receipt.operation_id.is_some(),
            "explicit activation must notify the committed-target reconciler"
        );
        let initial_version = selected.receipt.source_version;
        let reselected = client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        assert!(
            reselected.receipt.operation_id.is_some(),
            "reselecting the same active profile must request runtime reconciliation"
        );

        let mut patch = ProfileMetadata::new_empty_patch();
        patch.name = Some("Active but renamed".into());
        let metadata = client
            .patch_metadata(ProfileId("cfg1".into()), patch)
            .await
            .unwrap();
        assert_eq!(
            metadata.receipt.runtime,
            crate::client::runtime::RuntimeCommitStatus::Unchanged
        );
        assert!(
            metadata.receipt.operation_id.is_none(),
            "metadata is a direct source commit, not a runtime transaction"
        );
        assert!(metadata.receipt.source_version > initial_version);
        assert!(!metadata.affects_current);

        let reordered = client
            .reorder(ReorderOp::Move {
                active: ProfileId("cfg2".into()),
                over: ProfileId("cfg1".into()),
            })
            .await
            .unwrap();
        assert_eq!(
            reordered.receipt.runtime,
            crate::client::runtime::RuntimeCommitStatus::Unchanged
        );
        assert!(reordered.receipt.operation_id.is_none());
        assert!(reordered.receipt.source_version > metadata.receipt.source_version);

        let persisted: Profiles =
            serde_yaml_ng::from_slice(&std::fs::read(temp_profiles_path(&dir)).unwrap()).unwrap();
        assert_eq!(
            persisted.items[&ProfileId("cfg1".into())].metadata.name,
            "Active but renamed"
        );
        assert_eq!(
            profile_order(&persisted),
            profile_order(&reordered.snapshot)
        );

        let definition = seeded_profiles().items[&ProfileId("cfg1".into())]
            .definition
            .clone();
        let replaced = client
            .replace_definition(ProfileId("cfg1".into()), definition)
            .await
            .unwrap();
        assert!(
            replaced.receipt.operation_id.is_some(),
            "active definition still requests committed-target reconciliation"
        );
    }

    struct CommittedVersionGate {
        path: Utf8PathBuf,
        checks: std::sync::atomic::AtomicUsize,
        versions: std::sync::Mutex<Vec<chimera_core::state::Version>>,
    }

    #[async_trait::async_trait]
    impl crate::state::mutation::RuntimeGate for CommittedVersionGate {
        async fn check(
            &self,
            candidate: crate::state::mutation::RuntimeCandidate,
        ) -> Result<(), Arc<chimera_contracts::runtime_error::RuntimeError>> {
            let crate::state::mutation::DomainChange::Profiles { candidate } = candidate.change
            else {
                panic!("Profiles source must submit the Profiles candidate");
            };
            assert_eq!(candidate.current, Some(ProfileId("cfg1".into())));
            let persisted: Profiles =
                serde_yaml_ng::from_slice(&std::fs::read(&self.path).unwrap()).unwrap();
            assert!(
                persisted.current.is_none(),
                "pre-commit checks must not publish"
            );
            self.checks
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }

        fn committed(
            &self,
            domain: chimera_contracts::mutation::ConfigDomain,
            version: chimera_core::state::Version,
        ) {
            assert_eq!(domain, chimera_contracts::mutation::ConfigDomain::Profiles);
            let persisted: Profiles =
                serde_yaml_ng::from_slice(&std::fs::read(&self.path).unwrap()).unwrap();
            assert_eq!(persisted.current, Some(ProfileId("cfg1".into())));
            self.versions.lock().unwrap().push(version);
        }
    }

    #[tokio::test]
    async fn runtime_gate_receives_one_committed_version_only_after_profile_is_persisted() {
        let mutations = MutationCoordinator::isolated();
        let dir = tempdir().unwrap();
        let path = temp_profiles_path(&dir);
        let client = test_client_new(
            mutations.clone(),
            path.clone(),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .unwrap();
        client.replace(seeded_profiles()).await.unwrap();
        let gate = Arc::new(CommittedVersionGate {
            path,
            checks: std::sync::atomic::AtomicUsize::new(0),
            versions: std::sync::Mutex::new(Vec::new()),
        });
        mutations.install_test_runtime_gate(gate.clone());

        let report = client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        assert_eq!(gate.checks.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            *gate.versions.lock().unwrap(),
            vec![chimera_core::state::Version::new(
                report.receipt.source_version
            )]
        );

        let mut patch = ProfileMetadata::new_empty_patch();
        patch.name = Some("Metadata-only".into());
        client
            .patch_metadata(ProfileId("cfg1".into()), patch)
            .await
            .unwrap();
        assert_eq!(gate.checks.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(gate.versions.lock().unwrap().len(), 1);
    }

    struct RejectingRuntimeGate;

    #[async_trait::async_trait]
    impl crate::state::mutation::RuntimeGate for RejectingRuntimeGate {
        fn committed(
            &self,
            _: chimera_contracts::mutation::ConfigDomain,
            _: chimera_core::state::Version,
        ) {
            panic!("rejected runtime candidate must not commit");
        }

        async fn check(
            &self,
            candidate: crate::state::mutation::RuntimeCandidate,
        ) -> Result<(), Arc<chimera_contracts::runtime_error::RuntimeError>> {
            assert!(matches!(
                candidate.change,
                crate::state::mutation::DomainChange::Profiles { .. }
            ));
            assert_eq!(
                candidate.staged.get("cfg1.yaml").map(String::as_str),
                Some("proxies: []\n"),
                "ref CandidateCheck must receive the frozen proposed bytes"
            );
            Err(Arc::new(
                chimera_contracts::runtime_error::RuntimeError::CoreRejectedConfig {
                    candidate_snapshot_id: None,
                    core_kind: Some(chimera_core_manager::CoreErrorKind::ConfigCheckFailed),
                    message: "Core rejected candidate".into(),
                },
            ))
        }
    }

    #[tokio::test]
    async fn candidate_rejection_precedes_file_preparation_and_source_publication() {
        let dir = tempdir().unwrap();
        let mutations = MutationCoordinator::isolated();
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization.expect_prepare_file_first().never();
        let client = test_client_new(
            mutations.clone(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();
        client.replace(seeded_profiles()).await.unwrap();
        client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        let before = client.snapshot();
        let document = std::fs::read(temp_profiles_path(&dir)).unwrap();
        mutations.install_test_runtime_gate(Arc::new(RejectingRuntimeGate));
        let error = client
            .save_file(ProfileId("cfg1".into()), "proxies: []\n".into())
            .await
            .unwrap_err();
        assert!(matches!(
            &error,
            ProfilesError::Commit {
                source: chimera_contracts::mutation::CommitAborted::RuntimeRefused { .. }
            }
        ));
        assert!(error.to_string().contains("Core rejected candidate"));
        let structured = error.typed_failure();
        assert_eq!(
            serde_json::to_value(structured).unwrap()["reason"],
            "runtime_refused"
        );
        assert_eq!(client.snapshot().revision(), before.revision());
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).unwrap(), document);
    }

    struct UnavailableRuntimeGate;

    #[async_trait::async_trait]
    impl crate::state::mutation::RuntimeGate for UnavailableRuntimeGate {
        fn committed(
            &self,
            _: chimera_contracts::mutation::ConfigDomain,
            _: chimera_core::state::Version,
        ) {
            panic!("unavailable runtime gate must not commit");
        }

        async fn check(
            &self,
            _candidate: crate::state::mutation::RuntimeCandidate,
        ) -> Result<(), Arc<chimera_contracts::runtime_error::RuntimeError>> {
            Err(Arc::new(
                chimera_contracts::runtime_error::RuntimeError::CheckUnavailable {
                    candidate_snapshot_id: None,
                    reason: chimera_contracts::runtime_error::RuntimeCheckUnavailable::Backend {
                        kind: Some(chimera_core_manager::CoreErrorKind::BackendUnavailable),
                        message: "core validation service is not reachable".into(),
                        retryable: true,
                    },
                },
            ))
        }
    }

    /// Real durable add/import through the desktop adapter and shared facade.
    /// The activation is a second conditional commit, which can independently
    /// fail; a later selection must never replace the first successful current.
    #[tokio::test]
    async fn shared_rpc_create_profile_retains_durable_receipts() {
        for refuse_activation in [false, true] {
            let config_dir = tempdir().unwrap();
            let data_dir = tempdir().unwrap();
            let paths = PathResolver::with_base_dirs(
                config_dir.path().to_path_buf(),
                data_dir.path().to_path_buf(),
            );
            let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
            let mutations = MutationCoordinator::isolated();
            let mut fetcher = MockSubscriptionFetcher::new();
            fetcher.expect_fetch().never().returning(|_, _| {
                Ok(FetchedSubscription {
                    content: "proxies: []\n".into(),
                    filename: Some("server-title".into()),
                    subscription: SubscriptionInfo::default(),
                    suggested_update_interval_minutes: None,
                    content_type: None,
                    file_name: None,
                })
            });
            let profiles = test_client_new(
                mutations.clone(),
                temp_profiles_path(&config_dir),
                fs.clone(),
                Arc::new(fetcher),
                fs,
            )
            .await
            .unwrap();
            if refuse_activation {
                mutations.install_test_runtime_gate(Arc::new(UnavailableRuntimeGate));
            }
            let (mut client, events) = super::super::tests::recording_client(false).await;
            client.configure_test_inner(|inner| {
                inner.shared.test_set_typed_profiles(profiles.clone())
            });

            use chimera_contracts::auth::{AuthContext, Grant, Principal, Role};
            use chimera_rpc::{audit::RpcTransport, registry::RpcCaller};
            let rpc = client.rpc().unwrap();
            let params = serde_json::json!({
                "request": add_placeholder_request(),
                "fileData": "proxies: []\n",
            });
            let viewer = RpcCaller::new(
                AuthContext::new(
                    Principal::Token {
                        id: "viewer".into(),
                        name: "viewer".into(),
                    },
                    Grant::Role(Role::Viewer),
                ),
                chimera_rpc_protocol::RpcOwner::new("viewer".into()),
            );
            let before = profiles.snapshot().revision();
            assert_eq!(
                rpc.call(
                    RpcTransport::Local,
                    "create_profile",
                    viewer.clone(),
                    params.clone()
                )
                .await
                .unwrap_err()
                .kind,
                "forbidden"
            );
            assert_eq!(profiles.snapshot().revision(), before);
            let wire = rpc
                .call(
                    RpcTransport::TauriIpc,
                    "create_profile",
                    RpcCaller::desktop("test-window"),
                    params,
                )
                .await
                .unwrap();
            let id = ProfileId(wire["value"].as_str().unwrap().to_owned());
            let durable = profiles.snapshot();
            assert!(durable.items.contains_key(&id));
            assert_eq!(
                wire["commits"].as_array().unwrap().len(),
                if refuse_activation { 1 } else { 2 }
            );
            if refuse_activation {
                assert_eq!(wire["status"], "committed_degraded");
                assert!(durable.current.is_none());
            } else {
                assert_eq!(durable.current.as_ref(), Some(&id));
            }
            let listed = rpc
                .call(
                    RpcTransport::TauriIpc,
                    "get_profiles_listing",
                    viewer.clone(),
                    serde_json::json!({}),
                )
                .await
                .unwrap();
            assert!(
                listed["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|item| item["uid"] == id.0)
            );
            // Discovery and dispatch agree. Read-only callers can see the listing,
            // but neither full documents nor profile-file contents.
            let described = rpc.describe(chimera_rpc_protocol::RpcTarget::Local, viewer.auth());
            for name in ["get_profiles", "read_profile_file"] {
                assert!(
                    described
                        .commands
                        .iter()
                        .any(|command| command.name == name && !command.allowed)
                );
                let refused = rpc
                    .call(
                        RpcTransport::Local,
                        name,
                        viewer.clone(),
                        serde_json::json!({"uid": id}),
                    )
                    .await
                    .unwrap_err();
                assert_eq!(refused.kind, "forbidden");
            }
            let full = rpc
                .call(
                    RpcTransport::Local,
                    "get_profiles",
                    RpcCaller::desktop("test-window"),
                    serde_json::json!({}),
                )
                .await
                .unwrap();
            assert_eq!(full, serde_json::to_value(&*durable).unwrap());
            assert!(!events.lock().unwrap().is_empty());
        }
    }

    #[tokio::test]
    async fn shared_profile_facade_retains_created_id_and_commit_on_activation_failure() {
        for refuse_activation in [false, true] {
            let config_dir = tempdir().unwrap();
            let data_dir = tempdir().unwrap();
            let paths = PathResolver::with_base_dirs(
                config_dir.path().to_path_buf(),
                data_dir.path().to_path_buf(),
            );
            let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
            let mutations = MutationCoordinator::isolated();
            let mut fetcher = MockSubscriptionFetcher::new();
            fetcher.expect_fetch().once().returning(|_, _| {
                Ok(FetchedSubscription {
                    content: "proxies: []\n".into(),
                    filename: Some("server-title".into()),
                    subscription: SubscriptionInfo::default(),
                    suggested_update_interval_minutes: None,
                    content_type: None,
                    file_name: None,
                })
            });
            let profiles = test_client_new(
                mutations.clone(),
                temp_profiles_path(&config_dir),
                fs.clone(),
                Arc::new(fetcher),
                fs,
            )
            .await
            .unwrap();
            if refuse_activation {
                mutations.install_test_runtime_gate(Arc::new(UnavailableRuntimeGate));
            }
            let (mut client, events) = super::super::tests::recording_client(false).await;
            client.configure_test_inner(|inner| {
                inner.shared.test_set_typed_profiles(profiles.clone())
            });

            let created = client
                .create_profile(add_placeholder_request(), Some("proxies: []\n".into()))
                .await
                .unwrap();
            let id = created.value().clone();
            let durable = profiles.snapshot();
            assert!(durable.items.contains_key(&id));
            let wire = serde_json::to_value(&created).unwrap();
            assert_eq!(wire["value"], id.0);
            assert_eq!(
                wire["commits"].as_array().unwrap().len(),
                if refuse_activation { 1 } else { 2 }
            );
            if refuse_activation {
                assert!(durable.current.is_none());
                assert_eq!(wire["status"], "committed_degraded");
                assert!(
                    created
                        .degradations()
                        .iter()
                        .any(|item| item.code == "profile_auto_activation_failed")
                );
            } else {
                assert_eq!(durable.current.as_ref(), Some(&id));
            }

            let imported = client
                .import_profile_with_transform(
                    url::Url::parse("https://example.test/sub").unwrap(),
                    Some("pinned-title".into()),
                    None,
                    None,
                    None,
                )
                .await
                .unwrap();
            let imported_id = imported.value().clone();
            let durable = profiles.snapshot();
            assert_eq!(durable.items.len(), 2);
            assert_eq!(durable.items[&imported_id].metadata.name, "pinned-title");
            assert!(durable.items[&imported_id].metadata.custom_name);
            assert_eq!(
                serde_json::to_value(&imported).unwrap()["commits"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            if refuse_activation {
                assert!(durable.current.is_none());
                assert!(
                    imported
                        .degradations()
                        .iter()
                        .any(|item| item.code == "profile_auto_activation_failed")
                );
            } else {
                assert_eq!(durable.current.as_ref(), Some(&id));
                assert!(imported.degradations().is_empty());
            }
            assert_eq!(
                events
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|e| **e == "refresh-profiles")
                    .count(),
                if refuse_activation { 2 } else { 3 }
            );
            let persisted: Profiles = serde_yaml::from_str(
                &std::fs::read_to_string(temp_profiles_path(&config_dir)).unwrap(),
            )
            .unwrap();
            assert!(persisted.items.contains_key(&id));
            assert!(persisted.items.contains_key(&imported_id));
            assert_eq!(persisted.current, durable.current);
        }
    }

    #[tokio::test]
    async fn unavailable_candidate_check_fails_before_profile_file_or_source_commit() {
        let dir = tempdir().unwrap();
        let mutations = MutationCoordinator::isolated();
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        materialization.expect_prepare_file_first().never();
        let client = test_client_new(
            mutations.clone(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            Arc::new(materialization),
        )
        .await
        .unwrap();
        client.replace(seeded_profiles()).await.unwrap();
        client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        let before = client.snapshot();
        let document = std::fs::read(temp_profiles_path(&dir)).unwrap();
        mutations.install_test_runtime_gate(Arc::new(UnavailableRuntimeGate));
        let error = client
            .save_file(ProfileId("cfg1".into()), "proxies: []\n".into())
            .await
            .unwrap_err();
        let ProfilesError::Commit {
            source: chimera_contracts::mutation::CommitAborted::RuntimeFailed { errors, .. },
        } = &error
        else {
            panic!("unavailable validator must not reject the candidate: {error:#}");
        };
        assert_eq!(errors.len(), 1);
        assert!(matches!(
            errors[0].as_ref(),
            chimera_contracts::runtime_error::RuntimeError::CheckUnavailable { .. }
        ));
        assert_eq!(client.snapshot().revision(), before.revision());
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).unwrap(), document);
    }

    #[tokio::test]
    async fn inactive_managed_file_is_source_only_while_active_file_requests_reconcile() {
        let (client, dir) = seeded_client().await;
        let selected = client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        let inactive = client
            .save_file(ProfileId("cfg2".into()), "proxies: []\n".into())
            .await
            .unwrap();
        assert!(inactive.receipt.operation_id.is_none());
        assert_eq!(
            inactive.receipt.runtime,
            crate::client::runtime::RuntimeCommitStatus::Unchanged
        );
        assert!(inactive.receipt.source_version > selected.receipt.source_version);
        assert!(!inactive.affects_current);
        let persisted: Profiles =
            serde_yaml_ng::from_slice(&std::fs::read(temp_profiles_path(&dir)).unwrap()).unwrap();
        assert_eq!(persisted.revision(), inactive.snapshot.revision());

        let active = client
            .save_file(ProfileId("cfg1".into()), "proxies: []\n".into())
            .await
            .unwrap();
        assert!(active.receipt.operation_id.is_some());
        assert_eq!(
            active.receipt.runtime,
            crate::client::runtime::RuntimeCommitStatus::Unchanged,
            "the source commit itself must not pretend Core apply has settled"
        );
        assert!(active.affects_current);
    }

    #[tokio::test]
    async fn patch_metadata_and_remote_options() {
        let (client, _dir) = seeded_client().await;
        let mut patch = ProfileMetadata::new_empty_patch();
        patch.name = Some("Renamed".into());
        let report = client
            .patch_metadata(ProfileId("cfg1".into()), patch)
            .await
            .unwrap();
        assert!(!report.affects_current);
        assert_eq!(
            report.snapshot.items[&ProfileId("cfg1".into())]
                .metadata
                .name,
            "Renamed"
        );

        let options_patch = chimera_config::profile::RemoteProfileOptions::new_empty_patch();
        let err = client
            .patch_remote_options(ProfileId("cfg1".into()), options_patch)
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::NotARemoteProfile));
    }

    #[tokio::test]
    async fn replace_definition_is_atomic_and_reports_closure_hit() {
        let (client, _dir) = seeded_client().await;
        client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();

        let mut definition = seeded_profiles().items[&ProfileId("cfg1".into())]
            .definition
            .clone();
        if let ProfileDefinition::Config {
            config: ConfigDefinition::File(file),
        } = &mut definition
        {
            file.transforms = vec![ProfileId("ovl1".into())];
        }
        let report = client
            .replace_definition(ProfileId("cfg1".into()), definition)
            .await
            .unwrap();
        assert!(report.affects_current);

        let definition = seeded_profiles().items[&ProfileId("cfg2".into())]
            .definition
            .clone();
        let report = client
            .replace_definition(ProfileId("cfg2".into()), definition)
            .await
            .unwrap();
        assert!(!report.affects_current);

        let err = client.delete(ProfileId("ovl1".into())).await.unwrap_err();
        match err {
            ProfilesError::ProfileInUse {
                uid,
                referrers,
                current,
                global_transforms,
            } => {
                assert_eq!(uid, ProfileId("ovl1".into()));
                assert_eq!(referrers, vec![ProfileId("cfg1".into())]);
                assert!(!current);
                assert!(!global_transforms);
            }
            other => panic!("expected ProfileInUse, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn validation_failure_leaves_disk_untouched() {
        let (client, dir) = seeded_client().await;
        let err = client
            .set_current(Some(ProfileId("ghost".into())))
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::ValidationFailed(_)));
        drop(client);

        let reopened = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            std::sync::Arc::new(MockProfileFsPort::new()),
            std::sync::Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .expect("reopen after failed mutation");
        let snapshot = reopened.snapshot();
        assert!(snapshot.current.is_none());
        assert_eq!(snapshot.items.len(), 3);
    }

    #[tokio::test]
    async fn delete_protects_composition_base_and_contributors() {
        let (client, _dir) = test_client_with(MockProfileFsPort::new()).await;
        let mut profiles = seeded_profiles();
        profiles.append_item(chimera_config::profile::ProfileItem {
            uid: ProfileId("comp".into()),
            metadata: ProfileMetadata {
                name: "COMP".into(),
                desc: None,
                custom_name: true,
            },
            definition: ProfileDefinition::Config {
                config: ConfigDefinition::Composition(chimera_config::profile::CompositionConfig {
                    base: Some(ProfileId("cfg1".into())),
                    extend_proxies_from: vec![ProfileId("cfg2".into())],
                    transforms: vec![],
                }),
            },
        });
        client.replace(profiles).await.unwrap();

        let err = client.delete(ProfileId("cfg1".into())).await.unwrap_err();
        match err {
            ProfilesError::ProfileInUse {
                uid,
                referrers,
                current,
                global_transforms,
            } => {
                assert_eq!(uid, ProfileId("cfg1".into()));
                assert_eq!(referrers, vec![ProfileId("comp".into())]);
                assert!(!current);
                assert!(!global_transforms);
            }
            other => panic!("expected ProfileInUse, got {other:?}"),
        }
        let err = client.delete(ProfileId("cfg2".into())).await.unwrap_err();
        match err {
            ProfilesError::ProfileInUse { referrers, .. } => {
                assert_eq!(referrers, vec![ProfileId("comp".into())]);
            }
            other => panic!("expected ProfileInUse, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn delete_reports_document_level_references() {
        let (client, _dir) = seeded_client().await;
        client
            .set_current(Some(ProfileId("cfg1".into())))
            .await
            .unwrap();
        let err = client.delete(ProfileId("cfg1".into())).await.unwrap_err();
        match err {
            ProfilesError::ProfileInUse {
                uid,
                referrers,
                current,
                global_transforms,
            } => {
                assert_eq!(uid, ProfileId("cfg1".into()));
                assert!(referrers.is_empty());
                assert!(current);
                assert!(!global_transforms);
            }
            other => panic!("expected ProfileInUse, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn delete_cleanup_per_binding_kind() {
        let outside_a = if cfg!(windows) {
            "C:\\outside\\a.yaml"
        } else {
            "/outside/a.yaml"
        };
        let outside_b = if cfg!(windows) {
            "C:\\outside\\b.yaml"
        } else {
            "/outside/b.yaml"
        };

        // External Symlink cleanup is delegated to ProfileMaterializationPort.
        let (client, _dir) = test_client_with(MockProfileFsPort::new()).await;
        let mut profiles = Profiles::default();
        profiles.append_item(external_item(
            "sym1",
            ExternalMode::Symlink,
            external_path(std::path::Path::new(outside_a)),
        ));
        client.replace(profiles).await.unwrap();
        client.delete(ProfileId("sym1".into())).await.unwrap();

        // External Mirror cleanup is delegated to ProfileMaterializationPort.
        let (client, _dir) = test_client_with(MockProfileFsPort::new()).await;
        let mut profiles = Profiles::default();
        profiles.append_item(external_item(
            "mir1",
            ExternalMode::Mirror,
            external_path(std::path::Path::new(outside_b)),
        ));
        client.replace(profiles).await.unwrap();
        client.delete(ProfileId("mir1".into())).await.unwrap();

        // Composition: no filesystem call at all (mock without expectations
        // panics on any use).
        let (client, _dir) = test_client_with(MockProfileFsPort::new()).await;
        let mut profiles = seeded_profiles();
        profiles.append_item(chimera_config::profile::ProfileItem {
            uid: ProfileId("comp".into()),
            metadata: ProfileMetadata {
                name: "COMP".into(),
                desc: None,
                custom_name: true,
            },
            definition: ProfileDefinition::Config {
                config: ConfigDefinition::Composition(chimera_config::profile::CompositionConfig {
                    base: Some(ProfileId("cfg1".into())),
                    extend_proxies_from: vec![],
                    transforms: vec![],
                }),
            },
        });
        client.replace(profiles).await.unwrap();
        client.delete(ProfileId("comp".into())).await.unwrap();
    }

    #[tokio::test]
    async fn startup_repairs_invalid_profile_folders_and_persists_the_repair() {
        use chimera_config::profile::{FolderId, ProfileFolder};

        let dir = tempdir().unwrap();
        let path = temp_profiles_path(&dir);
        let mut profiles = seeded_profiles();
        for _ in 0..7 {
            profiles.bump_revision().unwrap();
        }
        profiles.folders = vec![
            ProfileFolder {
                id: FolderId("work".into()),
                name: "  ".into(),
                members: vec![ProfileId("cfg1".into()), ProfileId("ghost".into())],
            },
            ProfileFolder {
                id: FolderId("work".into()),
                name: "Duplicate".into(),
                members: vec![ProfileId("cfg2".into())],
            },
        ];
        let body = serde_yaml_ng::to_string(&profiles).unwrap();
        let raw = format!("_nyanpasu:\n  document: profiles\n  schema_revision: 4\n{body}");
        std::fs::write(&path, raw).unwrap();

        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            path.clone(),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .expect("invalid presentation folders must be repaired, not fatal");
        let snapshot = client.snapshot();
        assert_eq!(snapshot.revision(), 8);
        assert_eq!(snapshot.folders.len(), 1);
        assert_eq!(snapshot.folders[0].name, "Folder");
        assert_eq!(snapshot.folders[0].members, vec![ProfileId("cfg1".into())]);
        assert!(snapshot.validate().is_ok());
        let persisted = std::fs::read_to_string(&path).unwrap();
        assert!(!persisted.contains("ghost"), "{persisted}");
        assert!(!persisted.contains("Duplicate"), "{persisted}");
        assert!(persisted.contains("revision: 8"), "{persisted}");
    }

    #[tokio::test]
    async fn startup_repairs_dangling_current_without_discarding_profiles() {
        let dir = tempdir().unwrap();
        let path = temp_profiles_path(&dir);
        let mut profiles = seeded_profiles();
        profiles.current = Some(ProfileId("ghost".into()));
        for _ in 0..7 {
            profiles.bump_revision().unwrap();
        }
        let body = serde_yaml_ng::to_string(&profiles).unwrap();
        std::fs::write(
            &path,
            format!("_nyanpasu:\n  document: profiles\n  schema_revision: 4\n{body}"),
        )
        .unwrap();

        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            path.clone(),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .expect("dangling selected profile must be repaired");
        let snapshot = client.snapshot();
        assert!(snapshot.current.is_none());
        assert_eq!(snapshot.items.len(), 3);
        assert_eq!(snapshot.revision(), 8);
        assert!(snapshot.validate().is_ok());
        let persisted = std::fs::read_to_string(&path).unwrap();
        assert!(!persisted.contains("current: ghost"), "{persisted}");
        assert!(persisted.contains("revision: 8"), "{persisted}");
        assert!(persisted.contains("cfg1"), "{persisted}");
    }

    #[tokio::test]
    async fn load_fails_fast_on_invalid_document() {
        let dir = tempdir().unwrap();
        let path = temp_profiles_path(&dir);
        std::fs::write(
            &path,
            "_nyanpasu:\n  document: profiles\n  schema_revision: 4\ncurrent: a\nglobal_transforms:\n- ghost\nitems:\n- uid: a\n  name: A\n  type: config\n  config:\n    type: file\n    source:\n      type: local\n      binding:\n        type: managed\n        file: a.yaml\n",
        )
        .unwrap();
        let result = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            path,
            std::sync::Arc::new(MockProfileFsPort::new()),
            std::sync::Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await;
        assert!(result.is_err(), "invalid persisted document must fail fast");
    }

    #[tokio::test]
    async fn add_remote_resets_materialization_metadata() {
        let (client, _dir) = test_client_with(MockProfileFsPort::new()).await;
        let mut item = remote_config_item("placeholder");
        if let Some(source) = item.definition.source_mut() {
            source.materialized_mut().updated_at = Some(time::OffsetDateTime::UNIX_EPOCH);
            if let ProfileSource::Remote { subscription, .. } = source {
                subscription.upload = Some(1);
            }
        }
        let report = client
            .add(
                NewProfileRequest {
                    metadata: item.metadata.clone(),
                    definition: item.definition,
                    folder: None,
                },
                None,
            )
            .await
            .unwrap();
        let (uid, added) = report.snapshot.items.first().unwrap();
        let source = added.definition.source().unwrap();
        assert_eq!(source.materialized().file.as_str(), format!("{uid}.yaml"));
        assert!(source.materialized().updated_at.is_none());
        match source {
            ProfileSource::Remote { subscription, .. } => assert!(subscription.is_empty()),
            _ => panic!("expected remote source"),
        }
    }

    #[tokio::test]
    async fn replace_definition_rejects_invalid_and_keeps_state() {
        let (client, dir) = seeded_client().await;
        let mut definition = seeded_profiles().items[&ProfileId("cfg1".into())]
            .definition
            .clone();
        if let ProfileDefinition::Config {
            config: ConfigDefinition::File(file),
        } = &mut definition
        {
            file.transforms = vec![ProfileId("ghost".into())];
        }
        let err = client
            .replace_definition(ProfileId("cfg1".into()), definition)
            .await
            .unwrap_err();
        assert!(matches!(err, ProfilesError::ValidationFailed(_)));
        drop(client);

        let reopened = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            std::sync::Arc::new(MockProfileFsPort::new()),
            std::sync::Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let snapshot = reopened.snapshot();
        let item = &snapshot.items[&ProfileId("cfg1".into())];
        match &item.definition {
            ProfileDefinition::Config { config } => assert!(config.transforms().is_empty()),
            other => panic!("cfg1 must stay a config, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn replace_definition_kind_switch_rewrites_path_and_cleans_orphan() {
        let config_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.path().to_path_buf(),
            data_dir.path().to_path_buf(),
        );
        let fs = Arc::new(ProfileFileService::new(paths, Arc::new(NoProxyPort)));
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            Utf8PathBuf::from_path_buf(config_dir.path().join("profiles.yaml")).unwrap(),
            fs.clone() as Arc<dyn ProfileFsPort>,
            Arc::new(MockSubscriptionFetcher::new()),
            fs.clone() as Arc<dyn ProfileMaterializationPort>,
        )
        .await
        .unwrap();
        let mut profiles = Profiles::default();
        profiles.append_item(file_config_item("cfg2"));
        client.replace(profiles).await.unwrap();
        let old_path = ManagedProfilePath::new("cfg2.yaml").unwrap();
        fs.write_atomic(&old_path, "proxies: []\n").unwrap();

        let definition = ProfileDefinition::Transform {
            transform: TransformDefinition::Script(chimera_config::profile::ScriptTransform {
                options: Default::default(),
                source: ProfileSource::Local {
                    binding: LocalBinding::Managed {
                        materialized: MaterializedFile {
                            file: ManagedProfilePath::new("client-supplied.lua").unwrap(),
                            updated_at: Some(time::OffsetDateTime::UNIX_EPOCH),
                        },
                    },
                },
                runtime: chimera_config::profile::ScriptRuntime::Lua,
            }),
        };
        let report = client
            .replace_definition(ProfileId("cfg2".into()), definition)
            .await
            .unwrap();
        let item = &report.snapshot.items[&ProfileId("cfg2".into())];
        let source = item.definition.source().unwrap();
        assert_eq!(source.materialized().file.as_str(), "cfg2.lua");
        assert!(source.materialized().updated_at.is_none());
        assert!(
            fs.read(&old_path).is_err(),
            "old managed path must be cleaned up"
        );
        assert_eq!(
            fs.read(&ManagedProfilePath::new("cfg2.lua").unwrap())
                .unwrap(),
            ""
        );
    }

    fn import_metadata(name: &str, custom_name: bool) -> ProfileMetadata {
        ProfileMetadata {
            name: name.into(),
            desc: None,
            custom_name,
        }
    }

    async fn wait_until_empty(client: &ProfilesClient) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if client.snapshot().items.is_empty() {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "items did not stay empty after cancelled import"
            );
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test]
    async fn remote_import_joins_folder_in_same_durable_commit() {
        let dir = tempdir().unwrap();
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(suggested_fetch("proxies: []\n", Some(120))),
            test_materialization_port(),
        )
        .await
        .unwrap();
        client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Work", &[])],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        let before = client.snapshot().revision();
        let report = client
            .import_into_folder(
                url::Url::parse("https://example.com/sub").unwrap(),
                import_metadata("Remote", true),
                RemoteProfileOptions::default(),
                false,
                Some(FolderId("f1".into())),
            )
            .await
            .unwrap();
        let uid = report.created.expect("imported UID");
        assert_eq!(report.snapshot.revision(), before + 1);
        assert_eq!(report.snapshot.folders[0].members, vec![uid.clone()]);
        assert!(report.snapshot.items.contains_key(&uid));
        let stored = std::fs::read_to_string(temp_profiles_path(&dir)).unwrap();
        let reloaded: Profiles = serde_yaml_ng::from_str(&stored).unwrap();
        assert_eq!(reloaded.folders, report.snapshot.folders);
    }

    #[tokio::test]
    async fn remote_import_into_unknown_folder_rejects_without_persisting() {
        let dir = tempdir().unwrap();
        // A stale folder selection must be rejected before opening the
        // subscription connection, not only when committing its result.
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().times(0);
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let before = client.snapshot();
        let original = std::fs::read(temp_profiles_path(&dir)).ok();
        let error = client
            .import_into_folder(
                url::Url::parse("https://example.com/sub").unwrap(),
                import_metadata("Remote", true),
                RemoteProfileOptions::default(),
                false,
                Some(FolderId("missing".into())),
            )
            .await
            .unwrap_err();
        assert!(matches!(error, ProfilesError::ValidationFailed(ref errors)
            if errors.iter().any(|error| matches!(error,
                chimera_config::profile::ProfileValidationError::FolderNotFound { .. }))));
        assert_eq!(client.snapshot().revision(), before.revision());
        assert_eq!(client.snapshot().items.len(), before.items.len());
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).ok(), original);
    }

    #[tokio::test]
    async fn import_happy_path_commits_complete_remote_profile() {
        let dir = tempdir().unwrap();
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().times(1).returning(|_, _| {
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: Some("Server Title".into()),
                subscription: SubscriptionInfo {
                    upload: Some(9),
                    download: Some(3),
                    total: Some(100),
                    expire: None,
                },
                suggested_update_interval_minutes: Some(180),

                content_type: None,
                file_name: None,
            })
        });
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();

        let report = client
            .import(
                url::Url::parse("https://example.com/subs/my-sub.yaml").unwrap(),
                import_metadata("url-name", false),
                RemoteProfileOptions::default(),
                false,
            )
            .await
            .expect("import");
        let uid = report.created.expect("import must return created uid");
        let item = &report.snapshot.items[&uid];
        assert_eq!(item.metadata.name, "Server Title");
        assert!(!item.metadata.custom_name);
        let ProfileSource::Remote {
            url,
            option,
            subscription,
            materialized,
        } = item.definition.source().unwrap()
        else {
            panic!("expected remote");
        };
        assert_eq!(url.as_str(), "https://example.com/subs/my-sub.yaml");
        assert_eq!(
            option.update_interval_minutes,
            RemoteSyncInterval::from_minutes(180)
        );
        assert_eq!(subscription.upload, Some(9));
        assert_eq!(subscription.download, Some(3));
        assert!(materialized.updated_at.is_some());
        assert_eq!(materialized.file.as_str(), format!("{uid}.yaml"));
    }

    use chimera_core::profile_import::ProfileImportKind;

    /// A client whose only port that may act is the fetcher, so a probe that
    /// wrote anything would fail on an unexpected mock call.
    async fn probe_client(dir: &TempDir, fetched: FetchedSubscription) -> ProfilesClient {
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher
            .expect_fetch()
            .times(1)
            .returning(move |_, _| Ok(fetched.clone()));
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            Arc::new(materialization),
        )
        .await
        .unwrap()
    }

    fn probe_fixture(content: &str) -> FetchedSubscription {
        FetchedSubscription {
            content: content.into(),
            filename: None,
            subscription: SubscriptionInfo::default(),
            suggested_update_interval_minutes: None,
            content_type: None,
            file_name: None,
        }
    }

    #[tokio::test]
    async fn probe_suggests_a_subscription_and_keeps_its_details_without_writing() {
        let dir = tempdir().unwrap();
        let subscription = SubscriptionInfo {
            upload: Some(1),
            download: Some(2),
            total: Some(10),
            expire: None,
        };
        let client = probe_client(
            &dir,
            FetchedSubscription {
                filename: Some("Airport".into()),
                subscription: subscription.clone(),
                suggested_update_interval_minutes: Some(360),
                ..probe_fixture("proxies: []\n")
            },
        )
        .await;

        let before = std::fs::read(temp_profiles_path(&dir)).ok();
        let revision = client.snapshot().revision();
        let probe = client
            .probe(
                url::Url::parse("https://example.com/sub?token=1").unwrap(),
                RemoteProfileOptions::default(),
            )
            .await
            .expect("probe");

        assert_eq!(
            probe.classification.suggested,
            Some(ProfileImportKind::Config)
        );
        assert_eq!(
            probe.accepted,
            [
                ProfileImportKind::Config,
                ProfileImportKind::Overlay,
                ProfileImportKind::JavaScript,
                ProfileImportKind::Lua
            ]
        );
        assert_eq!(probe.suggested_name, "Airport");
        assert_eq!(probe.subscription, subscription);
        assert_eq!(probe.suggested_update_interval_minutes, Some(360));
        assert_eq!(probe.content, "proxies: []\n");
        assert!(client.snapshot().items.is_empty());
        assert_eq!(client.snapshot().revision(), revision);
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).ok(), before);
    }

    #[tokio::test]
    async fn probe_accepts_only_the_kinds_whose_validation_passes() {
        let dir = tempdir().unwrap();
        let client = probe_client(
            &dir,
            probe_fixture("function main(config)\n  local n = 1\n  return config\nend\n"),
        )
        .await;

        let probe = client
            .probe(
                url::Url::parse("https://example.com/scripts/rename").unwrap(),
                RemoteProfileOptions::default(),
            )
            .await
            .expect("probe");

        assert_eq!(probe.classification.suggested, Some(ProfileImportKind::Lua));
        assert_eq!(
            probe.accepted,
            [ProfileImportKind::JavaScript, ProfileImportKind::Lua]
        );
        // Without a server title the name is the one the import would derive.
        assert_eq!(probe.suggested_name, "rename");
    }

    #[tokio::test]
    async fn probe_reports_a_failed_download() {
        let dir = tempdir().unwrap();
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().times(1).returning(|_, _| {
            Err(SubscriptionFetchError::SubscriptionHttpStatus { status: 503 }.into())
        });
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            Arc::new(materialization),
        )
        .await
        .unwrap();

        let before = std::fs::read(temp_profiles_path(&dir)).ok();
        let revision = client.snapshot().revision();
        let err = client
            .probe(
                url::Url::parse("https://example.com/sub").unwrap(),
                RemoteProfileOptions::default(),
            )
            .await
            .expect_err("fetch failure");
        assert!(matches!(err, ProfilesError::FetchSubscription { .. }));
        assert!(client.snapshot().items.is_empty());
        assert_eq!(client.snapshot().revision(), revision);
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).ok(), before);
    }

    #[tokio::test]
    async fn remote_transform_import_preserves_kind_and_canonical_extension() {
        for (kind, content, ext) in [
            (ProfileImportKind::Overlay, "prepend-rules: []\n", "yaml"),
            (
                ProfileImportKind::JavaScript,
                "function main(config) { return config; }",
                "js",
            ),
            (
                ProfileImportKind::Lua,
                "function main(config) return config end",
                "lua",
            ),
        ] {
            let dir = tempdir().unwrap();
            let mut fetcher = MockSubscriptionFetcher::new();
            fetcher
                .expect_fetch()
                .times(1)
                .returning(move |_, _| Ok(probe_fixture(content)));
            let client = test_client_new(
                crate::state::mutation::MutationCoordinator::isolated(),
                temp_profiles_path(&dir),
                Arc::new(MockProfileFsPort::new()),
                Arc::new(fetcher),
                test_materialization_port(),
            )
            .await
            .unwrap();
            let before = client.snapshot().revision();
            let report = client
                .import_with_transform(
                    url::Url::parse("https://example.com/transform").unwrap(),
                    kind.transform(),
                    import_metadata("Transform", true),
                    RemoteProfileOptions::default(),
                    false,
                    None,
                )
                .await
                .unwrap();
            let uid = report.created.expect("imported transform uid");
            let item = &report.snapshot.items[&uid];
            assert!(uid.0.starts_with('t'));
            assert!(matches!(
                &item.definition,
                ProfileDefinition::Transform { .. }
            ));
            assert!(report.snapshot.current.is_none());
            assert_eq!(report.snapshot.revision(), before + 1);
            assert!(!report.affects_current);
            let source = item.definition.source().expect("remote source");
            assert!(matches!(source, ProfileSource::Remote { .. }));
            assert_eq!(source.materialized().file.as_str(), format!("{uid}.{ext}"));
            let stored = std::fs::read_to_string(temp_profiles_path(&dir)).unwrap();
            let reloaded: Profiles = serde_yaml_ng::from_str(&stored).unwrap();
            assert!(matches!(
                &reloaded.items[&uid].definition,
                ProfileDefinition::Transform { .. }
            ));
        }
    }

    #[tokio::test]
    async fn invalid_remote_overlay_does_not_commit_or_materialize() {
        let dir = tempdir().unwrap();
        let client = probe_client(&dir, probe_fixture("[")).await;
        let original = std::fs::read(temp_profiles_path(&dir)).ok();
        let revision = client.snapshot().revision();
        let error = client
            .import_with_transform(
                url::Url::parse("https://example.com/broken").unwrap(),
                Some(TransformKind::Overlay),
                import_metadata("Broken", true),
                RemoteProfileOptions::default(),
                false,
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            ProfilesError::ProfileContentRejected { .. }
        ));
        assert_eq!(client.snapshot().revision(), revision);
        assert!(client.snapshot().items.is_empty());
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).ok(), original);
    }

    #[tokio::test]
    async fn transform_cannot_join_config_folder_before_download() {
        let dir = tempdir().unwrap();
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().times(0);
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        client
            .set_layout(ProfileLayout {
                folders: vec![test_folder("f1", "Work", &[])],
                ungrouped: vec![],
            })
            .await
            .unwrap();
        let before = client.snapshot();
        let original = std::fs::read(temp_profiles_path(&dir)).ok();
        let error = client
            .import_with_transform(
                url::Url::parse("https://example.com/overlay").unwrap(),
                Some(TransformKind::Overlay),
                import_metadata("Overlay", true),
                RemoteProfileOptions::default(),
                false,
                Some(FolderId("f1".into())),
            )
            .await
            .unwrap_err();
        assert!(matches!(error, ProfilesError::ValidationFailed(ref errors)
            if errors.iter().any(|error| matches!(error,
                chimera_config::profile::ProfileValidationError::FolderMemberNotConfig { .. }))));
        assert_eq!(client.snapshot().revision(), before.revision());
        assert_eq!(client.snapshot().folders, before.folders);
        assert!(client.snapshot().items.is_empty());
        assert_eq!(std::fs::read(temp_profiles_path(&dir)).ok(), original);
    }

    #[tokio::test]
    async fn import_fetch_failure_leaves_zero_items_without_delete_compensation() {
        let dir = tempdir().unwrap();
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher
            .expect_fetch()
            .times(1)
            .returning(|_, _| anyhow::bail!("dns exploded"));
        let mut materialization = MockProfileMaterializationPort::new();
        materialization
            .expect_reconcile()
            .returning(|_| Ok(MaterializationReconcileReport::default()));
        // No prepare/promote/cleanup expectations: failure must not touch journals.
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            Arc::new(materialization),
        )
        .await
        .unwrap();

        let err = client
            .import(
                url::Url::parse("https://example.com/subs/x.yaml").unwrap(),
                import_metadata("x", true),
                RemoteProfileOptions::default(),
                false,
            )
            .await
            .expect_err("fetch failure");
        assert!(matches!(err, ProfilesError::ImportFailed { .. }));
        assert!(client.snapshot().items.is_empty());
    }

    struct PanicOnceThenSucceedFetcher {
        calls: Arc<AtomicUsize>,
    }
    #[async_trait::async_trait]
    impl SubscriptionFetcher for PanicOnceThenSucceedFetcher {
        async fn fetch(
            &self,
            _url: &url::Url,
            _options: &RemoteProfileOptions,
        ) -> anyhow::Result<FetchedSubscription> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if call == 1 {
                tokio::task::yield_now().await;
                panic!("boom in subscription fetch");
            }
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: None,
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: None,

                content_type: None,
                file_name: None,
            })
        }
    }

    // A hook belongs to a process. Run each operation in a fresh test binary
    // so the recording callback cannot change panic handling for other tests.
    async fn check_download_recovery(test: &str, probe: impl std::future::Future<Output = ()>) {
        const CHILD: &str = "CHIMERA_TEST_DOWNLOAD_PANIC";
        const VERIFIED: &str = "download recovered without invoking fatal cleanup";
        if std::env::var(CHILD).as_deref() != Ok(test) {
            let mut command = tokio::process::Command::new(std::env::current_exe().unwrap());
            let child = command
                .args(["--exact", test, "--nocapture"])
                .env(CHILD, test)
                .kill_on_drop(true)
                .output();
            let output = tokio::time::timeout(Duration::from_secs(20), child)
                .await
                .expect("download subprocess did not finish")
                .unwrap();
            assert!(
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains(VERIFIED),
                "{output:?}"
            );
            return;
        }
        let fatal = Arc::new(AtomicUsize::new(0));
        chimera_panics::setup_panic_hook({
            let fatal = Arc::clone(&fatal);
            move |report| {
                fatal.fetch_add(1, Ordering::SeqCst);
                eprintln!("unexpected fatal callback: {:?}", report.payload);
            }
        });
        probe.await;
        assert_eq!(
            fatal.load(Ordering::SeqCst),
            0,
            "download reached fatal cleanup"
        );
        println!("{VERIFIED}");
    }

    #[tokio::test]
    async fn import_fetch_panic_returns_import_failed_and_clears_pending() {
        check_download_recovery(
            "client::profiles::tests::import_fetch_panic_returns_import_failed_and_clears_pending",
            async {
                let dir = tempdir().unwrap();
                let calls = Arc::new(AtomicUsize::new(0));

                let client = test_client_new(
                    crate::state::mutation::MutationCoordinator::isolated(),
                    temp_profiles_path(&dir),
                    Arc::new(MockProfileFsPort::new()),
                    Arc::new(PanicOnceThenSucceedFetcher {
                        calls: Arc::clone(&calls),
                    }),
                    test_materialization_port(),
                )
                .await
                .unwrap();

                let err = tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    client.import(
                        url::Url::parse("https://example.com/subs/x.yaml").unwrap(),
                        import_metadata("x", true),
                        RemoteProfileOptions::default(),
                        false,
                    ),
                )
                .await
                .expect("import must complete after fetch panic")
                .expect_err("panic must surface as ImportFailed");
                assert!(matches!(
                    err,
                    ProfilesError::ImportFailed { message } if message == "subscription fetch task panicked"
                ));
                assert!(client.snapshot().items.is_empty());

                // Pending import must be cleared: a subsequent valid import proceeds.
                client
                    .import(
                        url::Url::parse("https://example.com/subs/y.yaml").unwrap(),
                        import_metadata("y", true),
                        RemoteProfileOptions::default(),
                        false,
                    )
                    .await
                    .expect("second import after fetch panic");
                assert_eq!(client.snapshot().items.len(), 1);
                assert_eq!(calls.load(Ordering::SeqCst), 2);
            },
        ).await;
    }

    #[tokio::test]
    async fn refresh_fetch_panic_settles_the_job_and_allows_retry() {
        check_download_recovery(
            "client::profiles::tests::refresh_fetch_panic_settles_the_job_and_allows_retry",
            async {
                let directory = tempdir().unwrap();
                let shutdown = CancellationToken::new();
                let tasks = TaskTracker::new();
                let calls = Arc::new(AtomicUsize::new(0));
                let client = sync_fixture(
                    &directory,
                    Arc::new(PanicOnceThenSucceedFetcher { calls: calls.clone() }),
                    crate::client::jobs::capture(),
                    &shutdown,
                    &tasks,
                ).await;
                let mut profiles = Profiles::default();
                profiles.append_item(remote_config_item("r1"));
                client.replace(profiles).await.unwrap();
                let uid = ProfileId("r1".into());
                let before = client.snapshot().revision();
                let error = tokio::time::timeout(Duration::from_secs(5), client.refresh(uid.clone(), None))
                    .await.expect("refresh must settle after fetch panic")
                    .expect_err("fetch panic must fail the refresh");
                assert!(matches!(
                    error, ProfilesError::RefreshFailed { message } if message == "subscription fetch task panicked"
                ));
                assert_eq!(client.snapshot().revision(), before);
                assert!(client.snapshot().items[&uid].definition.source().unwrap().materialized().updated_at.is_none());

                let report = tokio::time::timeout(Duration::from_secs(5), client.refresh(uid.clone(), None))
                    .await.expect("retry must settle")
                    .expect("retry after fetch panic");
                assert!(report.snapshot.items[&uid].definition.source().unwrap().materialized().updated_at.is_some());
                assert_eq!(calls.load(Ordering::SeqCst), 2);
                drop(client);
                shutdown.cancel();
                tasks.close();
                tokio::time::timeout(Duration::from_secs(5), tasks.wait())
                    .await.expect("Jobs and Profiles shutdown");
            },
        ).await;
    }

    #[tokio::test]
    async fn import_caller_abort_during_successful_fetch_commits_nothing() {
        let dir = tempdir().unwrap();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let release = std::sync::Arc::new(tokio::sync::Notify::new());
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));

        struct AbortThenSucceedFetcher {
            started: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
            release: std::sync::Arc<tokio::sync::Notify>,
            calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        }
        #[async_trait::async_trait]
        impl SubscriptionFetcher for AbortThenSucceedFetcher {
            async fn fetch(
                &self,
                _url: &url::Url,
                _options: &RemoteProfileOptions,
            ) -> anyhow::Result<FetchedSubscription> {
                let call = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                if call == 1 {
                    if let Some(started) = self.started.lock().unwrap().take() {
                        let _ = started.send(());
                    }
                    self.release.notified().await;
                }
                Ok(FetchedSubscription {
                    content: "proxies: []\n".into(),
                    filename: None,
                    subscription: SubscriptionInfo::default(),
                    suggested_update_interval_minutes: None,

                    content_type: None,
                    file_name: None,
                })
            }
        }

        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(AbortThenSucceedFetcher {
                started: std::sync::Mutex::new(Some(started_tx)),
                release: std::sync::Arc::clone(&release),
                calls: std::sync::Arc::clone(&calls),
            }),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let client_for_task = client.clone();
        let handle = tokio::spawn(async move {
            client_for_task
                .import(
                    url::Url::parse("https://example.com/subs/x.yaml").unwrap(),
                    import_metadata("x", true),
                    RemoteProfileOptions::default(),
                    false,
                )
                .await
        });
        started_rx.await.expect("fetch started");
        handle.abort();
        let _ = handle.await;
        release.notify_waiters();
        wait_until_empty(&client).await;
        // Pending import must be cleared: a subsequent import on the same actor proceeds.
        client
            .import(
                url::Url::parse("https://example.com/subs/y.yaml").unwrap(),
                import_metadata("y", true),
                RemoteProfileOptions::default(),
                false,
            )
            .await
            .expect("second import after abort");
        assert_eq!(client.snapshot().items.len(), 1);
        assert!(calls.load(std::sync::atomic::Ordering::SeqCst) >= 2);
    }

    #[tokio::test]
    async fn import_caller_abort_during_fetch_failure_leaves_nothing() {
        let dir = tempdir().unwrap();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let release = std::sync::Arc::new(tokio::sync::Notify::new());

        struct FailingHoldingFetcher {
            started: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
            release: std::sync::Arc<tokio::sync::Notify>,
        }
        #[async_trait::async_trait]
        impl SubscriptionFetcher for FailingHoldingFetcher {
            async fn fetch(
                &self,
                _url: &url::Url,
                _options: &RemoteProfileOptions,
            ) -> anyhow::Result<FetchedSubscription> {
                if let Some(started) = self.started.lock().unwrap().take() {
                    let _ = started.send(());
                }
                self.release.notified().await;
                anyhow::bail!("dns exploded after cancel")
            }
        }

        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(FailingHoldingFetcher {
                started: std::sync::Mutex::new(Some(started_tx)),
                release: std::sync::Arc::clone(&release),
            }),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let client_for_task = client.clone();
        let handle = tokio::spawn(async move {
            client_for_task
                .import(
                    url::Url::parse("https://example.com/subs/x.yaml").unwrap(),
                    import_metadata("x", true),
                    RemoteProfileOptions::default(),
                    false,
                )
                .await
        });
        started_rx.await.expect("fetch started");
        handle.abort();
        let _ = handle.await;
        release.notify_waiters();
        wait_until_empty(&client).await;
    }

    #[tokio::test]
    async fn import_client_drop_while_fetch_blocked_leaves_no_durable_item() {
        let dir = tempdir().unwrap();
        let path = temp_profiles_path(&dir);
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let release = std::sync::Arc::new(tokio::sync::Notify::new());
        let fetcher = HoldingFetcher {
            started: std::sync::Mutex::new(Some(started_tx)),
            release: std::sync::Arc::clone(&release),
        };
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            path.clone(),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let handle = tokio::spawn(async move {
            client
                .import(
                    url::Url::parse("https://example.com/subs/x.yaml").unwrap(),
                    import_metadata("x", true),
                    RemoteProfileOptions::default(),
                    false,
                )
                .await
        });
        started_rx.await.expect("fetch started");
        // Dropping the client (via task abort of the only clone owner after spawn
        // moved it) stops the actor; any in-flight fetch must not materialize.
        handle.abort();
        let _ = handle.await;
        release.notify_waiters();
        // Allow the aborted fetch task to finish casting against a stopped actor.
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            path,
            Arc::new(MockProfileFsPort::new()),
            Arc::new(MockSubscriptionFetcher::new()),
            test_materialization_port(),
        )
        .await
        .unwrap();
        assert!(client.snapshot().items.is_empty());
    }

    #[tokio::test]
    async fn import_explicit_interval_and_pinned_name_remain_authoritative() {
        let dir = tempdir().unwrap();
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().times(1).returning(|_, _| {
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: Some("Server Title".into()),
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: Some(360),

                content_type: None,
                file_name: None,
            })
        });
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let option = RemoteProfileOptions {
            update_interval_minutes: RemoteSyncInterval::from_minutes(45),
            ..RemoteProfileOptions::default()
        };
        let report = client
            .import(
                url::Url::parse("https://example.com/subs/x.yaml").unwrap(),
                import_metadata("Pinned Name", true),
                option,
                true,
            )
            .await
            .expect("import");
        let uid = report.created.unwrap();
        let item = &report.snapshot.items[&uid];
        assert_eq!(item.metadata.name, "Pinned Name");
        assert!(item.metadata.custom_name);
        let ProfileSource::Remote { option, .. } = item.definition.source().unwrap() else {
            unreachable!()
        };
        assert_eq!(
            option.update_interval_minutes,
            RemoteSyncInterval::from_minutes(45)
        );
    }

    #[tokio::test]
    async fn import_suggested_interval_applies_only_when_not_explicit() {
        let dir = tempdir().unwrap();
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().times(1).returning(|_, _| {
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: None,
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: Some(240),

                content_type: None,
                file_name: None,
            })
        });
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let report = client
            .import(
                url::Url::parse("https://example.com/subs/x.yaml").unwrap(),
                import_metadata("x", true),
                RemoteProfileOptions::default(),
                false,
            )
            .await
            .expect("import");
        let uid = report.created.unwrap();
        let ProfileSource::Remote { option, .. } =
            report.snapshot.items[&uid].definition.source().unwrap()
        else {
            unreachable!()
        };
        assert_eq!(
            option.update_interval_minutes,
            RemoteSyncInterval::from_minutes(240)
        );
    }

    #[tokio::test]
    async fn import_keeps_explicit_zero_interval_as_auto_update_off() {
        let dir = tempdir().unwrap();
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().times(1).returning(|_, _| {
            Ok(FetchedSubscription {
                content: "proxies: []\n".into(),
                filename: None,
                subscription: SubscriptionInfo::default(),
                suggested_update_interval_minutes: Some(360),

                content_type: None,
                file_name: None,
            })
        });
        let client = test_client_new(
            crate::state::mutation::MutationCoordinator::isolated(),
            temp_profiles_path(&dir),
            Arc::new(MockProfileFsPort::new()),
            Arc::new(fetcher),
            test_materialization_port(),
        )
        .await
        .unwrap();
        let option = RemoteProfileOptions {
            update_interval_minutes: RemoteSyncInterval::DISABLED,
            ..RemoteProfileOptions::default()
        };
        let report = client
            .import(
                url::Url::parse("https://example.com/subs/x.yaml").unwrap(),
                import_metadata("x", true),
                option,
                true,
            )
            .await
            .expect("import");
        let uid = report.created.unwrap();
        let ProfileSource::Remote { option, .. } =
            report.snapshot.items[&uid].definition.source().unwrap()
        else {
            unreachable!()
        };
        assert_eq!(option.update_interval_minutes, RemoteSyncInterval::DISABLED);
    }

    #[tokio::test]
    async fn manual_sync_persists_commit_and_scoped_safe_logs() {
        use tracing::instrument::WithSubscriber;
        use tracing_subscriber::{Layer as _, layer::SubscriberExt};

        let _parallel_dispatch =
            tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
        let capture = crate::client::jobs::capture();
        let subscriber = tracing_subscriber::registry()
            .with(
                tracing_subscriber::fmt::layer()
                    .with_writer(std::io::sink)
                    .with_filter(tracing_subscriber::filter::LevelFilter::WARN),
            )
            .with(capture.layer());

        async {
            let directory = tempdir().unwrap();
            let shutdown = CancellationToken::new();
            let tasks = TaskTracker::new();
            let client = sync_fixture(
                &directory,
                Arc::new(ok_fetch("proxies: []\n")),
                capture,
                &shutdown,
                &tasks,
            )
            .await;
            let mut profiles = Profiles::default();
            let mut item = remote_config_item("r1");
            if let Some(ProfileSource::Remote { url, .. }) = item.definition.source_mut() {
                *url = url::Url::parse("https://example.com/sub?token=private-token").unwrap();
            }
            profiles.append_item(item);
            client.replace(profiles).await.unwrap();

            let uid = ProfileId("r1".into());
            let report = client.refresh(uid.clone(), None).await.unwrap();
            assert!(
                report.snapshot.items[&uid]
                    .definition
                    .source()
                    .unwrap()
                    .materialized()
                    .updated_at
                    .is_some()
            );

            let runs = client.profile_sync_runs(uid.clone(), None).await.unwrap();
            assert_eq!(runs.items.len(), 1);
            let run = &runs.items[0];
            assert_eq!(run.trigger, "manual");
            let chimera_jobs::dto::RunStateDto::Finished { completion } = &run.state else {
                panic!("manual sync did not finish");
            };
            assert!(matches!(
                completion.outcome,
                chimera_jobs::dto::OutcomeDto::Succeeded
            ));

            let logs = client
                .profile_sync_logs(uid, run.id.clone(), None)
                .await
                .unwrap();
            let stages: Vec<_> = logs
                .items
                .iter()
                .filter_map(|entry| {
                    entry
                        .fields
                        .get("stage")
                        .map(|value| serde_json::from_str::<String>(value).unwrap())
                })
                .collect();
            assert_eq!(stages, ["started", "download", "validated", "committed"]);
            let serialized = serde_json::to_string(&logs.items).unwrap();
            assert!(!serialized.contains("private-token"));
            assert!(!serialized.contains("example.com"));

            drop(client);
            shutdown.cancel();
            tasks.close();
            tasks.wait().await;
        }
        .with_subscriber(subscriber)
        .await;
    }

    #[tokio::test]
    async fn failed_sync_retains_ten_runs_and_recovers_history_after_restart() {
        let directory = tempdir().unwrap();
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().times(12).returning(|_, _| {
            Err(anyhow::anyhow!(
                "request to https://secret.example/sub?token=private-token failed"
            ))
        });
        let client = sync_fixture(
            &directory,
            Arc::new(fetcher),
            crate::client::jobs::capture(),
            &shutdown,
            &tasks,
        )
        .await;
        let mut item = remote_config_item("r1");
        if let Some(ProfileSource::Remote { option, .. }) = item.definition.source_mut() {
            option.update_interval_minutes = RemoteSyncInterval::DISABLED;
        }
        let mut profiles = Profiles::default();
        profiles.append_item(item);
        client.replace(profiles).await.unwrap();
        let uid = ProfileId("r1".into());

        for _ in 0..12 {
            assert!(matches!(
                client.refresh(uid.clone(), None).await,
                Err(ProfilesError::RefreshFailed { .. })
            ));
        }
        crate::client::jobs::settled(&client.jobs()).await;
        let key = crate::state::profiles::jobs::sync_key(&uid);
        let first = client.profile_sync_runs(uid.clone(), None).await.unwrap();
        assert_eq!(first.items.len(), 10);
        assert!(first.next.is_none());
        for run in &first.items {
            let logs = client
                .profile_sync_logs(uid.clone(), run.id.clone(), None)
                .await
                .unwrap();
            let serialized = serde_json::to_string(&logs.items).unwrap();
            assert!(!serialized.contains("private-token"));
            assert!(!serialized.contains("secret.example"));
            let chimera_jobs::dto::RunStateDto::Finished { completion } = &run.state else {
                panic!("failed sync did not finish");
            };
            assert!(matches!(
                &completion.outcome,
                chimera_jobs::dto::OutcomeDto::Failed { code, .. }
                    if code == "subscription_download_failed"
            ));
        }

        drop(client);
        shutdown.cancel();
        tasks.close();
        tasks.wait().await;

        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let reloaded = sync_fixture(
            &directory,
            Arc::new(MockSubscriptionFetcher::new()),
            crate::client::jobs::capture(),
            &shutdown,
            &tasks,
        )
        .await;
        let recovered = reloaded.profile_sync_runs(uid, None).await.unwrap();
        assert_eq!(recovered.items.len(), 10);
        assert!(recovered.next.is_none());
        assert!(recovered.items.iter().all(|run| run.job == key));

        drop(reloaded);
        shutdown.cancel();
        tasks.close();
        tasks.wait().await;
    }

    #[tokio::test]
    async fn sync_status_summary_survives_an_unreadable_history_page() {
        let directory = tempdir().unwrap();
        let uid = ProfileId("r1".into());
        // A dangling index makes runs() fail while recovery and inspect()
        // still work. The fixture is a private database, closed before startup.
        {
            let db = redb::Database::create(directory.path().join("sync-jobs.redb")).unwrap();
            let tx = db.begin_write().unwrap();
            let key = crate::state::profiles::jobs::sync_key(&uid);
            tx.open_table(redb::TableDefinition::<(&str, u64, &str), &str>::new(
                "jobs_by_job_v1",
            ))
            .unwrap()
            .insert((key.as_str(), 1, "absent"), "absent")
            .unwrap();
            tx.commit().unwrap();
        }
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let profiles = sync_fixture(
            &directory,
            Arc::new(MockSubscriptionFetcher::new()),
            crate::client::jobs::capture(),
            &shutdown,
            &tasks,
        )
        .await;
        let mut data = Profiles::default();
        data.append_item(remote_config_item("r1"));
        profiles.replace(data).await.unwrap();
        assert!(matches!(
            profiles.profile_sync_status(uid.clone()).await,
            Err(ProfilesError::ProfileSyncJobs(chimera_jobs::Error::Journal(detail))) if detail == "orphan index"
        ));
        assert!(matches!(
            profiles.profile_sync_runs_summary(uid.clone(), None).await,
            Err(chimera_core::client::ProfileSyncReadError::Unavailable)
        ));
        let summary = profiles.profile_sync_status_summary(uid).await.unwrap();
        assert_eq!(summary.history_limit, 10);
        assert!(summary.active.is_empty());
        drop(profiles);
        shutdown.cancel();
        tasks.close();
        tasks.wait().await;
    }

    fn sync_caller(role: chimera_contracts::auth::Role) -> chimera_rpc::registry::RpcCaller {
        use chimera_contracts::auth::{AuthContext, Grant, Principal};
        chimera_rpc::registry::RpcCaller::new(
            AuthContext::new(
                Principal::Token {
                    id: "sync-reader".into(),
                    name: "sync-reader".into(),
                },
                Grant::Role(role),
            ),
            chimera_rpc_protocol::RpcOwner::new("sync-reader".into()),
        )
    }

    async fn failed_http_sync(
        directory: &TempDir,
        shutdown: &CancellationToken,
        tasks: &TaskTracker,
    ) -> ProfilesClient {
        let mut fetcher = MockSubscriptionFetcher::new();
        fetcher.expect_fetch().once().returning(|_, _| {
            Err(SubscriptionFetchError::SubscriptionHttpStatus { status: 503 }.into())
        });
        let profiles = sync_fixture(
            directory,
            Arc::new(fetcher),
            crate::client::jobs::capture(),
            shutdown,
            tasks,
        )
        .await;
        let mut data = Profiles::default();
        let mut remote = remote_config_item("r1");
        let Some(ProfileSource::Remote { url, option, .. }) = remote.definition.source_mut() else {
            panic!("fixture requires a remote profile");
        };
        *url = url::Url::parse("https://sentinel.invalid/?token=fixture-secret").unwrap();
        option.update_interval_minutes = RemoteSyncInterval::DISABLED;
        data.append_item(remote);
        data.append_item(file_config_item("local1"));
        profiles.replace(data).await.unwrap();
        let uid = ProfileId("r1".into());
        assert!(matches!(
            profiles.refresh(uid.clone(), None).await,
            Err(ProfilesError::FetchSubscription {
                source: SubscriptionFetchError::SubscriptionHttpStatus { status: 503 },
                ..
            })
        ));
        crate::client::jobs::settled(&profiles.jobs()).await;
        profiles
    }

    async fn assert_sync_rpc_access(rpc: &chimera_rpc::registry::UnifiedRpc, run_id: &str) {
        use chimera_contracts::auth::Role;
        use chimera_rpc::audit::RpcTransport::Http;
        use serde_json::json;

        let viewer = sync_caller(Role::Viewer);
        for (command, params) in [
            ("get_profile_sync_status", json!({"uid":"r1"})),
            ("get_profile_sync_runs", json!({"uid":"r1","after":null})),
            (
                "get_profile_sync_logs",
                json!({"uid":"r1", "run":run_id, "after":null}),
            ),
        ] {
            assert_eq!(
                rpc.call(Http, command, viewer.clone(), params)
                    .await
                    .unwrap_err()
                    .kind,
                "forbidden"
            );
        }
        for (params, kind) in [
            (
                json!({"uid":"missing-sentinel", "after":null}),
                "unknown_profile",
            ),
            (json!({"uid":"local1", "after":null}), "not_remote"),
            (
                json!({"uid":"r1","after":{"sequence":"sentinel","id":"not-an-id"}}),
                "invalid_cursor",
            ),
        ] {
            for role in [Role::Viewer, Role::Operator] {
                let error = rpc
                    .call(
                        Http,
                        "get_profile_sync_runs_summary",
                        sync_caller(role),
                        params.clone(),
                    )
                    .await
                    .unwrap_err();
                assert_eq!(
                    error.domain_error.as_deref().map(|failure| &failure.0),
                    Some(&json!({"domain":"profile_sync_read","error":{"kind":kind}})),
                    "{role:?} should retain a structured {kind} error"
                );
                assert!(!serde_json::to_string(&error).unwrap().contains("sentinel"));
            }
        }
    }

    fn assert_redacted_sync_data(page: &serde_json::Value, summary: &serde_json::Value) {
        for field in ["source", "registration_error", "latest_run_sequence"] {
            assert!(summary.get(field).is_none(), "{field}");
        }
        for field in [
            "job",
            "definition_version",
            "last_log_sequence",
            "dropped_log_count",
        ] {
            assert!(page["items"][0].get(field).is_none(), "{field}");
        }
        for value in [page, summary] {
            let wire = value.to_string();
            assert!(!wire.contains("sentinel") && !wire.contains("fixture-secret"));
        }
    }

    async fn assert_sync_summaries(
        client: &super::super::ChimeraClient,
        uid: ProfileId,
        run_id: &str,
        history_limit: usize,
    ) {
        use chimera_contracts::auth::Role;
        use chimera_rpc::audit::RpcTransport::Http;
        use serde_json::json;

        let rpc = client.rpc().unwrap();
        let viewer = sync_caller(Role::Viewer);
        let query = json!({"uid": "r1", "after": null});
        let page = rpc
            .call(Http, "get_profile_sync_runs_summary", viewer.clone(), query)
            .await
            .unwrap();
        let summary = rpc
            .call(
                Http,
                "get_profile_sync_status_summary",
                viewer.clone(),
                json!({"uid":"r1"}),
            )
            .await
            .unwrap();
        assert_eq!(page["items"][0]["id"], run_id);
        assert_eq!(page["items"][0]["state"]["outcome"], "failed");
        assert!(!page.to_string().contains("subscription_http_status"));
        assert!(!page.to_string().contains("HTTP 503"));
        assert_eq!(summary["history_limit"], history_limit);
        assert_eq!(
            page,
            serde_json::to_value(
                client
                    .profile_sync_runs_summary(uid.clone(), None)
                    .await
                    .unwrap()
            )
            .unwrap()
        );
        assert_eq!(
            summary,
            serde_json::to_value(client.profile_sync_status_summary(uid).await.unwrap()).unwrap()
        );
        assert_redacted_sync_data(&page, &summary);
    }

    #[tokio::test]
    async fn sync_queries_share_the_journal_and_keep_full_details_out_of_public_rpc() {
        use chimera_contracts::auth::Role;
        use chimera_rpc::audit::RpcTransport::Http;
        use serde_json::json;

        let directory = tempdir().unwrap();
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let profiles = failed_http_sync(&directory, &shutdown, &tasks).await;
        let uid = ProfileId("r1".into());
        let (mut client, _events) = super::super::tests::recording_client(false).await;
        client.configure_test_inner(|inner| inner.shared.test_set_typed_profiles(profiles.clone()));
        let rpc = client.rpc().unwrap();
        let full = client.profile_sync_runs(uid.clone(), None).await.unwrap();
        assert_eq!(full.items.len(), 1);
        let run = &full.items[0];
        let chimera_jobs::dto::RunStateDto::Finished { completion } = &run.state else {
            panic!("sync must have completed");
        };
        assert!(matches!(
            &completion.outcome,
            chimera_jobs::dto::OutcomeDto::Failed { code, message }
            if code == "subscription_http_status" && message == "Subscription server returned HTTP 503"
        ));
        let status = client.profile_sync_status(uid.clone()).await.unwrap();
        assert_eq!(
            status.latest_run_sequence.as_ref(),
            Some(&run.admission_sequence)
        );

        assert_sync_summaries(&client, uid, &run.id, status.history_limit).await;
        assert_sync_rpc_access(rpc, &run.id).await;
        let history = rpc
            .call(
                Http,
                "get_profile_sync_runs",
                sync_caller(Role::Operator),
                json!({"uid":"r1","after":null}),
            )
            .await
            .unwrap();
        assert_eq!(history, serde_json::to_value(&full).unwrap());

        drop(client);
        drop(profiles);
        shutdown.cancel();
        tasks.close();
        tasks.wait().await;
    }

    #[tokio::test]
    async fn sync_history_rejects_local_profiles_and_runs_from_other_profiles() {
        let directory = tempdir().unwrap();
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let client = sync_fixture(
            &directory,
            Arc::new(ok_fetch("proxies: []\n")),
            crate::client::jobs::capture(),
            &shutdown,
            &tasks,
        )
        .await;
        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        profiles.append_item(remote_config_item("r2"));
        profiles.append_item(file_config_item("local1"));
        client.replace(profiles).await.unwrap();

        let uid = ProfileId("r1".into());
        client.refresh(uid.clone(), None).await.unwrap();
        let run_page = client.profile_sync_runs(uid, None).await.unwrap();
        let run = &run_page.items[0];
        assert!(matches!(
            client.profile_sync_status(ProfileId("local1".into())).await,
            Err(ProfilesError::NotARemoteProfile)
        ));
        assert!(matches!(
            client
                .profile_sync_runs(ProfileId("local1".into()), None)
                .await,
            Err(ProfilesError::NotARemoteProfile)
        ));
        assert!(matches!(
            client
                .profile_sync_logs(ProfileId("r2".into()), run.id.clone(), None)
                .await,
            Err(ProfilesError::ProfileSyncJobs(
                chimera_jobs::Error::NotFound
            ))
        ));

        drop(client);
        shutdown.cancel();
        tasks.close();
        tasks.wait().await;
    }

    #[tokio::test]
    async fn dropping_sync_waiter_keeps_the_download_owned_and_rejects_overlap() {
        let directory = tempdir().unwrap();
        let shutdown = CancellationToken::new();
        let tasks = TaskTracker::new();
        let (started, started_rx) = tokio::sync::oneshot::channel();
        let release = Arc::new(tokio::sync::Notify::new());
        let fetcher = HoldingFetcher {
            started: std::sync::Mutex::new(Some(started)),
            release: release.clone(),
        };
        let client = sync_fixture(
            &directory,
            Arc::new(fetcher),
            crate::client::jobs::capture(),
            &shutdown,
            &tasks,
        )
        .await;
        let mut profiles = Profiles::default();
        profiles.append_item(remote_config_item("r1"));
        client.replace(profiles).await.unwrap();
        let uid = ProfileId("r1".into());

        let caller = tokio::spawn({
            let client = client.clone();
            let uid = uid.clone();
            async move { client.refresh(uid, None).await }
        });
        started_rx.await.unwrap();
        caller.abort();
        let _ = caller.await;
        assert!(matches!(
            client.refresh(uid.clone(), None).await,
            Err(ProfilesError::ProfileSyncJobs(chimera_jobs::Error::Busy))
        ));

        release.notify_one();
        wait_for_updated_at(&client, "r1").await;
        crate::client::jobs::settled(&client.jobs()).await;
        let runs = client.profile_sync_runs(uid.clone(), None).await.unwrap();
        assert_eq!(runs.items.len(), 1);
        assert!(matches!(
            &runs.items[0].state,
            chimera_jobs::dto::RunStateDto::Finished { completion }
                if matches!(completion.outcome, chimera_jobs::dto::OutcomeDto::Succeeded)
        ));

        drop(client);
        shutdown.cancel();
        tasks.close();
        tasks.wait().await;
    }
}
