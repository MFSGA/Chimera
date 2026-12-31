//! Construct the ref CandidateCheck using the live Core-owned session.
use super::{
    adapters::CoreCheckValidator,
    check::{self, CandidateCheck, CheckedCandidatePort},
    ports::RuntimeValidatorPort,
};
use crate::{
    client::{ports::RuntimePreparationSession, runtime_build::RuntimeBuildService},
    state::mutation::ProfileContentReader,
};
use chimera_config::{
    application::ChimeraAppConfig, clash::config::ClashConfig,
    runtime::executor::ProfileContentSource,
};
use chimera_state_engine::StateSnapshot;
use std::sync::Arc;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
type NativeProxyHandle = crate::client::system_proxy::SystemProxyClient;
#[cfg(any(target_os = "android", target_os = "ios"))]
type NativeProxyHandle = ();

pub type NativeReconcilerClient = super::client::ActorClient<
    super::application_workflow::NativeApplicationWorkflow,
    NativeProxyHandle,
>;

/// Production assembly follows the ref Reconciler ownership boundary:
/// source authority, lifecycle, mailbox and recovery all share these inputs.
pub struct NativeReconcilerArgs<'a> {
    pub application: crate::client::application::ApplicationClient,
    pub clash: crate::client::clash_config::ClashConfigClient,
    pub profiles: Option<crate::state::StateSnapshot<chimera_config::profile::Profiles>>,
    pub content_reader: Option<ProfileContentReader>,
    pub content_source: Option<Arc<dyn ProfileContentSource + Send + Sync>>,
    pub core: Arc<dyn crate::client::core_lifecycle::ports::CoreLifecyclePort>,
    pub installer: Arc<dyn crate::client::core_lifecycle::ports::BinaryInstaller>,
    pub service: Arc<dyn crate::client::core_lifecycle::ports::ServiceLifecyclePort>,
    pub notifications: Arc<dyn crate::client::effects::ports::CommitNotifications>,
    pub profiles_dir: fn() -> anyhow::Result<std::path::PathBuf>,
    pub host: super::actor_state::HostHooks,
    pub shutdown: tokio_util::sync::CancellationToken,
    pub tasks: &'a tokio_util::task::TaskTracker,
}

pub async fn spawn_native_reconciler(
    args: NativeReconcilerArgs<'_>,
    project_service: impl Fn(
        &crate::actor_v2::service_router::ServiceHostStatus,
    ) -> crate::actor_v2::service_status::ServiceHostStatus
    + Send
    + 'static,
) -> anyhow::Result<NativeReconcilerClient> {
    let NativeReconcilerArgs {
        application,
        clash,
        profiles,
        content_reader,
        content_source,
        core,
        installer,
        service,
        profiles_dir,
        notifications,
        host,
        shutdown,
        tasks,
    } = args;
    let source_authority = content_reader
        .clone()
        .zip(content_source)
        .map(|(reader, content)| {
            Arc::new(super::authority::LiveSourceAuthority::new(
                application.clone(),
                clash.clone(),
                reader,
                content,
            )) as Arc<dyn super::authority::RuntimeSourceAuthority>
        });

    // Actorless integration fixtures still drive the legacy probe explicitly.
    #[cfg(feature = "test-support")]
    let service_status = service
        .actor_status_updates()
        .is_none()
        .then(crate::actor_v2::service_status::ServiceHostWatch::new);
    #[cfg(not(feature = "test-support"))]
    let service_status = None;
    let lifecycle = crate::client::core_lifecycle::CoreLifecycleWorkflow::new(
        application,
        clash,
        profiles,
        core,
        installer,
        service,
    )
    .with_host_inputs(profiles_dir, host.legacy_service_connected)
    .with_shutdown(shutdown.child_token())
    .with_profile_content_reader(content_reader)
    .with_source_authority(source_authority);
    let workflow =
        super::application_workflow::NativeApplicationWorkflow::new(lifecycle, notifications);
    NativeReconcilerClient::spawn(
        super::client::SpawnArgs {
            workflow,
            host,
            service_status,
            shutdown,
            tasks,
            observe_service: true,
        },
        project_service,
    )
    .await
}

pub struct CandidateGateSources {
    pub application: StateSnapshot<ChimeraAppConfig>,
    pub clash: StateSnapshot<ClashConfig>,
    pub profile_content: ProfileContentReader,
    pub builder: Arc<RuntimeBuildService>,
    pub session: RuntimePreparationSession,
}

impl CandidateGateSources {
    pub fn from_clients(
        application: &crate::client::application::ApplicationClient,
        clash: &crate::client::clash_config::ClashConfigClient,
        profile_content: ProfileContentReader,
        builder: Arc<RuntimeBuildService>,
        session: RuntimePreparationSession,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            #[cfg(not(any(test, feature = "test-support")))]
            application: application.snapshot_handle(),
            #[cfg(any(test, feature = "test-support"))]
            application: application.committed_snapshot_handle()?,
            #[cfg(not(any(test, feature = "test-support")))]
            clash: clash.snapshot_handle(),
            #[cfg(any(test, feature = "test-support"))]
            clash: clash.committed_snapshot_handle()?,
            profile_content,
            builder,
            session,
        })
    }
}

pub fn production_candidate_gate(
    sources: CandidateGateSources,
    core: &crate::actor_v2::CoreClient,
    service: crate::actor_v2::service_actor::ServiceClient,
    reader: Arc<dyn chimera_contracts::core_version::CoreVersionReader>,

    workflow: Arc<dyn CheckedCandidatePort>,
) -> CandidateCheck {
    candidate_gate_with_ports(
        sources,
        Arc::new(CoreCheckValidator::new(core, service, reader)),
        workflow,
    )
}

/// Test-injectable verification seam. Only the checker is substitutable;
/// the real RuntimeBuildService and canonical Core runtime session remain.
pub fn candidate_gate_with_ports(
    sources: CandidateGateSources,

    validator: Arc<dyn RuntimeValidatorPort>,
    workflow: Arc<dyn CheckedCandidatePort>,
) -> CandidateCheck {
    let CandidateGateSources {
        application,
        clash,
        profile_content,
        builder,
        session,
    } = sources;

    CandidateCheck::new(check::Args {
        application,
        clash,
        profile_content,
        builder,
        session,
        validator,
        workflow,
    })
}

fn source_domain(
    domain: chimera_contracts::mutation::ConfigDomain,
) -> super::committed::SourceDomain {
    use super::committed::SourceDomain;
    match domain {
        chimera_contracts::mutation::ConfigDomain::Application => SourceDomain::Application,
        chimera_contracts::mutation::ConfigDomain::Clash => SourceDomain::Clash,
        chimera_contracts::mutation::ConfigDomain::Profiles => SourceDomain::Profiles,
    }
}

#[async_trait::async_trait]
impl<W: Send + 'static, P: Send + 'static> CheckedCandidatePort
    for super::client::ActorClient<W, P>
{
    async fn checked(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        prepared: crate::client::core_lifecycle::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> Result<(), Arc<chimera_contracts::runtime_error::RuntimeError>> {
        let domain = source_domain(domain);
        self.checked_candidate_inner(domain, prepared, core_spec, None, false)
            .await
    }

    fn source_only_committed(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        version: crate::state::Version,
    ) {
        self.source_committed(source_domain(domain), *version, false);
    }

    fn source_committed(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        version: crate::state::Version,
    ) {
        self.checked_source_committed_inner(source_domain(domain), *version, None);
    }

    fn source_requires_reconcile(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        version: crate::state::Version,
    ) {
        self.source_committed(source_domain(domain), *version, true);
    }

    fn abort_uncommitted(&self, domain: chimera_contracts::mutation::ConfigDomain) {
        self.abort_checked_inner(source_domain(domain), None);
    }

    async fn checked_for_request(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        prepared: crate::client::core_lifecycle::ports::PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
        request: String,
        interrupt_mode: bool,
    ) -> Result<(), Arc<chimera_contracts::runtime_error::RuntimeError>> {
        self.checked_candidate_inner(
            source_domain(domain),
            prepared,
            core_spec,
            Some(request),
            interrupt_mode,
        )
        .await
    }

    fn source_committed_for_request(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        version: crate::state::Version,
        request: String,
    ) {
        self.checked_source_committed_inner(source_domain(domain), *version, Some(request));
    }

    fn abort_uncommitted_for_request(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        request: String,
    ) {
        self.abort_checked_inner(source_domain(domain), Some(request));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{PersistentStateManagerSetup as ProfilesManagerSetup, Version};
    use crate::{
        client::{
            ports::SessionPortResolver,
            reconciler::ports::{RuntimeCheckOutcome, RuntimeCheckRequest},
            runtime::RuntimeSnapshotStore,
        },
        state::mutation::{DomainChange, ProfileContentLock, RuntimeCandidate, RuntimeGate},
    };
    use camino::Utf8PathBuf;
    use chimera_config::{
        application::ClashCore,
        profile::{ManagedProfilePath, Profiles, ScriptRuntime},
        runtime::{
            executor::{PortError, ScriptRunner, StepLogEntry},
            value::ConfigValue,
        },
    };
    use chimera_contracts::{mutation::ConfigDomain, runtime_error::RuntimeError};
    use chimera_state_engine::PersistentStateManagerSetup;
    use std::{collections::BTreeMap, sync::Mutex};

    struct MissingManagedFiles;
    impl ProfileContentSource for MissingManagedFiles {
        fn read(&self, _: &ManagedProfilePath) -> Result<String, PortError> {
            Err("not needed for empty profile".into())
        }
    }
    struct EchoScript;
    impl ScriptRunner for EchoScript {
        fn run(
            &self,
            _: ScriptRuntime,
            _: &str,
            config: &ConfigValue,
            _: &mut Vec<StepLogEntry>,
        ) -> Result<ConfigValue, PortError> {
            Ok(config.clone())
        }
        fn eval_item_predicate(&self, _: &str, _: &ConfigValue) -> Result<bool, PortError> {
            Ok(true)
        }
        fn eval_item_expr(&self, _: &str, config: &ConfigValue) -> Result<ConfigValue, PortError> {
            Ok(config.clone())
        }
    }
    #[derive(Default)]
    struct RecordingInbox {
        checked: Mutex<Vec<(u64, String, Vec<u8>, String)>>,
        source_notices: Mutex<Vec<(ConfigDomain, Version)>>,
    }
    #[async_trait::async_trait]
    impl CheckedCandidatePort for RecordingInbox {
        async fn checked(
            &self,
            domain: ConfigDomain,
            candidate: crate::client::core_lifecycle::ports::PreparedRuntime,
            core_spec: chimera_core_manager::CoreSpec,
        ) -> Result<(), Arc<RuntimeError>> {
            assert_eq!(domain, ConfigDomain::Application);
            assert_eq!(core_spec.kind, chimera_core_manager::CoreKind::Mihomo);

            self.checked.lock().unwrap().push((
                candidate.snapshot.revision.get(),
                candidate.intent.digest.clone(),
                candidate.snapshot.product_bytes().to_vec(),
                candidate.target.unwrap(),
            ));
            Ok(())
        }
        fn source_committed(&self, domain: ConfigDomain, version: Version) {
            self.source_notices.lock().unwrap().push((domain, version));
        }
        fn source_requires_reconcile(&self, domain: ConfigDomain, version: Version) {
            self.source_notices.lock().unwrap().push((domain, version));
        }
        fn abort_uncommitted(&self, _domain: ConfigDomain) {}
        async fn checked_for_request(
            &self,
            domain: ConfigDomain,
            candidate: crate::client::core_lifecycle::ports::PreparedRuntime,
            core_spec: chimera_core_manager::CoreSpec,
            _request: String,
            _interrupt_mode: bool,
        ) -> Result<(), Arc<RuntimeError>> {
            self.checked(domain, candidate, core_spec).await
        }
        fn source_committed_for_request(
            &self,
            domain: ConfigDomain,
            version: Version,
            _request: String,
        ) {
            self.source_committed(domain, version);
        }
        fn abort_uncommitted_for_request(&self, _domain: ConfigDomain, _request: String) {}
    }
    #[derive(Default)]
    struct RecordingValidator(Mutex<Vec<(String, Vec<u8>)>>);
    #[async_trait::async_trait]
    impl RuntimeValidatorPort for RecordingValidator {
        async fn check(&self, request: RuntimeCheckRequest<'_>) -> RuntimeCheckOutcome {
            self.0.lock().unwrap().push((
                request.intent.digest.clone(),
                request.intent.config_text.as_bytes().to_vec(),
            ));
            RuntimeCheckOutcome::Passed
        }
    }

    #[tokio::test]
    async fn actual_builder_and_shared_owner_session_preserve_checked_bytes_without_publishing() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| Utf8PathBuf::from_path_buf(dir.path().join(name)).unwrap();
        let app = ChimeraAppConfig {
            core: ClashCore::Mihomo,
            enable_builtin_enhanced: false,
            ..Default::default()
        };
        let app_manager = PersistentStateManagerSetup::<ChimeraAppConfig>::builder()
            .config_path(path("app.yaml"))
            .assemble()
            .from_state(app.clone());
        let clash_manager = PersistentStateManagerSetup::<ClashConfig>::builder()
            .config_path(path("clash.yaml"))
            .assemble()
            .from_state(ClashConfig::default());
        let profiles_manager = ProfilesManagerSetup::<Profiles>::builder()
            .config_path(path("profiles.yaml"))
            .assemble()
            .from_state(Profiles::default())
            .await
            .unwrap();
        let product_paths =
            crate::client::runtime::RuntimePaths::from_config_root(dir.path().to_path_buf());
        let lifecycle = RuntimeSnapshotStore::default();
        let next_revision = lifecycle.revision_allocator();
        let sources = CandidateGateSources {
            application: app_manager.snapshot_handle(),
            clash: clash_manager.snapshot_handle(),
            profile_content: ProfileContentReader::new(
                profiles_manager.snapshot_handle(),
                ProfileContentLock::default(),
            ),
            builder: Arc::new(RuntimeBuildService::new(
                Arc::new(MissingManagedFiles),
                Arc::new(|core| {
                    crate::client::core_spec::resolve_with(core, |_, _| {
                        Ok("/bin/test-mihomo".into())
                    })
                }),
                product_paths.clone(),
                Arc::new(|| Ok(Box::new(EchoScript))),
            )),
            session: RuntimePreparationSession {
                ports: Arc::new(SessionPortResolver::new(lifecycle.clone())),
            },
        };
        let inbox = Arc::new(RecordingInbox::default());
        let validator = Arc::new(RecordingValidator::default());
        let gate = candidate_gate_with_ports(sources, validator.clone(), inbox.clone());
        gate.check(RuntimeCandidate {
            background: None,
            change: DomainChange::Application {
                candidate: Arc::new(app),
            },
            staged: BTreeMap::new(),
        })
        .await
        .unwrap();
        let sent = inbox.checked.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].0 > 0);
        assert_eq!(sent[0].1, chimera_core_manager::payload_digest(&sent[0].2));
        assert_eq!(
            validator.0.lock().unwrap().as_slice(),
            &[(sent[0].1.clone(), sent[0].2.clone())]
        );
        let next = next_revision.allocate().unwrap();
        assert_eq!(
            next.get(),
            sent[0].0 + 1,
            "the actual checked candidate consumed the owner's shared revision counter"
        );
        assert!(
            lifecycle.accepted_binding().is_none(),
            "a passed precommit check cannot confirm the running session"
        );
        assert!(
            !product_paths.product().exists(),
            "the precommit real builder must not write the runtime product"
        );
    }
}
