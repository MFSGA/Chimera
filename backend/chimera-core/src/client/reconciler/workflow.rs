//! Shared serialized runtime intent, source admission and host preference.
use crate::actor_v2::endpoint::ExecutionHost;
use crate::client::{candidate_inspection::CandidateStore, runtime::RuntimeApplyReceipt};
use chimera_contracts::runtime_error::RuntimeError;
use chimera_runtime_values::candidate::CandidateSnapshotId;
use std::sync::Arc;

use crate::client::core_lifecycle::effective_host;

use super::{
    attempt::CommittedTargetAdvanced,
    checked::CheckedRuntimeInbox,
    committed::{SourceDomain, SourceVersions},
    plan::{RunIntent, Trigger},
    release::ServiceReleaseDebt,
    service_evidence::ServiceEvidence,
};
#[derive(Debug, Clone, Copy)]
pub enum AdmissionCommand {
    Start,
    Stop,
    Automatic,
    Checked {
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        has_target: bool,
    },
    Other,
}
/// Runtime-owned fields of the single production mailbox. Lower-host and
/// source actors own neither its desired run intent nor its checked cache.
pub struct RuntimeReconcilerState {
    pub application: Option<crate::client::application::ApplicationClient>,
    pub schedule_ticks: bool,
    pub health_check: bool,
    pub closing_token: tokio_util::sync::CancellationToken,
    pub dirty: bool,
    pub dirty_tick_scheduled: bool,
    pub source_dirty: bool,
    pub source_after_handoff: bool,
    pub run_intent: RunIntent,
    pub checked: CheckedRuntimeInbox,
    pub seen_sources: SourceVersions,
    pub service_handoff_maintenance: Option<String>,
    pub service_release_debt: ServiceReleaseDebt,
    pub service_recovery_maintenance: Option<String>,
    pub connection_interruption_maintenance: Option<String>,
}

impl Default for RuntimeReconcilerState {
    fn default() -> Self {
        Self {
            application: None,
            schedule_ticks: false,
            health_check: false,
            closing_token: Default::default(),
            dirty: false,
            dirty_tick_scheduled: false,
            source_dirty: false,
            source_after_handoff: false,
            run_intent: RunIntent::Running,
            checked: Default::default(),
            seen_sources: Default::default(),
            service_handoff_maintenance: None,
            service_release_debt: Default::default(),
            service_recovery_maintenance: None,
            connection_interruption_maintenance: None,
        }
    }
}

pub enum RuntimeAdmission {
    Run,
    RejectStoppedChecked,
    RejectStaleChecked,
    SkipInactive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckedSourceNoticeKind {
    Current,
    Duplicate,
    Stale,
    Superseded,
}

pub struct CheckedSourceNotice {
    pub previous: Option<chimera_state_engine::Version>,
    pub mode_requested: bool,
    pub kind: CheckedSourceNoticeKind,
}

impl RuntimeReconcilerState {
    pub(super) fn sync_health_check(
        &mut self,
        service: &dyn crate::client::core_lifecycle::ports::ServiceLifecyclePort,
    ) {
        let wanted = self.schedule_ticks
            && !self.closing()
            && self
                .application
                .as_ref()
                .is_some_and(|application| application.snapshot().state.enable_service_mode);
        if self.health_check != wanted {
            self.health_check = wanted;
            service.set_service_health_check(wanted);
        }
    }

    pub(super) fn closing(&self) -> bool {
        self.closing_token.is_cancelled()
    }

    /// Admission uses the same immutable intent/checked-version facts as
    /// the native command dispatcher, without depending on host commands.
    pub fn admit(&mut self, command: AdmissionCommand) -> RuntimeAdmission {
        match command {
            AdmissionCommand::Stop => {
                self.run_intent = RunIntent::Stopped;
                self.clear_dirty();
            }
            AdmissionCommand::Start => self.run_intent = RunIntent::Running,
            _ => {}
        }
        if self.run_intent == RunIntent::Stopped {
            match command {
                AdmissionCommand::Checked { .. } => return RuntimeAdmission::RejectStoppedChecked,
                AdmissionCommand::Automatic => return RuntimeAdmission::SkipInactive,
                _ => {}
            }
        }
        if let AdmissionCommand::Checked {
            domain,
            version,
            has_target,
        } = command
            && (self.seen_sources.observed(domain) != Some(version) || !has_target)
        {
            return RuntimeAdmission::RejectStaleChecked;
        }
        RuntimeAdmission::Run
    }

    /// Observe the monotonic source publication and revoke any receipt that
    /// can no longer authorize an apply. Scheduler decisions stay with the
    /// same mailbox: stale runtime intent can request latest-source recovery.
    pub fn observe_checked_source(
        &mut self,
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        request: Option<&str>,
    ) -> CheckedSourceNotice {
        let previous = self.seen_sources.observed(domain);
        let mode_requested =
            request.is_some_and(|receipt| self.checked.requests_mode_interruption(domain, receipt));
        self.seen_sources.observe_version(domain, version);
        let kind = if previous == Some(version) {
            if let Some(request) = request {
                self.checked.discard_request(domain, request);
            }
            CheckedSourceNoticeKind::Duplicate
        } else if previous.is_some_and(|seen| *seen > *version) {
            if let Some(request) = request {
                self.checked.discard_request(domain, request);
            } else {
                self.checked.discard_domain(domain);
            }
            CheckedSourceNoticeKind::Stale
        } else if self.seen_sources.observed(domain) != Some(version) {
            CheckedSourceNoticeKind::Superseded
        } else {
            CheckedSourceNoticeKind::Current
        };
        CheckedSourceNotice {
            previous,
            mode_requested,
            kind,
        }
    }

    pub fn clear_dirty(&mut self) {
        self.dirty = false;
        self.source_dirty = false;
        self.source_after_handoff = false;
        self.connection_interruption_maintenance = None;
    }

    pub fn maintenance(&self, product: Option<&str>) -> Option<String> {
        let service_release = self.service_release_debt.maintenance();
        let details: Vec<_> = [
            self.service_handoff_maintenance.as_deref(),
            service_release.as_deref(),
            self.service_recovery_maintenance.as_deref(),
            product,
            self.connection_interruption_maintenance.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!details.is_empty()).then(|| details.join("; "))
    }
}

/// A late authoritative source change is a replan request, not evidence
/// that the preceding Core operation converged the latest durable target.
/// Source notices can arrive in the CoreLifecycle mailbox while a source
/// round owns the single Core executor. The worker's own post-Core source
/// read is not sufficient if a new *message* is received immediately after
/// that read, but before Completed is handled. A verified old Core receipt
/// cannot settle the newer version or release an S2 continuation.
pub fn source_committed_during_round(
    trigger: Trigger,
    started: &SourceVersions,
    latest: &SourceVersions,
) -> bool {
    trigger == Trigger::SourceCommitted && started != latest
}

pub fn committed_target_advanced(result: &anyhow::Result<()>) -> bool {
    result.as_ref().err().is_some_and(|error| {
        error.downcast_ref::<ProfilesSourceAdvanced>().is_some()
            || error.downcast_ref::<CommittedTargetAdvanced>().is_some()
    })
}

/// On a source fallback, never discard an acknowledged Mode effect silently:
/// only a *fresh* committed receipt with a mode intent and no matching Core
/// dispatch can create outstanding effect debt. Duplicate/out-of-order notices
/// do not create a second effect or overwrite the first operation's status.
pub fn checked_mode_effect_deferred(
    previous: Option<chimera_state_engine::Version>,
    version: chimera_state_engine::Version,
    mode_requested: bool,
    checked_dispatched: bool,
    running: bool,
) -> bool {
    mode_requested && !checked_dispatched && running && previous.is_none_or(|seen| *version > *seen)
}

pub fn deferred_mode_effect_degradation(
    version: chimera_state_engine::Version,
) -> chimera_contracts::runtime::Degradation {
    use chimera_contracts::runtime::{
        Degradation, DegradationPhase, DegradationReason, InterruptFailure,
    };
    Degradation {
        phase: DegradationPhase::SystemEffect,
        reason: DegradationReason::ModeInterruptionFailed {
            cause: InterruptFailure::Unavailable,
        },
        message: format!(
            "Checked Clash source version {version} was deferred to latest-source recovery; its Mode interruption is not confirmed"
        ),
        retryable: false,
    }
}

/// An older source generation became stale while the single runtime actor
/// was building or applying it. The actor must schedule another latest-source
/// round, but must not blindly retry arbitrary Core apply failures.
#[derive(Debug, thiserror::Error)]
#[error("Profiles source advanced while reconciling runtime: {before} -> {after}")]
pub struct ProfilesSourceAdvanced {
    pub before: u64,
    pub after: u64,
}

/// Apply ref's effective host preference to the same typed Service evidence
/// used by the owner planner. Chimera's foreign-owner and generation fence
/// must remain outside the generic upstream policy.
pub fn desired_host(
    application: &chimera_config::application::ChimeraAppConfig,
    service: &ServiceEvidence,
    readiness: Option<bool>,
    owner: ExecutionHost,
) -> ExecutionHost {
    if matches!(service, ServiceEvidence::ForeignCore { .. }) {
        return ExecutionHost::Local;
    }
    effective_host(application, readiness, owner)
}

pub enum WaitEvidence {
    /// The wait had no build to keep; a later one with a build keeps it.
    Nothing,
    /// The build was kept under this ID.
    Kept(CandidateSnapshotId),
    /// The build could not be kept, such as one too large; its later waits
    /// do not try again.
    Unkept,
}

/// `cause`, naming the candidate `id` when one was kept. A cause shared
/// elsewhere stays as it is.
pub(super) fn naming(
    cause: Arc<RuntimeError>,
    id: Option<CandidateSnapshotId>,
) -> Arc<RuntimeError> {
    let Some(id) = id else {
        return cause;
    };
    match Arc::try_unwrap(cause) {
        Ok(error) => Arc::new(error.with_candidate_snapshot_id(id)),
        Err(shared) => shared,
    }
}

impl std::fmt::Debug for RuntimeReconciler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeReconciler").finish_non_exhaustive()
    }
}
/// One session keeps candidate evidence across workers. The lifecycle owner
/// supplies the settled attempt and the receipt for the unpublished product.
pub(crate) struct RuntimeReconciler {
    pub(super) candidates: Arc<CandidateStore>,
    pub(super) waiting_candidate: Option<(String, WaitEvidence)>,
    pub(super) pending_product: Option<(
        Arc<super::super::runtime::RuntimeSnapshot>,
        Arc<RuntimeApplyReceipt>,
        Option<CandidateSnapshotId>,
    )>,
    pub(super) attempt: Option<super::plan::Attempt>,
}
impl RuntimeReconciler {
    pub(crate) fn new(candidates: Arc<CandidateStore>) -> Self {
        Self {
            candidates,
            waiting_candidate: None,
            pending_product: None,
            attempt: None,
        }
    }

    pub(super) fn maintenance_candidate(&self) -> Option<CandidateSnapshotId> {
        self.pending_product
            .as_ref()
            .and_then(|(_, _, kept)| kept.clone())
    }

    /// Every candidate a later round can report without keeping it again:
    /// the ones `conclusion` and the pending publication name, the failed
    /// attempt a round can replay, and the one a waiting target names again.
    pub(super) fn reportable_candidates(
        &self,
        conclusion: &super::Conclusion,
    ) -> Vec<CandidateSnapshotId> {
        use super::Conclusion;
        let reported = match conclusion {
            Conclusion::Waiting { cause }
            | Conclusion::NotInEffect { cause }
            | Conclusion::Unknown { cause } => cause.candidate_snapshot_id(),
            Conclusion::Converged | Conclusion::Inactive | Conclusion::Closed => None,
        };
        let attempt = self
            .attempt
            .as_ref()
            .and_then(|attempt| match &attempt.outcome {
                super::plan::AttemptOutcome::Refused(cause)
                | super::plan::AttemptOutcome::Blocked(cause)
                | super::plan::AttemptOutcome::Unknown(cause) => cause.candidate_snapshot_id(),
                super::plan::AttemptOutcome::Applied => None,
            });
        let waiting = match &self.waiting_candidate {
            Some((_, WaitEvidence::Kept(id))) => Some(id),
            _ => None,
        };
        let product = self
            .pending_product
            .as_ref()
            .and_then(|(_, _, kept)| kept.as_ref());
        let mut ids: Vec<CandidateSnapshotId> = Vec::new();
        for id in [reported, product, attempt, waiting].into_iter().flatten() {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor_v2::service_policy::ServicePhase;

    #[test]
    fn script_storage_supersedes_only_an_older_round() {
        let mut latest = SourceVersions::default();
        latest.observe_script_storage(7);
        let started = latest.clone();
        latest.observe_script_storage(6);
        assert!(!source_committed_during_round(
            Trigger::SourceCommitted,
            &started,
            &latest
        ));
        latest.observe_script_storage(8);
        assert!(source_committed_during_round(
            Trigger::SourceCommitted,
            &started,
            &latest
        ));
    }

    #[test]
    fn stop_retains_source_versions_and_only_explicit_start_resumes_runtime() {
        let mut state = RuntimeReconcilerState::default();
        state.seen_sources.observe(SourceDomain::Profiles, 4);
        state.dirty = true;
        state.source_dirty = true;
        state.source_after_handoff = true;
        assert!(matches!(
            state.admit(AdmissionCommand::Stop),
            RuntimeAdmission::Run
        ));
        assert_eq!(state.run_intent, RunIntent::Stopped);
        assert!(!state.dirty && !state.source_dirty && !state.source_after_handoff);
        assert!(matches!(
            state.admit(AdmissionCommand::Automatic),
            RuntimeAdmission::SkipInactive
        ));
        assert!(matches!(
            state.admit(AdmissionCommand::Automatic),
            RuntimeAdmission::SkipInactive
        ));
        assert!(matches!(
            state.admit(AdmissionCommand::Automatic),
            RuntimeAdmission::SkipInactive
        ));
        assert_eq!(state.seen_sources.version(SourceDomain::Profiles), Some(4));
        assert!(matches!(
            state.admit(AdmissionCommand::Start),
            RuntimeAdmission::Run
        ));
        assert_eq!(state.run_intent, RunIntent::Running);
    }

    #[test]
    fn checked_notices_never_move_a_source_version_backward() {
        let mut state = RuntimeReconcilerState::default();
        assert_eq!(
            state
                .observe_checked_source(
                    SourceDomain::Clash,
                    chimera_state_engine::Version::new(5),
                    None
                )
                .kind,
            CheckedSourceNoticeKind::Current
        );
        assert_eq!(
            state
                .observe_checked_source(
                    SourceDomain::Clash,
                    chimera_state_engine::Version::new(5),
                    None
                )
                .kind,
            CheckedSourceNoticeKind::Duplicate
        );
        assert_eq!(
            state
                .observe_checked_source(
                    SourceDomain::Clash,
                    chimera_state_engine::Version::new(4),
                    None
                )
                .kind,
            CheckedSourceNoticeKind::Stale
        );
        assert_eq!(state.seen_sources.version(SourceDomain::Clash), Some(5));
        assert_eq!(state.seen_sources.version(SourceDomain::Profiles), None);
    }

    #[test]
    fn ref_effective_host_keeps_unknown_owner_and_respects_generation_fence() {
        let desired_host = |app: &chimera_config::application::ChimeraAppConfig,
                            service: &ServiceEvidence,
                            generation,
                            failed,
                            owner| {
            super::desired_host(
                app,
                service,
                crate::client::core_lifecycle::workflow::service_usable(
                    service.phase(),
                    generation,
                    failed,
                ),
                owner,
            )
        };
        let enabled = chimera_config::application::ChimeraAppConfig {
            enable_service_mode: true,
            ..Default::default()
        };
        let disabled = chimera_config::application::ChimeraAppConfig {
            enable_service_mode: false,
            ..Default::default()
        };
        let unknown = ServiceEvidence::Unreadable {
            phase: ServicePhase::Unknown,
        };
        let ready = ServiceEvidence::CoreStopped {
            ready: true,
            phase: ServicePhase::Ready,
            runtime_owned: true,
        };
        let foreign = ServiceEvidence::ForeignCore {
            ready: true,
            phase: ServicePhase::Ready,
        };
        assert_eq!(
            desired_host(&enabled, &unknown, 7, None, ExecutionHost::Service),
            ExecutionHost::Service
        );
        assert_eq!(
            desired_host(&enabled, &unknown, 7, None, ExecutionHost::Local),
            ExecutionHost::Local
        );
        assert_eq!(
            desired_host(&enabled, &ready, 7, None, ExecutionHost::Local),
            ExecutionHost::Service
        );
        assert_eq!(
            desired_host(&enabled, &ready, 7, Some(7), ExecutionHost::Service),
            ExecutionHost::Local
        );
        assert_eq!(
            desired_host(&enabled, &ready, 8, Some(7), ExecutionHost::Local),
            ExecutionHost::Service
        );
        assert_eq!(
            desired_host(&enabled, &foreign, 7, None, ExecutionHost::Service),
            ExecutionHost::Local
        );
        assert_eq!(
            desired_host(&disabled, &ready, 7, None, ExecutionHost::Service),
            ExecutionHost::Local
        );
    }
}
