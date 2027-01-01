//! Shared application configuration source owner.
use crate::state::{
    ConditionalReplaceResult,
    application::{
        ApplicationActor, ApplicationActorArgs, ApplicationActorMessage, ApplicationSnapshot,
    },
    mirror::{PreparedTypedReplace, VergeLegacyBridge},
};
use crate::state::{
    config_error::{ConfigError, OwnerStoppedSnafu},
    mutation::ports::{Attribution, CheckOptions},
};
use anyhow::Context as _;
use camino::Utf8PathBuf;
use chimera_config::application::{ChimeraAppConfig, ChimeraAppConfigPatch, ReleaseChannel};
use chimera_runtime_values::mutation::ConfigDomain;
use chimera_state_engine::{PersistentStateManagerSetup, StateSnapshot, Version};
use ractor::{Actor, ActorRef, RpcReplyPort, rpc::CallResult};
use std::sync::Arc;
#[cfg(any(test, feature = "test-support"))]
use struct_patch::Patch;
#[derive(Clone)]
pub struct ApplicationClient {
    pub(super) mutations: crate::state::mutation::MutationCoordinator,
    #[cfg(not(any(test, feature = "test-support")))]
    inner: Arc<ApplicationClientInner>,
    #[cfg(any(test, feature = "test-support"))]
    inner: Arc<ApplicationFixture>,
}

struct ApplicationClientInner {
    actor_ref: ActorRef<ApplicationActorMessage>,
    snapshot: StateSnapshot<ChimeraAppConfig>,
    settings_changes: tokio::sync::watch::Receiver<ChimeraAppConfig>,
}

#[cfg(any(test, feature = "test-support"))]
enum ApplicationFixture {
    Actor(ApplicationClientInner),
    Static {
        // Keep the test document and its version under the same lock so the
        // compatibility backend exercises the real source actor's CAS fence.
        state: parking_lot::RwLock<(ChimeraAppConfig, u64)>,
        settings_changes: tokio::sync::watch::Sender<ChimeraAppConfig>,
    },
}

impl ApplicationClient {
    #[cfg(any(test, feature = "test-support"))]
    pub fn legacy() -> anyhow::Result<Self> {
        Ok(Self::static_state(ChimeraAppConfig::default()))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn static_state(state: ChimeraAppConfig) -> Self {
        let (settings_changes, _) = tokio::sync::watch::channel(state.clone());
        Self {
            mutations: crate::state::mutation::MutationCoordinator::isolated(),
            inner: Arc::new(ApplicationFixture::Static {
                state: parking_lot::RwLock::new((state, 0)),
                settings_changes,
            }),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn new(
        config_path: Utf8PathBuf,
        seed: ChimeraAppConfig,
        bridge: Arc<dyn VergeLegacyBridge>,
        build_channel: ReleaseChannel,
    ) -> anyhow::Result<Self> {
        Self::new_with_mutations(
            config_path,
            seed,
            bridge,
            build_channel,
            crate::state::mutation::MutationCoordinator::isolated(),
            tokio_util::sync::CancellationToken::new(),
        )
        .await
    }

    pub async fn new_with_mutations(
        config_path: Utf8PathBuf,
        seed: ChimeraAppConfig,
        bridge: Arc<dyn VergeLegacyBridge>,
        build_channel: ReleaseChannel,
        mutations: crate::state::mutation::MutationCoordinator,
        shutdown: tokio_util::sync::CancellationToken,
    ) -> anyhow::Result<Self> {
        // An existing but unreadable node, including a dangling symlink, must
        // fail rather than silently substituting the legacy/default seed.
        let should_load = chimera_migration::fs::config_node_exists(config_path.as_std_path())
            .with_context(|| format!("failed to inspect application config {config_path}"))?;
        let config_path = if should_load {
            let metadata = std::fs::symlink_metadata(config_path.as_std_path())
                .with_context(|| format!("failed to inspect application config {config_path}"))?;
            if metadata.file_type().is_symlink() && config_path.exists() {
                let resolved =
                    std::fs::canonicalize(config_path.as_std_path()).with_context(|| {
                        format!("failed to resolve application config {config_path}")
                    })?;
                Utf8PathBuf::from_path_buf(resolved).map_err(|path| {
                    anyhow::anyhow!(
                        "resolved application config path is not UTF-8: {}",
                        path.display()
                    )
                })?
            } else {
                config_path
            }
        } else {
            config_path
        };
        let setup = PersistentStateManagerSetup::<ChimeraAppConfig>::builder()
            .config_path(config_path)
            .assemble();
        let mut seed = seed;
        seed.release_channel = Some(build_channel.resolve(seed.release_channel));
        let mut manager = if should_load {
            setup
                .load()
                .await
                .context("failed to load application persistent state manager")?
        } else {
            setup.from_state(seed)
        };
        let mut initial = manager.snapshot_handle().load().state.clone();
        let channel = match initial.release_channel {
            Some(ReleaseChannel::Nightly) if build_channel != ReleaseChannel::Nightly => {
                build_channel
            }
            preference => build_channel.resolve(preference),
        };
        if initial.release_channel != Some(channel) {
            initial.release_channel = Some(channel);
            manager
                .upsert(initial)
                .await
                .context("failed to normalize installed release channel")?;
        }
        Self::from_manager(mutations, manager, build_channel, bridge, shutdown).await
    }

    /// Takes ownership of an already loaded document before spawning its actor.
    pub(crate) async fn from_manager(
        mutations: crate::state::mutation::MutationCoordinator,
        manager: chimera_state_engine::PersistentStateManager<ChimeraAppConfig>,
        build_channel: ReleaseChannel,
        bridge: Arc<dyn VergeLegacyBridge>,
        shutdown: tokio_util::sync::CancellationToken,
    ) -> anyhow::Result<Self> {
        let snapshot = manager.snapshot_handle();
        crate::state::application::validate_network_automation_policy(&snapshot.load().state)
            .context("invalid persisted network automation policy")?;
        let (settings_changes, receiver) =
            tokio::sync::watch::channel(snapshot.load().state.clone());

        let (actor_ref, _handle) = Actor::spawn(
            None,
            ApplicationActor,
            ApplicationActorArgs {
                mutations: mutations.clone(),
                shutdown,
                manager,
                bridge: bridge.clone(),
                build_channel,
                settings_changes,
            },
        )
        .await
        .context("failed to spawn application actor")?;

        let inner = ApplicationClientInner {
            actor_ref,
            snapshot,
            settings_changes: receiver,
        };
        let client = Self {
            mutations,
            #[cfg(not(any(test, feature = "test-support")))]
            inner: Arc::new(inner),
            #[cfg(any(test, feature = "test-support"))]
            inner: Arc::new(ApplicationFixture::Actor(inner)),
        };

        let loaded = client.snapshot().state;
        chimera_config::application::validate_update_sources(&loaded.update_sources)
            .map_err(anyhow::Error::msg)
            .context("invalid persisted application update sources")?;
        bridge
            .prepare(&loaded)
            .context("failed to prepare loaded application legacy mirror")?
            .apply();

        Ok(client)
    }

    /// Read-only ref RuntimeGate source handle. No RPC into a source actor
    /// waiting for a runtime apply, and no independent persisted-state copy.
    #[cfg(not(any(test, feature = "test-support")))]
    pub fn snapshot_handle(&self) -> StateSnapshot<ChimeraAppConfig> {
        self.inner.snapshot.clone()
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn committed_snapshot_handle(&self) -> anyhow::Result<StateSnapshot<ChimeraAppConfig>> {
        match self.inner.as_ref() {
            ApplicationFixture::Actor(ApplicationClientInner { snapshot, .. }) => {
                Ok(snapshot.clone())
            }
            #[cfg(any(test, feature = "test-support"))]
            ApplicationFixture::Static { .. } => anyhow::bail!(
                "test-only unversioned application fixture has no persistent state handle"
            ),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn get_typed(&self) -> ChimeraAppConfig {
        match self.inner.as_ref() {
            ApplicationFixture::Actor(ApplicationClientInner { snapshot, .. }) => {
                snapshot.load().state.clone()
            }
            #[cfg(any(test, feature = "test-support"))]
            ApplicationFixture::Static { state, .. } => state.read().0.clone(),
        }
    }

    /// Every successful typed application source commit publishes a complete
    /// snapshot. Rejected, conflicting or failed persistence never emits.
    #[allow(dead_code)]
    #[cfg(not(any(test, feature = "test-support")))]
    pub fn subscribe_settings_changes(&self) -> tokio::sync::watch::Receiver<ChimeraAppConfig> {
        self.inner.settings_changes.clone()
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn subscribe_settings_changes(&self) -> tokio::sync::watch::Receiver<ChimeraAppConfig> {
        match self.inner.as_ref() {
            ApplicationFixture::Actor(inner) => inner.settings_changes.clone(),
            ApplicationFixture::Static {
                settings_changes, ..
            } => settings_changes.subscribe(),
        }
    }

    #[cfg(not(any(test, feature = "test-support")))]
    pub(crate) fn load(
        &self,
    ) -> std::sync::Arc<chimera_state_engine::VersionedState<ChimeraAppConfig>> {
        self.inner.snapshot.load()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn load(
        &self,
    ) -> std::sync::Arc<chimera_state_engine::VersionedState<ChimeraAppConfig>> {
        let snapshot = self.snapshot();
        std::sync::Arc::new(chimera_state_engine::VersionedState {
            state: snapshot.state,
            version: snapshot.version,
        })
    }

    #[cfg(not(any(test, feature = "test-support")))]
    pub fn snapshot(&self) -> ApplicationSnapshot {
        ApplicationSnapshot::from_versioned(&self.inner.snapshot.load())
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn snapshot(&self) -> ApplicationSnapshot {
        match self.inner.as_ref() {
            ApplicationFixture::Actor(ApplicationClientInner { snapshot, .. }) => {
                ApplicationSnapshot::from_versioned(&snapshot.load())
            }
            #[cfg(any(test, feature = "test-support"))]
            ApplicationFixture::Static { state, .. } => {
                let source = state.read();
                ApplicationSnapshot {
                    state: source.0.clone(),
                    version: chimera_state_engine::Version::new(source.1),
                    reaches_runtime: false,
                    operation_id: None,
                }
            }
        }
    }

    pub async fn get(&self) -> anyhow::Result<ApplicationSnapshot> {
        Ok(self.snapshot())
    }

    pub async fn patch(
        &self,
        patch: ChimeraAppConfigPatch,
    ) -> Result<ApplicationSnapshot, ConfigError> {
        self.patch_for(patch, Attribution::default()).await
    }

    /// [`Self::patch`] on behalf of `attribution`.
    pub(crate) async fn patch_for(
        &self,
        patch: ChimeraAppConfigPatch,
        attribution: Attribution,
    ) -> Result<ApplicationSnapshot, ConfigError> {
        #[cfg(any(test, feature = "test-support"))]
        if let ApplicationFixture::Static {
            state,
            settings_changes,
        } = self.inner.as_ref()
        {
            let mut source = state.write();
            let next_version = source
                .1
                .checked_add(1)
                .expect("test application version overflow");
            let before = source.0.clone();
            let mut candidate = before.clone();
            candidate.apply(patch);
            candidate
                .remote_access
                .validate()
                .map_err(|reason| ConfigError::InvalidRemoteAccess { reason })?;
            candidate
                .core_logs
                .validate()
                .map_err(|reason| ConfigError::InvalidCoreLogs {
                    reason: reason.into(),
                })?;
            candidate.network_automation.validate().map_err(|error| {
                ConfigError::InvalidNetworkAutomation {
                    reason: error.to_string(),
                }
            })?;
            let reaches_runtime =
                crate::state::mutation::impact::reaches_runtime(&before, &candidate, &[]);
            source.0 = candidate.clone();
            source.1 = next_version;
            let snapshot = ApplicationSnapshot {
                state: candidate,
                version: chimera_state_engine::Version::new(source.1),
                reaches_runtime,
                operation_id: reaches_runtime.then(chimera_core_manager::OperationId::generate),
            };
            drop(source);
            settings_changes.send_replace(snapshot.state.clone());
            return Ok(snapshot);
        }

        self.call(
            |reply| ApplicationActorMessage::Patch {
                patch,
                attribution,
                reply,
            },
            None,
        )
        .await
    }

    pub async fn replace(
        &self,
        state: ChimeraAppConfig,
    ) -> Result<ApplicationSnapshot, ConfigError> {
        self.replace_for(state, None, Attribution::default()).await
    }

    /// Replace on behalf of the caller, optionally requiring its source version.
    pub(crate) async fn replace_for(
        &self,
        state: ChimeraAppConfig,
        expected: Option<Version>,
        attribution: Attribution,
    ) -> Result<ApplicationSnapshot, ConfigError> {
        self.call(
            |reply| ApplicationActorMessage::Replace {
                state,
                expected,
                attribution,
                reply,
            },
            None,
        )
        .await
    }

    pub(crate) async fn validate_sync(
        &self,
        state: ChimeraAppConfig,
        expected: Version,
    ) -> Result<(), ConfigError> {
        self.call(
            |reply| ApplicationActorMessage::Validate {
                state,
                expected,
                reply,
            },
            None,
        )
        .await
    }

    async fn call<F, T: Send + 'static>(
        &self,
        make: F,
        timeout: Option<std::time::Duration>,
    ) -> Result<T, ConfigError>
    where
        F: FnOnce(RpcReplyPort<Result<T, ConfigError>>) -> ApplicationActorMessage,
    {
        #[cfg(not(any(test, feature = "test-support")))]
        let actor_ref = &self.inner.actor_ref;
        #[cfg(any(test, feature = "test-support"))]
        let actor_ref = match self.inner.as_ref() {
            ApplicationFixture::Actor(inner) => &inner.actor_ref,
            ApplicationFixture::Static { .. } => {
                return OwnerStoppedSnafu {
                    domain: ConfigDomain::Application,
                }
                .fail();
            }
        };
        match actor_ref.call(make, timeout).await {
            Ok(CallResult::Success(result)) => result,
            Ok(CallResult::SenderError) | Err(_) => OwnerStoppedSnafu {
                domain: ConfigDomain::Application,
            }
            .fail(),
            Ok(CallResult::Timeout) => {
                unreachable!("application config calls are made without a timeout")
            }
        }
    }

    pub(super) async fn replace_requested(
        &self,
        expected: chimera_state_engine::Version,
        state: ChimeraAppConfig,
        options: CheckOptions,
        requested: Vec<crate::client::effects::plan::EffectKind>,
    ) -> Result<ApplicationSnapshot, ConfigError> {
        self.call(
            |reply| ApplicationActorMessage::ReplaceRequested {
                expected,
                state,
                options,
                requested,
                attribution: Attribution::current(),
                reply,
            },
            None,
        )
        .await
    }

    pub async fn prepare_replace(
        &self,
        state: ChimeraAppConfig,
    ) -> anyhow::Result<PreparedTypedReplace<ChimeraAppConfig>> {
        #[cfg(not(any(test, feature = "test-support")))]
        let actor_ref = &self.inner.actor_ref;
        #[cfg(any(test, feature = "test-support"))]
        let actor_ref = match self.inner.as_ref() {
            ApplicationFixture::Actor(inner) => &inner.actor_ref,
            ApplicationFixture::Static { .. } => {
                crate::state::application::validate_network_automation_policy(&state)?;
                return Ok(PreparedTypedReplace::new(
                    state,
                    Box::new(crate::state::mirror::NoopPreparedLegacyMirror),
                ));
            }
        };

        match actor_ref
            .call(
                |reply| ApplicationActorMessage::PrepareReplace { state, reply },
                None,
            )
            .await?
        {
            CallResult::Success(result) => result,
            CallResult::SenderError => anyhow::bail!("application actor reply dropped"),
            CallResult::Timeout => anyhow::bail!("application actor call timed out"),
        }
    }

    pub async fn replace_prepared_if_version(
        &self,
        expected_version: chimera_state_engine::Version,
        prepared: PreparedTypedReplace<ChimeraAppConfig>,
    ) -> anyhow::Result<ConditionalReplaceResult<ApplicationSnapshot>> {
        #[cfg(not(any(test, feature = "test-support")))]
        let actor_ref = &self.inner.actor_ref;
        #[cfg(any(test, feature = "test-support"))]
        let actor_ref = match self.inner.as_ref() {
            ApplicationFixture::Actor(inner) => &inner.actor_ref,
            ApplicationFixture::Static {
                state,
                settings_changes,
            } => {
                let mut source = state.write();
                if source.1 != *expected_version {
                    return Ok(ConditionalReplaceResult::Conflict {
                        actual_version: source.1,
                    });
                }
                let next_version = source
                    .1
                    .checked_add(1)
                    .context("test application version overflow")?;
                let (next, mirror) = prepared.into_parts();
                crate::state::application::validate_network_automation_policy(&next)?;
                let reaches_runtime =
                    crate::state::mutation::impact::reaches_runtime(&source.0, &next, &[]);
                source.0 = next.clone();
                source.1 = next_version;
                let version = source.1;
                drop(source);
                mirror.apply();
                settings_changes.send_replace(next.clone());
                return Ok(ConditionalReplaceResult::Replaced(ApplicationSnapshot {
                    state: next,
                    version: chimera_state_engine::Version::new(version),
                    reaches_runtime,
                    operation_id: reaches_runtime.then(chimera_core_manager::OperationId::generate),
                }));
            }
        };

        match actor_ref
            .call(
                |reply| ApplicationActorMessage::ReplacePreparedIfVersion {
                    expected_version,
                    prepared,
                    reply,
                },
                None,
            )
            .await?
        {
            CallResult::Success(result) => result,
            CallResult::SenderError => anyhow::bail!("application actor reply dropped"),
            CallResult::Timeout => anyhow::bail!("application actor call timed out"),
        }
    }
}

impl Drop for ApplicationClientInner {
    fn drop(&mut self) {
        self.actor_ref.stop(None);
    }
}
