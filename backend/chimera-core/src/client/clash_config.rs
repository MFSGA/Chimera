//! Shared Clash desired configuration source owner.
use crate::state::{
    ConditionalReplaceResult,
    clash_config::{
        ClashConfigActor, ClashConfigActorArgs, ClashConfigActorMessage, ClashConfigSnapshot,
    },
    mirror::{ClashLegacyBridge, PreparedTypedReplace},
};
use crate::state::{
    config_error::{ConfigError, OwnerStoppedSnafu},
    mutation::ports::{Attribution, CheckOptions},
};
use anyhow::{Context as _, Result};
use camino::Utf8PathBuf;
use chimera_config::{
    application::ChimeraAppConfig,
    clash::config::{
        ClashConfig, ClashConfigPatch, TransparentProxyMode, overrides::ClashGuardOverridesPatch,
    },
};
use chimera_runtime_values::mutation::ConfigDomain;
use chimera_state_engine::{PersistentStateManagerSetup, StateSnapshot};
use ractor::{Actor, ActorRef, RpcReplyPort, rpc::CallResult};
use std::sync::Arc;
use struct_patch::Patch as _;
#[derive(Clone)]
pub struct ClashConfigClient {
    #[cfg(not(any(test, feature = "test-support")))]
    inner: Arc<ClashConfigClientInner>,
    #[cfg(any(test, feature = "test-support"))]
    inner: Arc<ClashConfigFixture>,
}

struct ClashConfigClientInner {
    actor_ref: ActorRef<ClashConfigActorMessage>,
    snapshot: StateSnapshot<ClashConfig>,
}

#[cfg(any(test, feature = "test-support"))]
enum ClashConfigFixture {
    Actor(ClashConfigClientInner),
    Static {
        // The compatibility fixture must expose real monotonic versions or
        // the committed-version fence mistakes a successful write for a race.
        state: parking_lot::RwLock<(ClashConfig, u64)>,
    },
}

impl ClashConfigClient {
    #[cfg(any(test, feature = "test-support"))]
    pub fn legacy() -> anyhow::Result<Self> {
        Self::legacy_with(ClashConfig::default())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn legacy_with(config: ClashConfig) -> anyhow::Result<Self> {
        Ok(Self::with_state(ClashConfigFixture::Static {
            state: parking_lot::RwLock::new((config, 0)),
        }))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn new(
        config_path: Utf8PathBuf,
        seed: ClashConfig,
        bridge: Arc<dyn ClashLegacyBridge>,
    ) -> anyhow::Result<Self> {
        Self::new_with_mutations(
            config_path,
            seed,
            bridge,
            crate::state::mutation::MutationCoordinator::isolated(),
            tokio_util::sync::CancellationToken::new(),
        )
        .await
    }

    pub async fn new_with_mutations(
        config_path: Utf8PathBuf,
        seed: ClashConfig,
        bridge: Arc<dyn ClashLegacyBridge>,
        mutations: crate::state::mutation::MutationCoordinator,
        shutdown: tokio_util::sync::CancellationToken,
    ) -> anyhow::Result<Self> {
        // Ref's typed client fails on malformed config; also keep existing
        // dangling links and inaccessible nodes from becoming default seeds.
        let should_load = chimera_migration::fs::config_node_exists(config_path.as_std_path())
            .with_context(|| format!("failed to inspect clash config {config_path}"))?;
        let setup = PersistentStateManagerSetup::<ClashConfig>::builder()
            .config_path(config_path)
            .assemble();
        let manager = if should_load {
            setup
                .load()
                .await
                .context("failed to load clash persistent state manager")?
        } else {
            setup.from_state(seed)
        };
        Self::from_manager(mutations, manager, bridge, shutdown).await
    }

    /// Takes ownership of an already loaded document before spawning its actor.
    pub(crate) async fn from_manager(
        mutations: crate::state::mutation::MutationCoordinator,
        manager: chimera_state_engine::PersistentStateManager<ClashConfig>,

        bridge: Arc<dyn ClashLegacyBridge>,
        shutdown: tokio_util::sync::CancellationToken,
    ) -> anyhow::Result<Self> {
        let snapshot = manager.snapshot_handle();
        let (actor_ref, _handle) = Actor::spawn(
            None,
            ClashConfigActor,
            ClashConfigActorArgs {
                mutations,
                shutdown,
                manager,
                bridge: bridge.clone(),
            },
        )
        .await
        .context("failed to spawn clash config actor")?;

        let inner = ClashConfigClientInner {
            actor_ref,
            snapshot,
        };
        let client = Self {
            #[cfg(not(any(test, feature = "test-support")))]
            inner: Arc::new(inner),
            #[cfg(any(test, feature = "test-support"))]
            inner: Arc::new(ClashConfigFixture::Actor(inner)),
        };
        bridge
            .prepare(&client.snapshot().state)
            .context("failed to prepare loaded clash legacy mirror")?
            .apply();
        Ok(client)
    }

    #[cfg(any(test, feature = "test-support"))]
    fn with_state(state: ClashConfigFixture) -> Self {
        Self {
            inner: Arc::new(state),
        }
    }

    /// Read-only ref RuntimeGate source handle, shared with the exact
    /// committing actor. An isolated fixture has no backing persisted manager.
    #[cfg(not(any(test, feature = "test-support")))]
    pub fn snapshot_handle(&self) -> StateSnapshot<ClashConfig> {
        self.inner.snapshot.clone()
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn committed_snapshot_handle(&self) -> anyhow::Result<StateSnapshot<ClashConfig>> {
        match self.inner.as_ref() {
            ClashConfigFixture::Actor(ClashConfigClientInner { snapshot, .. }) => {
                Ok(snapshot.clone())
            }
            #[cfg(any(test, feature = "test-support"))]
            ClashConfigFixture::Static { .. } => {
                anyhow::bail!("test-only Clash fixture has no persistent state handle")
            }
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn get_typed(&self) -> ClashConfig {
        match self.inner.as_ref() {
            ClashConfigFixture::Actor(ClashConfigClientInner { snapshot, .. }) => {
                snapshot.load().state.clone()
            }
            #[cfg(any(test, feature = "test-support"))]
            ClashConfigFixture::Static { state } => state.read().0.clone(),
        }
    }

    pub fn get(&self) -> Result<ClashConfig> {
        Ok(self.snapshot().state)
    }

    #[cfg(not(any(test, feature = "test-support")))]
    pub(crate) fn load(&self) -> std::sync::Arc<chimera_state_engine::VersionedState<ClashConfig>> {
        self.inner.snapshot.load()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn load(&self) -> std::sync::Arc<chimera_state_engine::VersionedState<ClashConfig>> {
        let snapshot = self.snapshot();
        std::sync::Arc::new(chimera_state_engine::VersionedState {
            state: snapshot.state,
            version: snapshot.version,
        })
    }

    #[cfg(not(any(test, feature = "test-support")))]
    pub fn snapshot(&self) -> ClashConfigSnapshot {
        ClashConfigSnapshot::from_versioned(&self.inner.snapshot.load())
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn snapshot(&self) -> ClashConfigSnapshot {
        match self.inner.as_ref() {
            ClashConfigFixture::Actor(ClashConfigClientInner { snapshot, .. }) => {
                ClashConfigSnapshot::from_versioned(&snapshot.load())
            }
            #[cfg(any(test, feature = "test-support"))]
            ClashConfigFixture::Static { state } => {
                let source = state.read();
                ClashConfigSnapshot {
                    state: source.0.clone(),
                    version: chimera_state_engine::Version::new(source.1),
                    reaches_runtime: false,
                    operation_id: None,
                }
            }
        }
    }
    pub async fn patch(&self, patch: ClashConfigPatch) -> Result<ClashConfigSnapshot, ConfigError> {
        self.patch_for(patch, Attribution::default()).await
    }

    /// [`Self::patch`] on behalf of `attribution`.
    pub(crate) async fn patch_for(
        &self,
        patch: ClashConfigPatch,
        attribution: Attribution,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        self.call(
            |reply| ClashConfigActorMessage::Patch {
                patch,
                attribution,
                reply,
            },
            None,
        )
        .await
    }

    /// Patches after checking what only both configs together can decide:
    /// transparent capture against the selected core and service mode.
    pub(crate) async fn patch_validated(
        &self,
        application: &ChimeraAppConfig,
        patch: ClashConfigPatch,
        attribution: Attribution,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        let mut candidate = self.snapshot().state;
        candidate.apply(patch.clone());
        candidate
            .validate_transparent_proxy(application.core, cfg!(target_os = "linux"))
            .map_err(|source| ConfigError::InvalidTransparentProxy { source })?;
        if candidate.transparent_proxy.mode != TransparentProxyMode::Disabled
            && !application.enable_service_mode
        {
            return Err(ConfigError::TransparentProxyRequiresServiceMode);
        }
        self.patch_for(patch, attribution).await
    }

    pub async fn patch_overrides(
        &self,
        patch: ClashGuardOverridesPatch,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        self.patch_overrides_for(patch, Attribution::default())
            .await
    }

    /// [`Self::patch_overrides`] on behalf of `attribution`.
    pub(crate) async fn patch_overrides_for(
        &self,
        patch: ClashGuardOverridesPatch,
        attribution: Attribution,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        self.call(
            |reply| ClashConfigActorMessage::PatchOverrides {
                patch,
                attribution,
                reply,
            },
            None,
        )
        .await
    }

    pub async fn replace(&self, state: ClashConfig) -> Result<ClashConfigSnapshot, ConfigError> {
        self.replace_for(state, None, Attribution::default()).await
    }

    pub(crate) async fn replace_for(
        &self,
        state: ClashConfig,
        expected: Option<chimera_state_engine::Version>,
        attribution: Attribution,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        self.call(
            |reply| ClashConfigActorMessage::Replace {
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
        state: ClashConfig,
        expected: chimera_state_engine::Version,
    ) -> Result<(), ConfigError> {
        self.call(
            |reply| ClashConfigActorMessage::Validate {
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
        F: FnOnce(RpcReplyPort<Result<T, ConfigError>>) -> ClashConfigActorMessage,
    {
        #[cfg(not(any(test, feature = "test-support")))]
        let actor_ref = &self.inner.actor_ref;
        #[cfg(any(test, feature = "test-support"))]
        let actor_ref = match self.inner.as_ref() {
            ClashConfigFixture::Actor(inner) => &inner.actor_ref,
            ClashConfigFixture::Static { .. } => {
                return OwnerStoppedSnafu {
                    domain: ConfigDomain::Clash,
                }
                .fail();
            }
        };
        match actor_ref.call(make, timeout).await {
            Ok(CallResult::Success(result)) => result,
            Ok(CallResult::SenderError) | Err(_) => OwnerStoppedSnafu {
                domain: ConfigDomain::Clash,
            }
            .fail(),
            Ok(CallResult::Timeout) => {
                unreachable!("clash config calls are made without a timeout")
            }
        }
    }

    pub(super) async fn replace_requested(
        &self,
        expected: chimera_state_engine::Version,
        state: ClashConfig,
        options: CheckOptions,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        self.call(
            |reply| ClashConfigActorMessage::ReplaceRequested {
                expected,
                state,
                options,
                attribution: Attribution::current(),
                reply,
            },
            None,
        )
        .await
    }

    pub async fn prepare_replace(
        &self,
        state: ClashConfig,
    ) -> anyhow::Result<PreparedTypedReplace<ClashConfig>> {
        #[cfg(not(any(test, feature = "test-support")))]
        let actor_ref = &self.inner.actor_ref;
        #[cfg(any(test, feature = "test-support"))]
        let actor_ref = match self.inner.as_ref() {
            ClashConfigFixture::Actor(inner) => &inner.actor_ref,
            ClashConfigFixture::Static { .. } => {
                return Ok(PreparedTypedReplace::new(
                    state,
                    Box::new(crate::state::mirror::NoopPreparedLegacyMirror),
                ));
            }
        };

        match actor_ref
            .call(
                |reply| ClashConfigActorMessage::PrepareReplace { state, reply },
                None,
            )
            .await?
        {
            CallResult::Success(result) => result,
            CallResult::SenderError => anyhow::bail!("clash config actor reply dropped"),
            CallResult::Timeout => anyhow::bail!("clash config actor call timed out"),
        }
    }

    pub async fn replace_prepared_if_version(
        &self,
        expected_version: chimera_state_engine::Version,
        prepared: PreparedTypedReplace<ClashConfig>,
    ) -> anyhow::Result<ConditionalReplaceResult<ClashConfigSnapshot>> {
        #[cfg(not(any(test, feature = "test-support")))]
        let actor_ref = &self.inner.actor_ref;
        #[cfg(any(test, feature = "test-support"))]
        let actor_ref = match self.inner.as_ref() {
            ClashConfigFixture::Actor(inner) => &inner.actor_ref,
            ClashConfigFixture::Static { state } => {
                let mut source = state.write();
                if source.1 != *expected_version {
                    return Ok(ConditionalReplaceResult::Conflict {
                        actual_version: source.1,
                    });
                }
                let next_version = source
                    .1
                    .checked_add(1)
                    .context("test Clash version overflow")?;
                let (next, mirror) = prepared.into_parts();
                let reaches_runtime =
                    crate::state::mutation::impact::reaches_runtime(&source.0, &next, &[]);
                source.0 = next.clone();
                source.1 = next_version;
                let version = source.1;
                drop(source);
                mirror.apply();
                return Ok(ConditionalReplaceResult::Replaced(ClashConfigSnapshot {
                    state: next,
                    version: chimera_state_engine::Version::new(version),
                    reaches_runtime,
                    operation_id: reaches_runtime.then(chimera_core_manager::OperationId::generate),
                }));
            }
        };

        match actor_ref
            .call(
                |reply| ClashConfigActorMessage::ReplacePreparedIfVersion {
                    expected_version,
                    prepared,
                    reply,
                },
                None,
            )
            .await?
        {
            CallResult::Success(result) => result,
            CallResult::SenderError => anyhow::bail!("clash config actor reply dropped"),
            CallResult::Timeout => anyhow::bail!("clash config actor call timed out"),
        }
    }
}

impl Drop for ClashConfigClientInner {
    fn drop(&mut self) {
        self.actor_ref.stop(None);
    }
}
