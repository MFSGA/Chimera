//! Receipts for background profile sources (T10 §3). Tauri-free.
//!
//! ProfilesActor keeps the latest result per profile and publishes the whole
//! set through the injected watch sender; readers never reach actor state.

use crate::client::configuration::{SourceOrigin, SourceOutcome, SourceStatus};
use chimera_config::profile::{ProfileId, Profiles};
use indexmap::IndexMap;
use tokio::sync::watch;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourcesSnapshot {
    pub event_seq: u64,
    pub entries: Vec<SourceStatus>,
}

/// The actor-owned ledger behind [`SourcesSnapshot`]. It only holds entries
/// for profiles that exist, so a deleted profile leaves no row behind.
pub(super) struct SourceLedger {
    entries: IndexMap<ProfileId, SourceStatus>,
    event_seq: u64,
    publish: watch::Sender<SourcesSnapshot>,
}

impl SourceLedger {
    pub(super) fn new(publish: watch::Sender<SourcesSnapshot>) -> Self {
        Self {
            entries: IndexMap::new(),
            event_seq: 0,
            publish,
        }
    }

    pub(super) fn record(
        &mut self,
        profiles: &Profiles,
        profile: &ProfileId,
        origin: SourceOrigin,
        outcome: SourceOutcome,
    ) {
        let Some(item) = profiles.items.get(profile) else {
            return;
        };
        self.entries.insert(
            profile.clone(),
            SourceStatus {
                profile: profile.clone(),
                name: item.metadata.name.clone(),
                origin,
                health: outcome.health(),
                outcome,
                at: (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64,
            },
        );
        self.publish();
    }

    /// Clear a deferred receipt only after a clean reconciliation.
    pub(super) fn complete_deferred(&mut self) {
        let mut changed = false;
        for status in self.entries.values_mut() {
            if let SourceOutcome::Committed { deferred, .. } = &mut status.outcome
                && deferred.take().is_some()
            {
                status.health = status.outcome.health();
                changed = true;
            }
        }
        if changed {
            self.publish();
        }
    }

    pub(super) fn reconcile(&mut self, profiles: &Profiles) {
        let mut changed = false;
        self.entries
            .retain(|uid, status| match profiles.items.get(uid) {
                None => {
                    changed = true;
                    false
                }
                Some(item) => {
                    if status.name != item.metadata.name {
                        status.name = item.metadata.name.clone();
                        changed = true;
                    }
                    true
                }
            });
        if changed {
            self.publish();
        }
    }

    fn publish(&mut self) {
        self.event_seq += 1;
        self.publish.send_replace(SourcesSnapshot {
            event_seq: self.event_seq,
            entries: self.entries.values().cloned().collect(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::convergence::ConvergenceHealth;
    use chimera_profile_transform::test_support::file_config;

    fn profiles(uids: &[&str]) -> Profiles {
        let mut profiles = Profiles::default();
        for uid in uids {
            profiles.append_item(file_config(uid, &format!("{uid}.yaml"), &[]));
        }
        profiles
    }

    fn failed() -> SourceOutcome {
        SourceOutcome::Failed {
            candidate_snapshot_id: None,
            message: "download failed".into(),
        }
    }

    // A clean reconciliation clears the pending file without losing the
    // original commit. Repeating it must not generate a new status event.
    #[test]
    fn clean_pass_completes_only_deferred_sources_once() {
        let (tx, rx) = watch::channel(SourcesSnapshot::default());
        let mut ledger = SourceLedger::new(tx);
        let profiles = profiles(&["r1", "r2"]);
        ledger.record(
            &profiles,
            &ProfileId("r1".into()),
            SourceOrigin::ScheduledRefresh,
            SourceOutcome::Committed {
                operation_id: Some("op".into()),
                deferred: Some(chimera_runtime_values::configuration::DeferredCompletion {
                    message: "pending".into(),
                    candidate_snapshot_id: None,
                }),
            },
        );
        ledger.record(
            &profiles,
            &ProfileId("r2".into()),
            SourceOrigin::ScheduledRefresh,
            failed(),
        );
        let before = rx.borrow().clone();
        assert_eq!(before.entries[0].health, ConvergenceHealth::RetryScheduled);
        ledger.complete_deferred();
        ledger.complete_deferred();
        let after = rx.borrow();
        assert_eq!(after.event_seq, before.event_seq + 1);
        assert_eq!(after.entries[0].health, ConvergenceHealth::Healthy);
        assert!(
            matches!(&after.entries[0].outcome,SourceOutcome::Committed{operation_id:Some(id),deferred:None} if id=="op")
        );
        assert_eq!(after.entries[1], before.entries[1]);
    }

    #[test]
    fn health_marks_failed_and_rejected_as_blocked() {
        assert_eq!(
            SourceOutcome::Committed {
                deferred: None,
                operation_id: None
            }
            .health(),
            ConvergenceHealth::Healthy
        );
        assert_eq!(
            SourceOutcome::Superseded {
                reason: "changed".into()
            }
            .health(),
            ConvergenceHealth::Healthy
        );
        assert_eq!(failed().health(), ConvergenceHealth::Blocked);
        assert_eq!(
            SourceOutcome::Rejected {
                candidate_snapshot_id: None,
                code: SourceOutcome::SUBSCRIPTION_REJECTED.into(),
                message: "refused".into()
            }
            .health(),
            ConvergenceHealth::Blocked
        );
    }

    #[test]
    fn ledger_keeps_the_latest_result_per_profile_and_advances_its_sequence() {
        let (tx, rx) = watch::channel(SourcesSnapshot::default());
        let mut ledger = SourceLedger::new(tx);
        let profiles = profiles(&["r1", "r2"]);
        let r1 = ProfileId("r1".into());

        ledger.record(&profiles, &r1, SourceOrigin::ScheduledRefresh, failed());
        ledger.record(
            &profiles,
            &ProfileId("r2".into()),
            SourceOrigin::ManualRefresh,
            failed(),
        );
        ledger.record(
            &profiles,
            &r1,
            SourceOrigin::ManualRefresh,
            SourceOutcome::Committed {
                deferred: None,
                operation_id: Some("op".into()),
            },
        );

        let snapshot = rx.borrow().clone();
        assert_eq!(snapshot.event_seq, 3);
        assert_eq!(snapshot.entries.len(), 2);
        assert_eq!(snapshot.entries[0].profile, r1);
        assert_eq!(snapshot.entries[0].origin, SourceOrigin::ManualRefresh);
        assert_eq!(snapshot.entries[0].health, ConvergenceHealth::Healthy);
        assert_eq!(snapshot.entries[0].name, "r1");
    }

    #[test]
    fn ledger_ignores_unknown_profiles_and_prunes_deleted_ones() {
        let (tx, rx) = watch::channel(SourcesSnapshot::default());
        let mut ledger = SourceLedger::new(tx);
        let before = profiles(&["r1", "r2"]);

        ledger.record(
            &before,
            &ProfileId("ghost".into()),
            SourceOrigin::ExternalFile,
            failed(),
        );
        assert_eq!(rx.borrow().event_seq, 0, "a missing profile gets no row");

        ledger.record(
            &before,
            &ProfileId("r1".into()),
            SourceOrigin::ScheduledRefresh,
            failed(),
        );
        ledger.record(
            &before,
            &ProfileId("r2".into()),
            SourceOrigin::ScheduledRefresh,
            failed(),
        );
        ledger.reconcile(&before);
        assert_eq!(
            rx.borrow().event_seq,
            2,
            "an unchanged set is not republished"
        );

        let mut after = profiles(&["r2", "cfg"]);
        after
            .items
            .get_mut(&ProfileId("r2".into()))
            .unwrap()
            .metadata
            .name = "Renamed".into();
        ledger.reconcile(&after);
        let snapshot = rx.borrow().clone();
        assert_eq!(snapshot.event_seq, 3);
        assert_eq!(snapshot.entries.len(), 1);
        assert_eq!(snapshot.entries[0].profile, ProfileId("r2".into()));
        assert_eq!(snapshot.entries[0].name, "Renamed");
    }
}
