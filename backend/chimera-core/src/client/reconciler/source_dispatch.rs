//! Shared source message handling for the single RuntimeReconciler mailbox.
//! Only the desktop adapter performs queue insertion, timers and RPC replies.
use super::{
    checked::{CheckedRuntimeCandidate, CheckedSelection},
    committed::SourceDomain,
    plan::RunIntent,
    workflow::{
        CheckedSourceNoticeKind, RuntimeReconcilerState, checked_mode_effect_deferred,
        deferred_mode_effect_degradation,
    },
};
use chimera_contracts::{runtime::Degradation, runtime_error::RuntimeError};
use std::sync::Arc;

/// One synchronous mailbox observation; never sampled across a Core await.
#[derive(Clone, Copy, Debug, Default)]
pub struct SourceDispatchFacts {
    pub shutting_down: bool,
    pub uncertain: bool,
    pub startup_owner_unproven: bool,
    pub owner_transition_pending: bool,
    pub queue_full: bool,
    /// A durable checked proposal still queued for this domain, and whether
    /// its one-shot mode effect was requested.
    pub queued_checked: Option<(chimera_state_engine::Version, bool)>,
    pub authority_available: bool,
}

#[derive(Default)]
pub enum SourceAction {
    #[default]
    None,
    MarkDirty,
    RecoverStartup,
    ReplanAfterHandoff,
    ApplyChecked(CheckedRuntimeCandidate),
}

pub struct SourceDispatch {
    pub observe_source_only: bool,
    pub action: SourceAction,
    pub degradation: Option<Degradation>,
}

impl RuntimeReconcilerState {
    pub fn admit_checked_candidate(
        &mut self,
        checked: Option<CheckedRuntimeCandidate>,
        facts: SourceDispatchFacts,
    ) -> Result<(), Arc<RuntimeError>> {
        if self.closing() || facts.shutting_down || facts.uncertain {
            Err(Arc::new(RuntimeError::ShuttingDown))
        } else if let Some(checked) = checked {
            self.checked.accept(checked)
        } else {
            // Stopped intent saves without running. A recoverable owner
            // will re-establish itself from the committed source notice.
            Ok(())
        }
    }

    pub fn abort_checked_candidate(
        &mut self,
        domain: SourceDomain,
        request: Option<&str>,
    ) -> usize {
        match request {
            Some(request) => self.checked.discard_request(domain, request),
            None => self.checked.discard_domain(domain),
        }
    }

    fn running_and_available(&self, facts: SourceDispatchFacts) -> bool {
        !self.closing()
            && self.run_intent == RunIntent::Running
            && !facts.uncertain
            && !facts.shutting_down
    }

    fn request_latest_source(
        &mut self,
        facts: SourceDispatchFacts,
        force_handoff: bool,
        replan_pending: bool,
    ) -> SourceAction {
        if force_handoff || facts.startup_owner_unproven || facts.owner_transition_pending {
            self.source_after_handoff = true;
            if facts.startup_owner_unproven {
                SourceAction::RecoverStartup
            } else if replan_pending || !facts.owner_transition_pending {
                SourceAction::ReplanAfterHandoff
            } else {
                SourceAction::None
            }
        } else {
            self.source_dirty = true;
            SourceAction::MarkDirty
        }
    }

    pub fn dispatch_source_committed(
        &mut self,
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        reconcile_requested: bool,
        startup_recovery_required: bool,
        facts: SourceDispatchFacts,
    ) -> SourceDispatch {
        // A source-only write (notably explicit Start intent) advances the
        // same CAS fence as a runtime edit. The queued bytes must still be
        // refused once superseded, but their runtime work cannot disappear.
        let superseded = facts.queued_checked.filter(|(queued, _)| {
            self.seen_sources.observed(domain) == Some(*queued) && **queued < *version
        });
        let reconcile_requested = reconcile_requested || superseded.is_some();
        self.seen_sources.observe_version(domain, version);
        let action = if reconcile_requested && self.running_and_available(facts) {
            self.request_latest_source(facts, startup_recovery_required, false)
        } else {
            SourceAction::None
        };
        let degradation = superseded
            .filter(|(_, mode)| *mode && self.running_and_available(facts))
            .map(|(queued, _)| deferred_mode_effect_degradation(queued));
        if let Some(issue) = &degradation {
            self.connection_interruption_maintenance = Some(issue.message.clone());
        }
        SourceDispatch {
            observe_source_only: !reconcile_requested || self.run_intent == RunIntent::Stopped,
            action,
            degradation,
        }
    }

    /// Checked is an admitted proposal, never a second owner. Only a uniquely
    /// matched durable receipt can authorize the prepared submission.
    pub fn dispatch_checked_source(
        &mut self,
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        request: Option<&str>,
        facts: SourceDispatchFacts,
    ) -> SourceDispatch {
        let notice = self.observe_checked_source(domain, version, request);
        let action = match notice.kind {
            CheckedSourceNoticeKind::Duplicate => {
                tracing::debug!(?domain, %version, "duplicate checked commit ignored");
                SourceAction::None
            }
            CheckedSourceNoticeKind::Stale => {
                tracing::debug!(?domain, %version, previous = ?notice.previous, "stale checked receipt requires latest source recovery");
                if self.running_and_available(facts) {
                    self.request_latest_source(facts, false, true)
                } else {
                    SourceAction::None
                }
            }
            CheckedSourceNoticeKind::Superseded => {
                tracing::debug!(
                    ?domain,
                    %version,
                    "ignoring superseded checked source notice"
                );
                SourceAction::None
            }
            CheckedSourceNoticeKind::Current if !self.running_and_available(facts) => {
                tracing::debug!(
                    ?domain,
                    %version,
                    "checked commit observed while runtime stopped or unavailable"
                );
                SourceAction::None
            }
            CheckedSourceNoticeKind::Current
                if facts.startup_owner_unproven || facts.owner_transition_pending =>
            {
                self.request_latest_source(facts, false, true)
            }
            CheckedSourceNoticeKind::Current if facts.queue_full || !facts.authority_available => {
                self.source_dirty = true;
                SourceAction::MarkDirty
            }
            CheckedSourceNoticeKind::Current => {
                let (selection, checked) = self.checked.select_committed(domain, request);
                match (selection, checked) {
                    (CheckedSelection::Matched, Some(checked)) => {
                        SourceAction::ApplyChecked(checked)
                    }
                    (selection, _) => {
                        tracing::debug!(
                            ?domain,
                            ?selection,
                            "checked source requires latest-target recovery"
                        );
                        self.source_dirty = true;
                        SourceAction::MarkDirty
                    }
                }
            }
        };
        let degradation = checked_mode_effect_deferred(
            notice.previous,
            version,
            notice.mode_requested,
            matches!(action, SourceAction::ApplyChecked(_)),
            self.run_intent == RunIntent::Running && !facts.shutting_down,
        )
        .then(|| deferred_mode_effect_degradation(version));
        if let Some(degradation) = &degradation {
            self.connection_interruption_maintenance = Some(degradation.message.clone());
        }
        SourceDispatch {
            observe_source_only: true,
            action,
            degradation,
        }
    }

    pub fn take_explicit_checked(
        &mut self,
        domain: SourceDomain,
        version: chimera_state_engine::Version,
        target: &str,
        facts: SourceDispatchFacts,
    ) -> Option<CheckedRuntimeCandidate> {
        if !self.running_and_available(facts)
            || facts.startup_owner_unproven
            || facts.owner_transition_pending
            || facts.queue_full
            || self.seen_sources.observed(domain) != Some(version)
            || self.checked.matching_count(domain, Some(target)) != 1
        {
            return None;
        }
        let (selection, checked) = self.checked.take_unique(domain, Some(target));
        debug_assert_eq!(selection, CheckedSelection::Matched);
        checked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_only_intent_supersedes_a_queued_apply_without_losing_its_runtime_work() {
        let mut state = RuntimeReconcilerState::default();
        let domain = SourceDomain::Application;
        let version = chimera_state_engine::Version::new;
        state.seen_sources.observe_version(domain, version(2));
        let facts = SourceDispatchFacts {
            queued_checked: Some((version(2), false)),
            ..Default::default()
        };
        let result = state.dispatch_source_committed(domain, version(3), false, false, facts);
        assert!(matches!(result.action, SourceAction::MarkDirty));
        assert!(state.source_dirty);
        assert_eq!(state.seen_sources.version(domain), Some(3));
        assert!(matches!(
            state.admit(super::super::workflow::AdmissionCommand::Checked {
                domain,
                version: version(2),
                has_target: true,
            }),
            super::super::workflow::RuntimeAdmission::RejectStaleChecked
        ));
        let duplicate = state.dispatch_source_committed(domain, version(3), false, false, facts);
        assert!(matches!(duplicate.action, SourceAction::None));
    }

    #[test]
    fn source_commit_retains_handoff_debt_until_owner_proven() {
        let mut state = RuntimeReconcilerState::default();
        let domain = SourceDomain::Application;
        let facts = SourceDispatchFacts {
            startup_owner_unproven: true,
            ..Default::default()
        };
        let result = state.dispatch_source_committed(
            domain,
            chimera_state_engine::Version::new(7),
            true,
            false,
            facts,
        );
        assert!(matches!(result.action, SourceAction::RecoverStartup));
        assert!(state.source_after_handoff);
        assert!(!state.source_dirty);
        assert_eq!(state.seen_sources.version(domain), Some(7));
        let result = state.dispatch_source_committed(
            domain,
            chimera_state_engine::Version::new(8),
            true,
            true,
            SourceDispatchFacts::default(),
        );
        assert!(matches!(result.action, SourceAction::ReplanAfterHandoff));
        assert_eq!(state.seen_sources.version(domain), Some(8));
    }
    #[test]
    fn stopped_owner_observes_durable_source_without_automatic_submission() {
        let mut state = RuntimeReconcilerState::default();
        state.run_intent = RunIntent::Stopped;
        let result = state.dispatch_source_committed(
            SourceDomain::Profiles,
            chimera_state_engine::Version::new(3),
            true,
            false,
            Default::default(),
        );
        assert!(result.observe_source_only);
        assert!(matches!(result.action, SourceAction::None));
        let result = state.dispatch_checked_source(
            SourceDomain::Profiles,
            chimera_state_engine::Version::new(4),
            None,
            Default::default(),
        );
        assert!(matches!(result.action, SourceAction::None));
        assert_eq!(state.seen_sources.version(SourceDomain::Profiles), Some(4));
        assert!(!state.source_dirty);
    }
    #[test]
    fn missing_authority_or_full_queue_replans_without_consuming_a_proposal() {
        for facts in [
            SourceDispatchFacts::default(),
            SourceDispatchFacts {
                queue_full: true,
                authority_available: true,
                ..Default::default()
            },
        ] {
            let mut state = RuntimeReconcilerState::default();
            let result = state.dispatch_checked_source(
                SourceDomain::Clash,
                chimera_state_engine::Version::new(1),
                None,
                facts,
            );
            assert!(matches!(result.action, SourceAction::MarkDirty));
            assert!(state.source_dirty);
            let result = state.dispatch_checked_source(
                SourceDomain::Clash,
                chimera_state_engine::Version::new(1),
                None,
                facts,
            );
            assert!(matches!(result.action, SourceAction::None));
        }
    }
}
