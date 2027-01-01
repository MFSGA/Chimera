use super::{
    ConditionalReplaceResult,
    mirror::{ClashLegacyBridge, PreparedTypedReplace},
};
use crate::state::{
    config_error::{ConfigError, ShuttingDownSnafu},
    mutation::{
        DomainChange, MutationCoordinator, impact,
        ports::{
            Attribution, CheckOptions, CheckedReceipt, OwnerOutcomes, RuntimeCandidate, TraySetting,
        },
    },
};
use anyhow::Context as _;
use chimera_core_manager::OperationId;
use chimera_runtime_values::mutation::ConfigDomain;
use std::sync::Arc;

use chimera_config::clash::config::{
    ClashConfig, ClashConfigPatch, overrides::ClashGuardOverridesPatch,
};
use chimera_state_engine::{
    PersistentStateManager, ReplaceIfVersionResult, Version, VersionedState,
};
use ractor::{Actor, ActorProcessingErr, ActorRef, RpcReplyPort};
use struct_patch::Patch;
use tokio_util::sync::CancellationToken;

/// Snapshot of the saved Clash configuration domain, not live Clash runtime API state.
#[derive(Debug, Clone)]
pub struct ClashConfigSnapshot {
    pub state: ClashConfig,
    /// The engine version published before this owner answered.
    pub version: chimera_state_engine::Version,
    /// Whether this commit changed an input consumed by the runtime.
    pub reaches_runtime: bool,
    pub operation_id: Option<OperationId>,
}

impl ClashConfigSnapshot {
    pub fn from_versioned(versioned: &VersionedState<ClashConfig>) -> Self {
        Self {
            reaches_runtime: false,
            operation_id: None,
            state: versioned.state.clone(),
            version: versioned.version,
        }
    }
}

pub struct ClashConfigActorArgs {
    pub mutations: MutationCoordinator,
    pub shutdown: CancellationToken,
    pub manager: PersistentStateManager<ClashConfig>,
    pub bridge: Arc<dyn ClashLegacyBridge>,
}

pub struct ClashConfigActorState {
    mutations: MutationCoordinator,
    shutdown: CancellationToken,
    manager: PersistentStateManager<ClashConfig>,
    bridge: Arc<dyn ClashLegacyBridge>,
    outcomes: crate::state::mutation::ports::OwnerOutcomes,
}

#[derive(Debug)]
#[allow(dead_code)]
pub enum ClashConfigActorMessage {
    ReplaceRequested {
        state: ClashConfig,
        expected: Version,
        options: CheckOptions,
        attribution: crate::state::mutation::ports::Attribution,
        reply: RpcReplyPort<Result<ClashConfigSnapshot, ConfigError>>,
    },
    #[cfg(test)]
    Get(RpcReplyPort<anyhow::Result<ClashConfigSnapshot>>),
    PrepareReplace {
        state: ClashConfig,
        reply: RpcReplyPort<anyhow::Result<PreparedTypedReplace<ClashConfig>>>,
    },
    ReplacePreparedIfVersion {
        expected_version: chimera_state_engine::Version,
        prepared: PreparedTypedReplace<ClashConfig>,
        reply: RpcReplyPort<anyhow::Result<ConditionalReplaceResult<ClashConfigSnapshot>>>,
    },
    Patch {
        patch: ClashConfigPatch,
        attribution: Attribution,
        reply: RpcReplyPort<Result<ClashConfigSnapshot, ConfigError>>,
    },
    PatchOverrides {
        patch: ClashGuardOverridesPatch,
        attribution: Attribution,
        reply: RpcReplyPort<Result<ClashConfigSnapshot, ConfigError>>,
    },
    Validate {
        state: ClashConfig,
        expected: chimera_state_engine::Version,
        reply: RpcReplyPort<Result<(), ConfigError>>,
    },
    Replace {
        state: ClashConfig,
        expected: Option<chimera_state_engine::Version>,
        attribution: Attribution,
        reply: RpcReplyPort<Result<ClashConfigSnapshot, ConfigError>>,
    },
}

/// Actor-owned persistent Clash configuration. Runtime Clash API state stays in the core/API path.
pub struct ClashConfigActor;

impl ClashConfigActor {
    fn prepare_replace(
        state: &ClashConfigActorState,
        next: ClashConfig,
    ) -> anyhow::Result<PreparedTypedReplace<ClashConfig>> {
        let mirror = state
            .bridge
            .prepare(&next)
            .context("failed to prepare legacy clash mirror")?;
        Ok(PreparedTypedReplace::new(next, mirror))
    }

    async fn replace_prepared_if_version(
        state: &mut ClashConfigActorState,
        expected_version: chimera_state_engine::Version,
        prepared: PreparedTypedReplace<ClashConfig>,
    ) -> anyhow::Result<ConditionalReplaceResult<ClashConfigSnapshot>> {
        let (next, mirror) = prepared.into_parts();
        let current = state.manager.snapshot_handle().load();
        let reaches_runtime = impact::reaches_runtime(&current.state, &next, &[]);
        drop(current);
        match state
            .manager
            .replace_if_version(expected_version, next)
            .await
            .context("failed to conditionally persist clash config")?
        {
            ReplaceIfVersionResult::Replaced => {
                mirror.apply();
                let mut snapshot = Self::snapshot(state);
                snapshot.reaches_runtime = reaches_runtime;
                snapshot.operation_id = reaches_runtime.then(OperationId::generate);
                Ok(ConditionalReplaceResult::Replaced(snapshot))
            }
            ReplaceIfVersionResult::Conflict { actual_version } => {
                Ok(ConditionalReplaceResult::Conflict {
                    actual_version: *actual_version.as_ref(),
                })
            }
        }
    }
    async fn patch(
        state: &mut ClashConfigActorState,
        patch: ClashConfigPatch,
        attribution: Attribution,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        let mut next = state.manager.snapshot_handle().load().state.clone();
        next.apply(patch);
        Self::commit(state, next, attribution, CheckOptions::default()).await
    }

    /// Decides `next` and reports the outcome before anyone hears of it,
    /// so the record follows this owner's order whatever its callers do.
    async fn commit(
        state: &mut ClashConfigActorState,
        next: ClashConfig,
        attribution: Attribution,
        options: CheckOptions,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        let before = state.manager.snapshot_handle().load().state.clone();
        let result = Self::decide(state, next, attribution, options).await;
        if state.mutations.ensure_ready().is_ok() {
            let record = state.mutations.outcomes();
            match &result {
                Ok(snapshot) => state.outcomes.committed(
                    record.as_ref(),
                    attribution,
                    TraySetting::changed_clash(&before, &snapshot.state),
                    snapshot.version,
                ),
                Err(error) => state.outcomes.failed(
                    record.as_ref(),
                    attribution,
                    state.manager.snapshot_handle().load().version,
                    &std::io::Error::other("background configuration change refused"),
                    error.candidate_snapshot_id(),
                ),
            }
        }
        result
    }

    fn snapshot(state: &ClashConfigActorState) -> ClashConfigSnapshot {
        ClashConfigSnapshot::from_versioned(&state.manager.snapshot_handle().load())
    }

    async fn validate(
        state: &ClashConfigActorState,
        next: &ClashConfig,
        options: CheckOptions,
    ) -> Result<Option<CheckedReceipt>, ConfigError> {
        state.mutations.ensure_ready()?;
        let current = state.manager.snapshot_handle().load();
        if !options.force && !impact::reaches_runtime(&current.state, next, &[]) {
            return Ok(None);
        }
        let gate = state.mutations.runtime();
        let candidate = RuntimeCandidate {
            background: None,
            change: DomainChange::Clash {
                candidate: Arc::new(next.clone()),
            },
            staged: Default::default(),
        };
        let domain = ConfigDomain::Clash;
        let receipt = if options.reconcile {
            CheckedReceipt::for_reconcile(gate, domain, candidate).await?
        } else {
            CheckedReceipt::check(gate, domain, candidate, options.interrupt_mode).await?
        };
        Ok(Some(receipt))
    }

    async fn decide(
        state: &mut ClashConfigActorState,
        next: ClashConfig,
        attribution: crate::state::mutation::ports::Attribution,
        options: CheckOptions,
    ) -> Result<ClashConfigSnapshot, ConfigError> {
        let version = state.manager.snapshot_handle().load().version;
        let receipt = Self::validate(state, &next, options).await?;
        let reaches_runtime = receipt.is_some();
        let operation_id = reaches_runtime.then(OperationId::generate);
        let domain = ConfigDomain::Clash;
        let mirror = match state
            .bridge
            .prepare(&next)
            .context("failed to prepare legacy clash mirror")
        {
            Ok(mirror) => mirror,
            Err(error) => {
                return Err(CheckedReceipt::failed(
                    receipt,
                    ConfigError::Commit {
                        domain,
                        source: chimera_runtime_values::mutation::CommitAborted::write_failed(
                            error.into_boxed_dyn_error(),
                        ),
                    },
                )
                .await);
            }
        };
        if state.shutdown.is_cancelled() {
            return ShuttingDownSnafu { domain }.fail();
        }
        match state.manager.replace_if_version(version, next).await {
            Ok(ReplaceIfVersionResult::Replaced) => {
                mirror.apply();
                let mut snapshot = Self::snapshot(state);
                state
                    .mutations
                    .effects()
                    .clash_committed(attribution, (&snapshot.state).into());
                snapshot.reaches_runtime = reaches_runtime;
                snapshot.operation_id = operation_id;
                if let Some(receipt) = receipt {
                    receipt.committed(snapshot.version);
                } else {
                    state
                        .mutations
                        .runtime()
                        .source_only_committed(domain, snapshot.version);
                }
                Ok(snapshot)
            }
            Ok(ReplaceIfVersionResult::Conflict { actual_version }) => Err(CheckedReceipt::failed(
                receipt,
                ConfigError::VersionConflict {
                    domain,
                    expected: *version.as_ref(),
                    actual: *actual_version.as_ref(),
                    candidate_snapshot_id: None,
                },
            )
            .await),
            Err(error) => Err(CheckedReceipt::failed(
                receipt,
                ConfigError::commit_failure(domain, error),
            )
            .await),
        }
    }
}

impl Actor for ClashConfigActor {
    type Msg = ClashConfigActorMessage;
    type State = ClashConfigActorState;
    type Arguments = ClashConfigActorArgs;

    async fn pre_start(
        &self,
        _myself: ActorRef<Self::Msg>,
        args: Self::Arguments,
    ) -> Result<Self::State, ActorProcessingErr> {
        Ok(ClashConfigActorState {
            bridge: args.bridge,
            mutations: args.mutations,
            manager: args.manager,
            shutdown: args.shutdown,
            outcomes: OwnerOutcomes::default(),
        })
    }

    async fn handle(
        &self,
        _myself: ActorRef<Self::Msg>,
        message: Self::Msg,
        state: &mut Self::State,
    ) -> Result<(), ActorProcessingErr> {
        match message {
            ClashConfigActorMessage::Validate {
                state: next,
                expected,
                reply,
            } => {
                let actual = state.manager.snapshot_handle().load().version;
                let result = if state.shutdown.is_cancelled() {
                    ShuttingDownSnafu {
                        domain: ConfigDomain::Clash,
                    }
                    .fail()
                } else if actual != expected {
                    Err(ConfigError::VersionConflict {
                        domain: ConfigDomain::Clash,
                        expected: *expected.as_ref(),
                        actual: *actual.as_ref(),
                        candidate_snapshot_id: None,
                    })
                } else {
                    Self::validate(
                        state,
                        &next,
                        CheckOptions {
                            reconcile: true,
                            ..Default::default()
                        },
                    )
                    .await
                    .map(drop)
                };
                let _ = reply.send(result);
            }
            ClashConfigActorMessage::ReplaceRequested { reply, .. }
            | ClashConfigActorMessage::Patch { reply, .. }
            | ClashConfigActorMessage::PatchOverrides { reply, .. }
            | ClashConfigActorMessage::Replace { reply, .. }
                if state.shutdown.is_cancelled() =>
            {
                let _ = reply.send(
                    ShuttingDownSnafu {
                        domain: ConfigDomain::Clash,
                    }
                    .fail(),
                );
            }
            #[cfg(test)]
            ClashConfigActorMessage::Get(reply) => {
                let _ = reply.send(Ok(Self::snapshot(state)));
            }
            ClashConfigActorMessage::ReplaceRequested {
                state: next,
                expected,
                options,
                attribution,
                reply,
            } => {
                let actual = state.manager.snapshot_handle().load().version;
                let result = if actual != expected {
                    Err(ConfigError::VersionConflict {
                        domain: ConfigDomain::Clash,
                        expected: *expected.as_ref(),
                        actual: *actual.as_ref(),
                        candidate_snapshot_id: None,
                    })
                } else {
                    Self::commit(state, next, attribution, options).await
                };
                let _ = reply.send(result);
            }
            ClashConfigActorMessage::PrepareReplace { state: next, reply } => {
                let _ = reply.send(if state.shutdown.is_cancelled() {
                    Err(ConfigError::ShuttingDown {
                        domain: ConfigDomain::Clash,
                    }
                    .into())
                } else {
                    Self::prepare_replace(state, next)
                });
            }
            ClashConfigActorMessage::ReplacePreparedIfVersion {
                expected_version,
                prepared,
                reply,
            } => {
                let _ = reply.send(if state.shutdown.is_cancelled() {
                    Err(ConfigError::ShuttingDown {
                        domain: ConfigDomain::Clash,
                    }
                    .into())
                } else {
                    Self::replace_prepared_if_version(state, expected_version, prepared).await
                });
            }
            ClashConfigActorMessage::Patch {
                patch,
                attribution,
                reply,
            } => {
                let _ = reply.send(Self::patch(state, patch, attribution).await);
            }
            ClashConfigActorMessage::PatchOverrides {
                patch,
                attribution,
                reply,
            } => {
                let mut next = state.manager.snapshot_handle().load().state.clone();
                next.overrides.apply(patch);
                let _ = reply
                    .send(Self::commit(state, next, attribution, CheckOptions::default()).await);
            }
            ClashConfigActorMessage::Replace {
                state: next,
                expected,
                attribution,
                reply,
            } => {
                let actual = state.manager.snapshot_handle().load().version;
                let result = match expected {
                    Some(expected) if expected != actual => Err(ConfigError::VersionConflict {
                        domain: ConfigDomain::Clash,
                        expected: *expected.as_ref(),
                        actual: *actual.as_ref(),
                        candidate_snapshot_id: None,
                    }),
                    _ => Self::commit(state, next, attribution, CheckOptions::default()).await,
                };
                let _ = reply.send(result);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::mirror::PreparedLegacyMirror;
    use chimera_state_engine::PersistentStateManagerSetup;
    use ractor::rpc::CallResult;
    use struct_patch::Patch;
    use tempfile::tempdir;

    pub(super) struct NoopClashMirror;

    impl ClashLegacyBridge for NoopClashMirror {
        fn prepare(&self, _snap: &ClashConfig) -> anyhow::Result<Box<dyn PreparedLegacyMirror>> {
            Ok(Box::new(crate::state::mirror::NoopPreparedLegacyMirror))
        }

        fn snapshot_legacy(&self) -> anyhow::Result<ClashConfig> {
            Ok(ClashConfig::default())
        }
    }

    /// Test-only double that fails every Clash legacy mirror preparation.
    struct FailingClashMirror;

    impl ClashLegacyBridge for FailingClashMirror {
        fn prepare(&self, _snap: &ClashConfig) -> anyhow::Result<Box<dyn PreparedLegacyMirror>> {
            anyhow::bail!("injected clash mirror prepare failure");
        }

        fn snapshot_legacy(&self) -> anyhow::Result<ClashConfig> {
            Ok(ClashConfig::default())
        }
    }

    async fn spawn_actor(
        bridge: Arc<dyn ClashLegacyBridge>,
    ) -> (ActorRef<ClashConfigActorMessage>, tempfile::TempDir) {
        let dir = tempdir().expect("tempdir should be created");
        let path = camino::Utf8PathBuf::from_path_buf(dir.path().join("clash-config.yaml"))
            .expect("temp path should be UTF-8");
        let manager = PersistentStateManagerSetup::<ClashConfig>::builder()
            .config_path(path)
            .assemble()
            .from_state(ClashConfig::default());
        let (actor_ref, _handle) = Actor::spawn(
            None,
            ClashConfigActor,
            ClashConfigActorArgs {
                manager,
                bridge,
                mutations: MutationCoordinator::isolated(),
                shutdown: CancellationToken::new(),
            },
        )
        .await
        .expect("clash config actor should spawn");
        (actor_ref, dir)
    }

    async fn get_snapshot(
        actor: &ActorRef<ClashConfigActorMessage>,
    ) -> anyhow::Result<ClashConfigSnapshot> {
        match actor.call(ClashConfigActorMessage::Get, None).await? {
            CallResult::Success(result) => result,
            CallResult::SenderError => anyhow::bail!("clash config actor reply dropped"),
            CallResult::Timeout => anyhow::bail!("clash config actor call timed out"),
        }
    }

    #[tokio::test]
    async fn actor_commit_reports_runtime_impact_only_for_changed_clash_inputs() {
        let (actor, dir) = spawn_actor(Arc::new(NoopClashMirror)).await;
        let before = get_snapshot(&actor).await.unwrap();
        assert!(!before.reaches_runtime);
        assert!(before.operation_id.is_none());

        let mut ui_patch = ClashConfig::new_empty_patch();
        ui_patch.web_ui_list = Some(vec!["https://dashboard.example/".into()]);
        let ui = match actor
            .call(
                |reply| ClashConfigActorMessage::Patch {
                    attribution: Default::default(),
                    patch: ui_patch,
                    reply,
                },
                None,
            )
            .await
            .unwrap()
        {
            CallResult::Success(Ok(snapshot)) => snapshot,
            other => panic!("empty typed Clash patch must commit: {other:?}"),
        };
        assert!(!ui.reaches_runtime);
        assert!(ui.operation_id.is_none());
        assert!(*ui.version > *before.version);

        let mut runtime_patch = ClashConfig::new_empty_patch();
        runtime_patch.enable_tun_mode = Some(!ui.state.enable_tun_mode);
        let runtime = match actor
            .call(
                |reply| ClashConfigActorMessage::Patch {
                    attribution: Default::default(),
                    patch: runtime_patch,
                    reply,
                },
                None,
            )
            .await
            .unwrap()
        {
            CallResult::Success(Ok(snapshot)) => snapshot,
            other => panic!("TUN source mutation must commit: {other:?}"),
        };
        assert!(runtime.reaches_runtime);
        assert!(runtime.operation_id.is_some());
        assert!(*runtime.version > *ui.version);
        let persisted: ClashConfig = serde_yaml_ng::from_slice(
            &std::fs::read(dir.path().join("clash-config.yaml")).unwrap(),
        )
        .unwrap();
        assert_eq!(persisted.enable_tun_mode, runtime.state.enable_tun_mode);
        let reread = get_snapshot(&actor).await.unwrap();
        assert!(!reread.reaches_runtime);
        assert!(reread.operation_id.is_none());
    }

    #[tokio::test]
    async fn mirror_prepare_failure_returns_error_without_commit() {
        let (actor, _dir) = spawn_actor(Arc::new(FailingClashMirror)).await;

        let before = get_snapshot(&actor)
            .await
            .expect("initial get should succeed");
        assert!(!before.state.enable_tun_mode);
        let before_version = before.version;

        let mut patch = ClashConfig::new_empty_patch();
        patch.enable_tun_mode = Some(true);
        let err = match actor
            .call(
                |reply| ClashConfigActorMessage::Patch {
                    attribution: Default::default(),
                    patch,
                    reply,
                },
                None,
            )
            .await
            .expect("actor call should complete")
        {
            CallResult::Success(result) => result
                .expect_err("mirror failure after upsert must surface as Err under current defect"),
            CallResult::SenderError => panic!("clash config actor reply dropped"),
            CallResult::Timeout => panic!("clash config actor call timed out"),
        };
        assert!(
            snafu::Report::from_error(&err)
                .to_string()
                .contains("legacy clash mirror"),
            "unexpected error: {err:#}"
        );

        let after = get_snapshot(&actor)
            .await
            .expect("post-failure get should succeed");
        assert_eq!(after.state.enable_tun_mode, before.state.enable_tun_mode);
        assert_eq!(after.version, before_version);
    }

    #[tokio::test]
    async fn mirror_prepare_failure_leaves_state_and_version_unchanged() {
        let (actor, _dir) = spawn_actor(Arc::new(FailingClashMirror)).await;

        let before = get_snapshot(&actor)
            .await
            .expect("initial get should succeed");

        let mut patch = ClashConfig::new_empty_patch();
        patch.enable_tun_mode = Some(true);
        let _ = actor
            .call(
                |reply| ClashConfigActorMessage::Patch {
                    attribution: Default::default(),
                    patch,
                    reply,
                },
                None,
            )
            .await;

        let after = get_snapshot(&actor)
            .await
            .expect("post-failure get should succeed");
        assert_eq!(after.version, before.version);
        assert_eq!(after.state.enable_tun_mode, before.state.enable_tun_mode);
    }
}

#[cfg(test)]
mod mutation_tests;
