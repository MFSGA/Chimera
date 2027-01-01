//! Source-owned boundaries for independent checks and committed-state notifications.

use chimera_config::{application::ChimeraAppConfig, clash::config::ClashConfig};
use chimera_runtime_values::{
    candidate::CandidateSnapshotId, configuration::BackgroundChangeOrigin,
};

/// Who asked a source owner for a change. A caller that does not wait on
/// the answer names its origin, so the owner reports the outcome under it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Attribution {
    /// The origin a failure of this change is reported under; `None` for
    /// a caller that receives the error itself.
    pub refused: Option<BackgroundChangeOrigin>,
    /// The origin whose failures this change's commit concludes, besides
    /// the settings the commit changes.
    pub concludes: Option<BackgroundChangeOrigin>,
}

/// The setting a tray item or a shortcut changes, as the owner of that
/// setting compares a commit's states to tell whether the commit changed
/// it, and so concluded the setting's earlier refusals.
#[derive(Clone, Copy)]
pub(crate) enum TraySetting {
    Application(fn(&ChimeraAppConfig, &ChimeraAppConfig) -> bool),
    Clash(fn(&ClashConfig, &ClashConfig) -> bool),
}

impl TraySetting {
    /// Every origin a tray item or a shortcut reports under. The hotkey
    /// tests hold each action's origin to this list.
    pub(crate) const ORIGINS: [BackgroundChangeOrigin; 4] = [
        BackgroundChangeOrigin::ActionClashMode,
        BackgroundChangeOrigin::ActionSystemProxy,
        BackgroundChangeOrigin::ActionTunMode,
        BackgroundChangeOrigin::ActionTransparentProxy,
    ];

    /// The setting `origin` refers to; a new origin must say which commit
    /// clears its row.
    pub(crate) fn of(origin: BackgroundChangeOrigin) -> Option<Self> {
        match origin {
            BackgroundChangeOrigin::SyncApplication
            | BackgroundChangeOrigin::SyncClash
            | BackgroundChangeOrigin::SyncProfiles => None,
            BackgroundChangeOrigin::ActionClashMode => Some(Self::Clash(|before, after| {
                before.overrides.mode() != after.overrides.mode()
            })),
            BackgroundChangeOrigin::ActionSystemProxy => {
                Some(Self::Application(|before, after| {
                    before.enable_system_proxy != after.enable_system_proxy
                }))
            }
            BackgroundChangeOrigin::ActionTunMode => Some(Self::Clash(|before, after| {
                before.enable_tun_mode != after.enable_tun_mode
            })),
            BackgroundChangeOrigin::ActionTransparentProxy => Some(Self::Clash(|before, after| {
                before.transparent_proxy.mode != after.transparent_proxy.mode
            })),
        }
    }

    /// The tray settings an application commit changed.
    pub(crate) fn changed_application(
        before: &ChimeraAppConfig,
        after: &ChimeraAppConfig,
    ) -> impl Iterator<Item = BackgroundChangeOrigin> {
        Self::ORIGINS.into_iter().filter(|origin| {
            matches!(Self::of(*origin), Some(Self::Application(changed)) if changed(before, after))
        })
    }

    /// The tray settings a Clash commit changed.
    pub(crate) fn changed_clash(
        before: &ClashConfig,
        after: &ClashConfig,
    ) -> impl Iterator<Item = BackgroundChangeOrigin> {
        Self::ORIGINS.into_iter().filter(|origin| {
            matches!(Self::of(*origin), Some(Self::Clash(changed)) if changed(before, after))
        })
    }
}

/// Where source owners report the changes they decide, as they decide them.
pub(crate) trait OutcomeRecord: Send + Sync + 'static {
    /// The commit at `version` concluded `origins`.
    fn committed(&self, origins: &[BackgroundChangeOrigin], version: u64);
    /// A change from `origin` failed after `version`, as its owner's
    /// `refusal`-th failure, and kept `candidate`.
    fn refused(
        &self,
        origin: BackgroundChangeOrigin,
        version: u64,
        refusal: u64,
        message: String,
        candidate: CandidateSnapshotId,
    );
}

/// An owner's side of [`OutcomeRecord`]: it numbers the failures it
/// reports, so they stay in the order it decided them.
#[derive(Default)]
pub(crate) struct OwnerOutcomes {
    refusals: u64,
}

impl OwnerOutcomes {
    /// The commit at `version` changed `settings`.
    pub(crate) fn committed(
        &self,
        record: &dyn OutcomeRecord,
        attribution: Attribution,
        settings: impl IntoIterator<Item = BackgroundChangeOrigin>,
        version: chimera_state_engine::Version,
    ) {
        let origins: Vec<_> = settings.into_iter().chain(attribution.concludes).collect();
        if !origins.is_empty() {
            record.committed(&origins, *version.as_ref());
        }
    }

    /// The change failed while the owner stood at `version`; only a failure
    /// a caller does not wait on and that kept a candidate is reported.
    pub(crate) fn failed(
        &mut self,
        record: &dyn OutcomeRecord,
        attribution: Attribution,
        version: chimera_state_engine::Version,
        error: &(dyn std::error::Error + 'static),
        candidate: Option<&CandidateSnapshotId>,
    ) {
        let (Some(origin), Some(candidate)) = (attribution.refused, candidate) else {
            return;
        };
        self.refusals += 1;
        record.refused(
            origin,
            *version.as_ref(),
            self.refusals,
            snafu::Report::from_error(error).to_string(),
            candidate.clone(),
        );
    }
}

tokio::task_local! { pub(crate) static ATTRIBUTION: Attribution; }
impl Attribution {
    /// A change from `origin`, whose commit concludes that origin's
    /// earlier failures.
    pub(crate) fn from(origin: BackgroundChangeOrigin) -> Self {
        Self {
            refused: Some(origin),
            concludes: Some(origin),
        }
    }
}

impl Attribution {
    pub(crate) fn current() -> Self {
        ATTRIBUTION.try_with(|by| *by).unwrap_or_default()
    }
}
/// A candidate is checked without changing the running core or publishing source state.
pub struct RuntimeCandidate {
    /// Repeated refreshes replace the previous evidence for this profile.
    pub background: Option<chimera_config::profile::ProfileId>,
    pub change: super::DomainChange,
    pub staged: std::collections::BTreeMap<String, String>,
}

/// What a passing check hands its source: the checked candidate, kept for
/// inspection only when the source then fails to commit the change. It
/// lives as long as that commit.
#[must_use]
#[derive(Default)]
pub struct CheckPass {
    checked: Option<Box<dyn KeepChecked>>,
}

/// Keeps the candidate a check passed; the check that built it implements it.
#[async_trait::async_trait]
pub(crate) trait KeepChecked: Send + Sync + 'static {
    async fn keep(
        self: Box<Self>,
    ) -> Option<chimera_runtime_values::candidate::CandidateSnapshotId>;
}

/// A source's failure to commit a change, which can name the checked
/// candidate.
pub(crate) trait CommitFailure: Sized {
    fn carries_candidate_snapshot_id(&self) -> bool;
    fn with_candidate_snapshot_id(
        self,
        id: chimera_runtime_values::candidate::CandidateSnapshotId,
    ) -> Self;
}

impl CheckPass {
    pub(crate) fn new(checked: impl KeepChecked) -> Self {
        Self {
            checked: Some(Box::new(checked)),
        }
    }

    /// Keeps the checked candidate, for a committed change whose completion
    /// was deferred.
    pub(crate) async fn keep(
        self,
    ) -> Option<chimera_runtime_values::candidate::CandidateSnapshotId> {
        self.checked?.keep().await
    }

    /// `error`, naming the checked candidate when it is a failure to commit
    /// the change: a version conflict, a write or a materialization failure.
    pub(crate) async fn keep_for<E: CommitFailure>(self, error: E) -> E {
        let Some(checked) = self
            .checked
            .filter(|_| error.carries_candidate_snapshot_id())
        else {
            return error;
        };
        match checked.keep().await {
            Some(id) => error.with_candidate_snapshot_id(id),
            None => error,
        }
    }
}

impl CommitFailure for crate::state::config_error::ConfigError {
    fn carries_candidate_snapshot_id(&self) -> bool {
        self.carries_candidate_snapshot_id()
    }
    fn with_candidate_snapshot_id(
        self,
        id: chimera_runtime_values::candidate::CandidateSnapshotId,
    ) -> Self {
        self.with_candidate_snapshot_id(id)
    }
}

impl CommitFailure for crate::state::profiles::ProfilesError {
    fn carries_candidate_snapshot_id(&self) -> bool {
        self.carries_candidate_snapshot_id()
    }
    fn with_candidate_snapshot_id(
        self,
        id: chimera_runtime_values::candidate::CandidateSnapshotId,
    ) -> Self {
        self.with_candidate_snapshot_id(id)
    }
}

/// Reports nothing, for owners whose outcomes no one records.
#[cfg(any(test, feature = "test-support"))]
pub(crate) struct NoOutcomes;

#[cfg(any(test, feature = "test-support"))]
impl OutcomeRecord for NoOutcomes {
    fn committed(&self, _: &[BackgroundChangeOrigin], _: u64) {}
    fn refused(
        &self,
        _: BackgroundChangeOrigin,
        _: u64,
        _: u64,
        _: String,
        _: CandidateSnapshotId,
    ) {
    }
}

/// Source-owned boundary for independent checks and committed-state notifications.
#[async_trait::async_trait]
pub trait RuntimeGate: Send + Sync + 'static {
    async fn check(
        &self,
        candidate: RuntimeCandidate,
    ) -> Result<(), std::sync::Arc<chimera_contracts::runtime_error::RuntimeError>>;
    async fn check_pass(
        &self,
        candidate: RuntimeCandidate,
    ) -> Result<CheckPass, std::sync::Arc<chimera_contracts::runtime_error::RuntimeError>> {
        self.check(candidate).await.map(|()| CheckPass::default())
    }
    /// Check a candidate without reserving an apply on the current host.
    async fn validate_for_reconcile(
        &self,
        candidate: RuntimeCandidate,
    ) -> Result<CheckPass, std::sync::Arc<chimera_contracts::runtime_error::RuntimeError>> {
        self.check_pass(candidate).await
    }
    fn committed_for_reconcile(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        version: chimera_state_engine::Version,
    ) {
        self.committed(domain, version);
    }
    async fn check_pass_with_receipt(
        &self,
        candidate: RuntimeCandidate,
        interrupt_mode: bool,
    ) -> Result<(String, CheckPass), std::sync::Arc<chimera_contracts::runtime_error::RuntimeError>>
    {
        self.check_with_receipt(candidate, interrupt_mode)
            .await
            .map(|receipt| (receipt, CheckPass::default()))
    }
    async fn check_with_receipt(
        &self,
        _candidate: RuntimeCandidate,
        _interrupt_mode: bool,
    ) -> Result<String, std::sync::Arc<chimera_contracts::runtime_error::RuntimeError>> {
        use chimera_contracts::runtime_error::{RuntimeCheckUnavailable, RuntimeError};
        Err(std::sync::Arc::new(RuntimeError::CheckUnavailable {
            candidate_snapshot_id: None,
            reason: RuntimeCheckUnavailable::NotChecked {
                reason: "exact candidate receipts are unavailable".into(),
            },
        }))
    }
    fn committed_with_receipt(
        &self,
        _domain: chimera_contracts::mutation::ConfigDomain,
        _version: chimera_state_engine::Version,
        _receipt: String,
    ) {
        unreachable!("a gate returning a receipt must implement settlement")
    }
    fn abort_with_receipt(
        &self,
        _domain: chimera_contracts::mutation::ConfigDomain,
        _receipt: String,
    ) {
        unreachable!("a gate returning a receipt must implement cancellation")
    }
    fn source_only_committed(
        &self,
        _domain: chimera_contracts::mutation::ConfigDomain,
        _version: chimera_state_engine::Version,
    ) {
    }
    fn committed(
        &self,
        domain: chimera_contracts::mutation::ConfigDomain,
        version: chimera_state_engine::Version,
    );
}

/// Intent from the desktop command that a before/after comparison cannot recover.
#[derive(Debug, Default, Clone, Copy)]
pub struct CheckOptions {
    pub force: bool,
    pub interrupt_mode: bool,
    /// Re-observe the host after publication instead of applying to its predecessor.
    pub reconcile: bool,
}

/// One source-owned check. A checked apply reserves its precise proposal;
/// host transitions keep only diagnostic evidence until a fresh plan.
pub struct CheckedReceipt {
    gate: std::sync::Arc<dyn RuntimeGate>,
    domain: chimera_contracts::mutation::ConfigDomain,
    receipt: Option<String>,
    pass: CheckPass,
}

impl std::fmt::Debug for CheckedReceipt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckedReceipt")
            .field("domain", &self.domain)
            .finish_non_exhaustive()
    }
}

impl CheckedReceipt {
    pub(crate) async fn check(
        gate: std::sync::Arc<dyn RuntimeGate>,
        domain: chimera_contracts::mutation::ConfigDomain,
        candidate: RuntimeCandidate,
        interrupt_mode: bool,
    ) -> Result<Self, crate::state::config_error::ConfigError> {
        let (receipt, pass) = gate
            .check_pass_with_receipt(candidate, interrupt_mode)
            .await
            .map_err(|error| {
                crate::state::config_error::ConfigError::runtime_check_failure(domain, error)
            })?;
        Ok(Self {
            gate,
            domain,
            receipt: Some(receipt),
            pass,
        })
    }

    pub(crate) async fn for_reconcile(
        gate: std::sync::Arc<dyn RuntimeGate>,
        domain: chimera_contracts::mutation::ConfigDomain,
        candidate: RuntimeCandidate,
    ) -> Result<Self, crate::state::config_error::ConfigError> {
        let pass = gate
            .validate_for_reconcile(candidate)
            .await
            .map_err(|error| {
                crate::state::config_error::ConfigError::runtime_check_failure(domain, error)
            })?;
        Ok(Self {
            gate,
            domain,
            receipt: None,
            pass,
        })
    }

    pub(crate) async fn failed(
        receipt: Option<Self>,
        error: crate::state::config_error::ConfigError,
    ) -> crate::state::config_error::ConfigError {
        let Some(mut receipt) = receipt else {
            return error;
        };
        let pass = std::mem::take(&mut receipt.pass);
        drop(receipt);
        pass.keep_for(error).await
    }

    pub(crate) fn committed(mut self, version: crate::state::Version) {
        if let Some(receipt) = self.receipt.take() {
            self.gate
                .committed_with_receipt(self.domain, version, receipt);
        } else {
            self.gate.committed_for_reconcile(self.domain, version);
        }
    }
}
impl Drop for CheckedReceipt {
    fn drop(&mut self) {
        if let Some(receipt) = self.receipt.take() {
            self.gate.abort_with_receipt(self.domain, receipt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Version;
    use chimera_contracts::{mutation::ConfigDomain, runtime_error::RuntimeError};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct RecordingGate {
        events: Mutex<Vec<String>>,
    }
    #[async_trait::async_trait]
    impl RuntimeGate for RecordingGate {
        async fn check(&self, _: RuntimeCandidate) -> Result<(), Arc<RuntimeError>> {
            unreachable!("native commits require exact receipts")
        }
        async fn check_with_receipt(
            &self,
            _: RuntimeCandidate,
            _: bool,
        ) -> Result<String, Arc<RuntimeError>> {
            Ok("candidate-1".into())
        }
        fn committed(&self, _: ConfigDomain, _: Version) {
            unreachable!("native commits settle exact receipts")
        }
        fn committed_with_receipt(&self, domain: ConfigDomain, version: Version, receipt: String) {
            self.events
                .lock()
                .unwrap()
                .push(format!("commit:{domain:?}:{}:{receipt}", version.as_ref()));
        }
        fn abort_with_receipt(&self, domain: ConfigDomain, receipt: String) {
            self.events
                .lock()
                .unwrap()
                .push(format!("abort:{domain:?}:{receipt}"));
        }
    }
    async fn proposal(gate: Arc<RecordingGate>) -> CheckedReceipt {
        CheckedReceipt::check(
            gate,
            ConfigDomain::Application,
            RuntimeCandidate {
                background: None,
                change: super::super::DomainChange::Application {
                    candidate: Arc::new(Default::default()),
                },
                staged: Default::default(),
            },
            false,
        )
        .await
        .unwrap()
    }
    #[tokio::test]
    async fn dropping_uncommitted_receipt_aborts_only_that_proposal() {
        let gate = Arc::new(RecordingGate::default());
        drop(proposal(gate.clone()).await);
        assert_eq!(
            *gate.events.lock().unwrap(),
            ["abort:Application:candidate-1"]
        );
    }
    #[tokio::test]
    async fn durable_receipt_settles_once_without_abort() {
        let gate = Arc::new(RecordingGate::default());
        proposal(gate.clone()).await.committed(Version::new(7));
        assert_eq!(
            *gate.events.lock().unwrap(),
            ["commit:Application:7:candidate-1"]
        );
    }
}
