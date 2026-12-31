use super::status::{CoreStatusSnapshot, RunType};
use crate::client::runtime::RuntimeApplyReceipt;
#[cfg(any(test, feature = "test-support"))]
use crate::client::{reconciler::reestablish::KnownRuntimeState, runtime::RuntimeSnapshot};
use crate::{
    clash::api::ClashRuntimeConfig,
    client::{
        artifact_snapshot::PostProcessingOutput,
        reconciler::{check_record::CheckRecord, reestablish::AppliedCandidate},
        runtime::ScriptType,
    },
};
use async_trait::async_trait;
use chimera_config::{application::ClashCore, clash::config::ClashConfig};
use chimera_core_manager::OperationId;
use serde::{Deserialize, Serialize};
use serde_yaml::Mapping;
use std::{path::PathBuf, sync::Arc};
use tempfile::TempDir;
type ProfileUid = String;
/// Checked Core apply result after the lower owner confirmed its revision.
/// The legacy port lacks replacement evidence: unknown must not be treated
/// as an in-place config patch when deciding whether to interrupt a Core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckedApplyOutcome {
    pub replaced: Option<bool>,
}

/// The Core's result and its *separate* derived-product publication verdict.
/// `Applied` is never inferred from a successful source commit. Production
/// must return the actual accepted receipt and the exact submitted product;
/// old compatibility ports leave those fields absent rather than inventing
/// a Core/RuntimeProduct identity.
#[derive(Debug, Clone)]
pub struct PreparedCoreSettlement {
    /// A complete verified report from the Core router, when this port can
    /// prove its host/generation and accepted revision. No synthetic report
    /// is constructed for legacy ports without the owner evidence.
    pub report: Option<Box<crate::actor_v2::facade::ReconcileReport>>,
    /// Terminal outcome observed directly from this operation's Core registry.
    /// This is not a substitute for the separate router status proof.
    pub outcome: Option<chimera_ipc::api::core::v2::ReconcileOutcomeInfo>,
    pub replaced: Option<bool>,
    pub confirmed: Option<Arc<RuntimeApplyReceipt>>,
    pub product: Option<Arc<crate::client::runtime::RuntimeSnapshot>>,
    pub publication: PreparedProductPublication,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreparedProductPublication {
    Published,
    Pending { reason: String },
    Unobserved,
}

pub use super::workflow::RuntimeSubmission;

#[derive(Debug, thiserror::Error)]
#[error("core runtime apply was rolled back: {reason}")]
pub struct PreparedRolledBack {
    pub report: chimera_ipc::api::core::v2::ReconcileOutcomeInfo,
    pub reason: String,
}

impl RuntimeSubmission {
    pub fn into_applied(self) -> anyhow::Result<PreparedCoreSettlement> {
        match self {
            Self::Applied(applied) => Ok(applied),
            Self::RolledBack(report) => {
                let reason = report
                    .failed_apply
                    .clone()
                    .unwrap_or_else(|| "the host returned no rollback detail".into());
                Err(PreparedRolledBack { report, reason }.into())
            }
            Self::NotSubmitted(error) | Self::Unchanged(error) | Self::Unknown(error) => {
                Err(error.into())
            }
        }
    }
}

impl PreparedCoreSettlement {
    /// The real accepted candidate carries one exact source, Core revision,
    /// product and digest. Old test/compatibility adapters are explicitly
    /// Unobserved; a half-filled receipt may never pretend to be Applied.
    pub fn validate_identity(&self, target: &str) -> anyhow::Result<()> {
        match (&self.confirmed, &self.product) {
            (None, None)
                if self.publication == PreparedProductPublication::Unobserved
                    && self.outcome.is_none()
                    && self.report.is_none() =>
            {
                Ok(())
            }
            (Some(receipt), Some(product)) => {
                anyhow::ensure!(
                    receipt.target.as_deref() == Some(target),
                    "confirmed Core receipt belongs to a different committed source"
                );
                anyhow::ensure!(
                    receipt.revision == product.revision
                        && receipt.target_core == product.target_core
                        && receipt.config_digest
                            == chimera_core_manager::payload_digest(product.product_bytes()),
                    "confirmed Core receipt does not match the accepted runtime product"
                );
                anyhow::ensure!(
                    receipt
                        .artifact
                        .as_ref()
                        .is_some_and(|saved| Arc::ptr_eq(saved, product)),
                    "confirmed Core receipt did not retain the exact submitted product"
                );
                if let Some(outcome) = &self.outcome {
                    use chimera_ipc::api::core::v2::ReconcileOutcomeKind;
                    anyhow::ensure!(
                        outcome.revision == receipt.applied_revision
                            && outcome.outcome != ReconcileOutcomeKind::RolledBack,
                        "applied candidate carried a rolled-back or mismatched Core revision"
                    );
                    anyhow::ensure!(
                        self.replaced
                            == Some(matches!(
                                outcome.outcome,
                                ReconcileOutcomeKind::Started
                                    | ReconcileOutcomeKind::Restarted
                                    | ReconcileOutcomeKind::Switched
                            )),
                        "Core replacement verdict does not match the reported transaction"
                    );
                }
                if let Some(report) = &self.report {
                    anyhow::ensure!(
                        report.applied.host == receipt.host
                            && report.applied.revision == receipt.applied_revision
                            && report.status.host == receipt.host
                            && report.status.generation == report.applied.generation
                            && receipt.confirms_projection(&report.status)
                            && self.outcome.as_ref().is_some_and(|outcome| report.output
                                == chimera_ipc::api::core::v2::OperationOutputInfo::Reconciled(
                                    outcome.clone()
                                )),
                        "Core ReconcileReport is not bound to the accepted host, revision and terminal operation"
                    );
                }
                Ok(())
            }
            _ => anyhow::bail!("prepared Core result has no coherent accepted product receipt"),
        }
    }

    pub fn require_published(self) -> anyhow::Result<CheckedApplyOutcome> {
        if let PreparedProductPublication::Pending { reason } = self.publication {
            anyhow::bail!("Core applied but RuntimeProduct publication failed: {reason}");
        }
        Ok(CheckedApplyOutcome {
            replaced: self.replaced,
        })
    }
}

// Pinned ref/backend/nyanpasu-core/src/client/core_lifecycle/ports.rs:
// Typed, read-only candidate build and publication boundary. Its prepared
// value does not apply anything to a running Core.
use super::super::runtime;
use crate::client::core_spec::CoreSpecError;
use chimera_contracts::publish::PublishRuntimeError;

/// Application-owned runtime preparation; implementations never call the workflow actor.
#[async_trait]
pub trait RuntimePreparationPort: Send + Sync {
    async fn publish(&self, snapshot: &runtime::RuntimeSnapshot)
    -> Result<(), PublishRuntimeError>;
    async fn core_spec(
        &self,
        core: &chimera_config::application::ClashCore,
    ) -> Result<chimera_core_manager::CoreSpec, CoreSpecError>;
}

pub struct PreparedRuntime {
    pub snapshot: Arc<runtime::RuntimeSnapshot>,
    /// The to-be-committed bytes, serialized exactly once so the advisory
    /// check and the reconcile cannot drift apart.
    pub intent: Arc<crate::actor_v2::intent::RuntimeIntent>,
    /// The ports this candidate would bind. Inert: only the receipt of an
    /// apply that succeeded may confirm them.
    pub ports: crate::client::ports::CandidatePortBindings,
    /// The committed target the build came from (`RuntimeInputs::target_key`),
    /// when it has one.
    pub target: Option<String>,
}

#[cfg(any(test, feature = "test-support"))]
#[async_trait]
pub trait ServiceTransitionLease: Send {
    async fn report_endpoint_down(&mut self) -> anyhow::Result<()> {
        Ok(())
    }
    async fn install_daemon(&mut self) -> anyhow::Result<()>;
    async fn uninstall_daemon(&mut self) -> anyhow::Result<()>;
    async fn update_daemon(&mut self) -> anyhow::Result<()>;
    async fn start_daemon(&mut self) -> anyhow::Result<()>;
    async fn restart_daemon(&mut self) -> anyhow::Result<()>;
    async fn stop_daemon(&mut self) -> anyhow::Result<()>;
    async fn confirm_ready(&mut self, timeout: std::time::Duration) -> anyhow::Result<()>;
    async fn confirm_stopped(&mut self) -> anyhow::Result<()>;
}

#[cfg(any(test, feature = "test-support"))]
pub type FixtureTransition = Option<Box<dyn ServiceTransitionLease>>;

pub struct ManagedInstall {
    pub candidate: chimera_updater::PreparedCoreBinary,
    pub installer: Arc<dyn chimera_contracts::core_install::managed::BinaryInstaller>,
    pub versions: Arc<dyn chimera_contracts::core_version::CoreVersionReader>,
}

/// Owns the staged core binary until installation and any restart have finished.
pub struct PreparedCoreBinary {
    pub managed: Option<Box<ManagedInstall>>,
    pub target: ClashCore,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub staging: Arc<TempDir>,
    pub progress: Arc<dyn BinaryInstallProgress>,
}

pub use chimera_updater::BinaryInstallProgress;

// Upstream core_install owns the port; the legacy UI keeps its progress wrapper.
pub use chimera_contracts::core_install::BinaryInstaller;

#[async_trait]
pub trait ServiceLifecyclePort: Send + Sync + 'static {
    /// Injected lifecycle tests may have no daemon actor.
    fn service_client(&self) -> Option<&crate::actor_v2::service_actor::ServiceClient> {
        None
    }

    async fn probe(&self) -> anyhow::Result<chimera_ipc::types::StatusInfo<'static>> {
        let service = self
            .service_client()
            .ok_or_else(|| anyhow::anyhow!("Service actor unavailable"))?;
        let status = service.probe().await?;
        Ok(chimera_ipc::types::StatusInfo {
            name: status.name,
            version: status.version,
            status: status.status,
            server: status.server,
        })
    }

    fn set_service_health_check(&self, enabled: bool) {
        if let Some(service) = self.service_client() {
            service.set_health_check(enabled);
        }
    }

    fn actor_status(&self) -> Option<crate::actor_v2::service_status::ServiceHostStatus> {
        let status = self.service_client()?.status();
        Some(crate::client::reconciler::service_observer::project_service_status(self, &status))
    }

    fn actor_status_updates(
        &self,
    ) -> Option<tokio::sync::watch::Receiver<crate::actor_v2::service_router::ServiceHostStatus>>
    {
        Some(self.service_client()?.subscribe())
    }

    /// Actual instance ownership must be supplied by the host. No global
    /// desktop path is read in the shared lifecycle.
    fn runtime_owned(&self, info: &chimera_ipc::types::StatusInfo<'_>) -> bool;
    /// Whether a Service command from an earlier transition has reached a
    /// terminal state. Startup must not make an owner decision while it runs.
    async fn command_settled(&self) -> bool {
        let Some(service) = self.service_client() else {
            return true;
        };
        service.command_settled().await.unwrap_or(false)
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn report_endpoint_down(
        &self,
        transition: &mut dyn ServiceTransitionLease,
    ) -> anyhow::Result<()> {
        transition.report_endpoint_down().await
    }
    #[cfg(any(test, feature = "test-support"))]
    fn restart_policy(&self) -> crate::actor_v2::service_policy::ServiceRestartPolicySnapshot {
        let status = self.service_client().map(|service| service.status());
        crate::actor_v2::service_policy::ServiceRestartPolicySnapshot {
            attempts: status.as_ref().map_or(0, |s| s.restart_attempts),
            exhausted: status.is_some_and(|s| {
                s.phase == crate::actor_v2::service_router::ServicePhase::Exhausted
            }),
        }
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn begin_transition(&self) -> anyhow::Result<Box<dyn ServiceTransitionLease>> {
        anyhow::bail!("no injected Service transition")
    }
    /// Try to acquire the host transition lease without waiting. This is for
    /// work running inside the serialized CoreLifecycle actor: waiting here
    /// could deadlock behind a transition caller queued on that same actor.
    #[cfg(any(test, feature = "test-support"))]
    async fn try_begin_transition(&self) -> anyhow::Result<Box<dyn ServiceTransitionLease>> {
        anyhow::bail!("this Service adapter does not support nonblocking transitions")
    }
}

#[cfg(any(test, feature = "test-support"))]
impl dyn ServiceLifecyclePort {
    /// A Cargo feature can be unified into a normal desktop build. Only an
    /// injected adapter without a native Service actor may acquire a test lease.
    pub async fn fixture_transition(&self, nonblocking: bool) -> anyhow::Result<FixtureTransition> {
        if self.service_client().is_some() {
            return Ok(None);
        }
        if nonblocking {
            self.try_begin_transition().await.map(Some)
        } else {
            self.begin_transition().await.map(Some)
        }
    }
}

/// Narrow boundary around the running core's `/configs` API.
///
/// The legacy API remains behind this port while the ref core lifecycle is
/// migrated. Keeping read and patch together lets the transaction path verify
/// the applied state without reaching into the global core manager directly.
#[async_trait]
pub trait RunningConfigPort: Send + Sync {
    async fn read(&self) -> anyhow::Result<ClashRuntimeConfig>;
    async fn patch(&self, patch: &Mapping) -> anyhow::Result<()>;
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RuntimeTransformFailureDiagnostics {
    pub attempt_revision: u64,
    pub transform_uid: ProfileUid,
    pub scope_uid: Option<ProfileUid>,
    pub script_type: Option<ScriptType>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct RuntimeTransformDiagnostics {
    pub revision: u64,
    pub output: PostProcessingOutput,
    pub failure: Option<RuntimeTransformFailureDiagnostics>,
}

pub type SharedCore = Arc<tokio::sync::Mutex<crate::actor_v2::facade::CoreFacade>>;

#[async_trait]
pub trait CoreLifecyclePort: Send + Sync {
    async fn install_endpoint(
        &self,
        _service_requested: bool,
    ) -> anyhow::Result<crate::actor_v2::endpoint::EndpointHandle> {
        anyhow::bail!("core installation requires an execution endpoint")
    }
    /// The canonical prepared-runtime session, only present when this port
    /// delegates to the active LocalRuntimeHost. A compatibility port without
    /// that owner cannot safely start a new independent revision/port pool.
    #[cfg(any(test, feature = "test-support"))]
    fn runtime_preparation_session(
        &self,
    ) -> Option<crate::client::ports::RuntimePreparationSession> {
        None
    }

    async fn reconcile_transparent_proxy(
        &self,
        request: &chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyRequest,
    ) -> anyhow::Result<chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus>
    {
        use chimera_ipc::api::network::transparent_proxy::{
            NetworkTransparentProxyMode::Disabled, NetworkTransparentProxyStatus,
        };
        if request.mode == Disabled {
            return Ok(NetworkTransparentProxyStatus {
                supported: false,
                active: false,
                mode: None,
                revision: None,
                error: None,
            });
        }
        anyhow::bail!("this core lifecycle adapter does not support transparent capture")
    }

    #[cfg(any(test, feature = "test-support"))]
    async fn transparent_proxy_status(
        &self,
    ) -> anyhow::Result<chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus>
    {
        Ok(
            chimera_ipc::api::network::transparent_proxy::NetworkTransparentProxyStatus {
                supported: false,
                active: false,
                mode: None,
                revision: None,
                error: None,
            },
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile_with_profile_source(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
        run_type: RunType,
        profile_source: Option<(
            Arc<chimera_config::profile::Profiles>,
            chimera_config::application::ChimeraAppConfig,
            std::collections::BTreeMap<String, String>,
        )>,
        target: Option<String>,
        service_owner_released: bool,
    ) -> anyhow::Result<()> {
        match (profile_source, service_owner_released) {
            (Some((profiles, app, content)), true) => {
                self.reconcile_profiles_after_service_release(
                    clash,
                    target_core,
                    profiles,
                    app,
                    content,
                    target,
                )
                .await
            }
            (Some((profiles, app, content)), false) => {
                self.reconcile_profiles(
                    clash,
                    target_core,
                    run_type,
                    profiles,
                    app,
                    content,
                    target,
                )
                .await
            }
            (None, true) => {
                self.reconcile_after_service_release(clash, target_core)
                    .await
            }
            (None, false) => self.reconcile(clash, target_core, run_type).await,
        }
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile(
        &self,
        _clash: ClashConfig,
        _target_core: ClashCore,
        _run_type: RunType,
    ) -> anyhow::Result<()> {
        anyhow::bail!("fixture has no runtime source handler")
    }
    /// The upstream checked-product apply port. No adapter may re-build the
    /// candidate at this boundary; unsupported ports must explicitly refuse.
    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile_prepared(
        &self,
        _prepared: PreparedRuntime,
        _core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<()> {
        anyhow::bail!("this CoreLifecycle port cannot submit checked runtime bytes")
    }

    /// Ref AppliedCandidate.replaced: only production hosts that retain the
    /// authoritative Core reconcile verdict may report Some(replaced).
    /// Legacy test adapters execute the original port and report Unknown.
    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile_prepared_outcome(
        &self,
        prepared: PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<CheckedApplyOutcome> {
        self.reconcile_prepared(prepared, core_spec).await?;
        Ok(CheckedApplyOutcome { replaced: None })
    }

    /// Ref's AppliedCandidate boundary. Unlike the compatibility Result<bool>
    /// entry above, a confirmed Core revision may be successful even when
    /// publishing its derived RuntimeProduct fails. Only a real production
    /// owner can supply the corresponding receipt and product evidence.
    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile_prepared_settlement(
        &self,
        prepared: PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<PreparedCoreSettlement> {
        let applied = self.reconcile_prepared_outcome(prepared, core_spec).await?;
        Ok(PreparedCoreSettlement {
            report: None,
            outcome: None,
            replaced: applied.replaced,
            confirmed: None,
            product: None,
            publication: PreparedProductPublication::Unobserved,
        })
    }

    /// Injected callers without the routed Core facade.
    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile_prepared_submission(
        &self,
        prepared: PreparedRuntime,
        core_spec: chimera_core_manager::CoreSpec,
    ) -> anyhow::Result<RuntimeSubmission> {
        Ok(RuntimeSubmission::Applied(
            self.reconcile_prepared_settlement(prepared, core_spec)
                .await?,
        ))
    }

    /// Capture the *previous* running Core's instance-bound API before
    /// replacing/patching it. Missing proof is not a license to interrupt
    /// whichever Core happens to be running after the apply.
    #[cfg(any(test, feature = "test-support"))]
    async fn api_client_if_running(
        &self,
    ) -> Result<Option<crate::actor_v2::api::ApiClient>, crate::actor_v2::api::ApiError> {
        Err(crate::actor_v2::api::ApiError::Unavailable(
            "this Core port cannot prove the pre-apply API instance".into(),
        ))
    }

    /// Stop a Service-hosted Core after startup evidence proved that this
    /// instance owns it. The caller must re-probe before starting Local.
    async fn retire_service_core(
        &self,
        _expected_owner: chimera_core_manager::CoreOwner,
    ) -> anyhow::Result<()> {
        anyhow::bail!("this core lifecycle adapter cannot retire a Service-hosted Core")
    }
    /// Ask the Service manager to recover any quarantined Core epochs. This
    /// succeeds only after the manager proves those processes dead and cleans
    /// their runtime artifacts.
    async fn recover_service_quarantine(&self) -> anyhow::Result<()> {
        anyhow::bail!("this core lifecycle adapter cannot recover Service quarantine")
    }
    /// Reconcile Local after fresh evidence established that this application
    /// no longer owns the shared Service core. The production adapter skips
    /// the generic Service Stop handoff here.
    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile_after_service_release(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
    ) -> anyhow::Result<()> {
        self.reconcile(clash, target_core, RunType::Normal).await
    }
    /// Candidate Profile input for the ref-aligned runtime builder. Existing
    /// lifecycle adapters can retain their compatibility behavior until they
    /// implement the typed snapshot path.
    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile_profiles(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
        run_type: RunType,
        _profiles: Arc<chimera_config::profile::Profiles>,
        _app: chimera_config::application::ChimeraAppConfig,
        _staged_content: std::collections::BTreeMap<String, String>,
        _target: Option<String>,
    ) -> anyhow::Result<()> {
        self.reconcile(clash, target_core, run_type).await
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn reconcile_profiles_after_service_release(
        &self,
        clash: ClashConfig,
        target_core: ClashCore,
        profiles: Arc<chimera_config::profile::Profiles>,
        app: chimera_config::application::ChimeraAppConfig,
        staged_content: std::collections::BTreeMap<String, String>,
        target: Option<String>,
    ) -> anyhow::Result<()> {
        self.reconcile_profiles(
            clash,
            target_core,
            RunType::Normal,
            profiles,
            app,
            staged_content,
            target,
        )
        .await
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn validate_profile_runtime(
        &self,
        _clash: ClashConfig,
        _target_core: ClashCore,
        _run_type: RunType,
        _profiles: Arc<chimera_config::profile::Profiles>,
        _app: chimera_config::application::ChimeraAppConfig,
        _staged_content: std::collections::BTreeMap<String, String>,
    ) -> anyhow::Result<CheckRecord> {
        anyhow::bail!("this core lifecycle adapter cannot validate a typed Profile runtime")
    }
    /// Profile TCC's precommit Try: consume the same Core-owned prepared
    /// candidate as source Checked, but retain its staged file until the
    /// source transaction explicitly Confirms or Cancels. Only the production
    /// Core host supports this path; no second revision allocator is allowed.
    #[cfg(any(test, feature = "test-support"))]
    async fn prepare_profile_runtime_prepared(
        &self,
        _prepared: PreparedRuntime,
        _core_spec: chimera_core_manager::CoreSpec,
        _run_type: RunType,
        _operation_id: OperationId,
    ) -> anyhow::Result<(AppliedCandidate, CheckRecord)> {
        anyhow::bail!("this Core adapter cannot hold a prepared Profile TCC candidate")
    }

    #[cfg(any(test, feature = "test-support"))]
    async fn confirm_profile_runtime(
        &self,
        _operation_id: OperationId,
        _candidate: AppliedCandidate,
    ) -> anyhow::Result<()> {
        anyhow::bail!("this core lifecycle adapter cannot confirm a held Profile runtime")
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn discard_profile_runtime(&self, _operation_id: OperationId) {}
    async fn stop(&self) -> anyhow::Result<()>;
    /// Ref binary replacement must settle quarantined Core epochs before
    /// installing an executable. Legacy mock ports have no manager epochs.
    async fn recover_before_binary_install(&self) -> anyhow::Result<()> {
        Ok(())
    }

    /// Drain the full Core Actor and its in-process executor at application
    /// exit. Unlike Stop Core, this is terminal for the current session.
    async fn finish_shutdown(&self) -> anyhow::Result<()> {
        Ok(())
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn change_core(&self, _clash_core: ClashCore) -> anyhow::Result<()> {
        anyhow::bail!("fixture has no direct core selection handler")
    }
    async fn status(&self) -> anyhow::Result<CoreStatusSnapshot> {
        let router = self
            .core_router()
            .ok_or_else(|| anyhow::anyhow!("Core router is unavailable"))?;
        CoreStatusSnapshot::from_projection(router.refresh_status().await?)
    }
    /// Only injected managers lack a Core actor and its serialized facade.
    fn local_operations(
        &self,
    ) -> Option<(
        Arc<crate::actor_v2::local_operations::LocalOperationRegistry>,
        Arc<std::sync::atomic::AtomicBool>,
    )> {
        None
    }
    fn runtime_host(&self) -> Option<Arc<crate::actor_v2::local_runtime::LocalRuntimeHost>> {
        None
    }
    fn core_router(&self) -> Option<crate::actor_v2::CoreClient> {
        None
    }

    fn shared_core(&self) -> Option<SharedCore> {
        None
    }
    /// Select an already proven execution host without applying a runtime.
    /// Startup uses this between the host handoff (S2) and owner verification
    /// (S3), matching the reference lifecycle's separate `move_execution_host`
    /// and `apply_committed` operations.
    /// Only the caller that already proved the previous Service Core was
    /// released may select Local with `source_released=true`. This must not
    /// submit any runtime bytes; the subsequent PreparedRuntime submission
    /// remains a separate single-owner Core operation.
    #[cfg(any(test, feature = "test-support"))]
    async fn select_local_after_confirmed_service_release(&self) -> anyhow::Result<()> {
        anyhow::bail!(
            "this lifecycle adapter cannot select Local after a confirmed Service release"
        )
    }

    /// Non-converging Service adoption must never start or install a daemon.
    #[cfg(any(test, feature = "test-support"))]
    async fn move_execution_host(
        &self,
        host: crate::actor_v2::endpoint::ExecutionHost,
        _converge: bool,
    ) -> anyhow::Result<()> {
        use crate::actor_v2::endpoint::ExecutionHost;

        let status = self.status().await?;
        let selected = match status.run_type {
            RunType::Normal => ExecutionHost::Local,
            RunType::Service => ExecutionHost::Service,
            RunType::Elevated => ExecutionHost::Local,
        };
        anyhow::ensure!(
            selected == host,
            "the lifecycle adapter cannot select {host:?}"
        );
        Ok(())
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn confirmed_runtime_receipt(&self) -> anyhow::Result<Option<Arc<RuntimeApplyReceipt>>> {
        Ok(None)
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn active_runtime_receipt(&self) -> anyhow::Result<Option<Arc<RuntimeApplyReceipt>>> {
        Ok(None)
    }

    /// Read-only and instance-bound: unsupported compatibility ports return no view.
    #[cfg(any(test, feature = "test-support"))]
    async fn active_effective_config(
        &self,
    ) -> anyhow::Result<Option<chimera_ipc::api::core::v2::CoreEffectiveConfig>> {
        Ok(None)
    }
    #[cfg(any(test, feature = "test-support"))]
    fn last_confirmed_runtime_receipt(&self) -> Option<Arc<RuntimeApplyReceipt>> {
        None
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn observe_runtime_baseline(&self) -> anyhow::Result<KnownRuntimeState> {
        anyhow::bail!(
            "this core lifecycle adapter does not expose authoritative runtime baseline evidence"
        )
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn restore_runtime_receipt(
        &self,
        _receipt: Arc<RuntimeApplyReceipt>,
    ) -> anyhow::Result<()> {
        anyhow::bail!("this core lifecycle adapter cannot restore a confirmed runtime receipt")
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn restore_runtime_baseline(&self, baseline: &KnownRuntimeState) -> anyhow::Result<()> {
        match baseline {
            KnownRuntimeState::Applied(receipt) => {
                self.restore_runtime_receipt(receipt.clone()).await
            }
            KnownRuntimeState::Stopped | KnownRuntimeState::NeverApplied => self.stop().await,
        }
    }
    #[cfg(any(test, feature = "test-support"))]
    fn recovery_notify(&self) -> Option<Arc<tokio::sync::Notify>> {
        None
    }
    fn outcome_uncertain(&self) -> bool {
        false
    }

    #[cfg(any(test, feature = "test-support"))]
    fn runtime_transform_diagnostics(&self) -> anyhow::Result<Option<RuntimeTransformDiagnostics>> {
        Ok(None)
    }

    #[cfg(any(test, feature = "test-support"))]
    fn promoted_runtime_snapshot(&self) -> Option<Arc<RuntimeSnapshot>> {
        None
    }

    /// Ref pending-product maintenance: no new Core submit is permitted.
    /// The production bridge checks the currently accepted runtime receipt.
    #[cfg(any(test, feature = "test-support"))]
    fn candidate_context(&self) -> Option<crate::client::reconciler::apply::CandidateContext> {
        None
    }

    #[cfg(any(test, feature = "test-support"))]
    fn pending_runtime_product_target(&self) -> Option<String> {
        None
    }
    #[cfg(any(test, feature = "test-support"))]
    async fn republish_pending_runtime_product(&self, _target: &str) -> anyhow::Result<bool> {
        Ok(false)
    }

    #[cfg(any(test, feature = "test-support"))]
    fn effective_clash_info(&self) -> crate::client::clash_info::ClashInfo {
        unreachable!("only injected test controllers supply detached Clash information")
    }

    #[cfg(any(test, feature = "test-support"))]
    async fn active_clash_info(&self) -> anyhow::Result<crate::client::clash_info::ClashInfo> {
        let status = self.status().await?;
        if !matches!(status.state, chimera_ipc::api::status::CoreState::Running) {
            anyhow::bail!("the core API is unavailable because the core is not running");
        }
        Ok(self.effective_clash_info())
    }

    /// Only fixtures without a Core actor may supply a detached controller.
    #[cfg(any(test, feature = "test-support"))]
    async fn clash_api_client(&self) -> anyhow::Result<crate::actor_v2::api::ApiClient> {
        let info = self.active_clash_info().await?;
        crate::actor_v2::api::ApiClient::new_unbound(info.server, info.secret)
    }

    #[cfg(any(test, feature = "test-support"))]
    async fn on_profile_change(&self, _break_when: bool) {
        unreachable!("only injected test controllers handle detached profile changes")
    }
}

#[async_trait]
impl RunningConfigPort for crate::actor_v2::CoreClient {
    async fn read(&self) -> anyhow::Result<ClashRuntimeConfig> {
        self.api_client().await?.get_configs().await
    }

    async fn patch(&self, patch: &Mapping) -> anyhow::Result<()> {
        self.api_client().await?.patch_configs(patch).await
    }
}
