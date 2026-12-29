//! Changes that no caller waited on — the tray and global
//! shortcuts — that kept a candidate when they failed. Nothing else would
//! report them, so the configuration status shows each origin's latest one
//! for as long as this session holds it. Nothing persists them.
//!
//! The source owners conclude a setting at the version they publish.
//! The desktop checks on the caller side of the source mailbox. Number
//! those actions at dispatch, so an older reply cannot replace a newer
//! failure or reopen a row cleared by a concurrent settings commit.

use chimera_runtime_values::{
    candidate::CandidateSnapshotId,
    configuration::{BackgroundChangeOrigin, RefusedBackgroundChange},
};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::watch;

use crate::state::mutation::ports::OutcomeRecord;

/// Each origin's latest failure that named a candidate.
#[derive(Debug, Clone, Default)]
pub struct RefusedChangesSnapshot {
    pub seq: u64,
    rows: Vec<(Position, RefusedBackgroundChange)>,
    /// The latest commit each origin reported.
    committed: Vec<(BackgroundChangeOrigin, Position)>,
}

impl RefusedChangesSnapshot {
    pub fn entries(&self) -> impl Iterator<Item = &RefusedBackgroundChange> {
        self.rows.iter().map(|(_, change)| change)
    }
}

/// Where an owner decided an outcome: a commit at the version it published,
/// then the failures at that version, in the order the owner numbered them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Position {
    version: u64,
    refusal: Option<u64>,
}

/// The status's record of refused background changes. Its value is
/// replaced whole under the channel's lock, so owners reporting at once
/// cannot interleave an update.
pub(crate) struct RefusedChanges(watch::Sender<RefusedChangesSnapshot>, AtomicU64);

impl RefusedChanges {
    pub(crate) fn new() -> Self {
        Self(
            watch::Sender::new(RefusedChangesSnapshot::default()),
            AtomicU64::new(0),
        )
    }

    pub(crate) fn next_refusal(&self) -> u64 {
        self.1.fetch_add(1, Ordering::Relaxed)
    }

    pub(crate) fn snapshot(&self) -> RefusedChangesSnapshot {
        self.0.borrow().clone()
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<RefusedChangesSnapshot> {
        self.0.subscribe()
    }
}

impl OutcomeRecord for RefusedChanges {
    fn committed(&self, origins: &[BackgroundChangeOrigin], version: u64) {
        let commit = Position {
            version,
            refusal: None,
        };
        self.0.send_if_modified(|snapshot| {
            for origin in origins {
                match snapshot
                    .committed
                    .iter_mut()
                    .find(|(kept, _)| kept == origin)
                {
                    Some((_, latest)) => *latest = (*latest).max(commit),
                    None => snapshot.committed.push((*origin, commit)),
                }
            }
            let before = snapshot.rows.len();
            snapshot
                .rows
                .retain(|(at, change)| !origins.contains(&change.origin) || *at > commit);
            let cleared = snapshot.rows.len() != before;
            if cleared {
                snapshot.seq += 1;
            }
            cleared
        });
    }

    fn refused(
        &self,
        origin: BackgroundChangeOrigin,
        version: u64,
        refusal: u64,
        message: String,
        candidate: CandidateSnapshotId,
    ) {
        let at = Position {
            version,
            refusal: Some(refusal),
        };
        self.0.send_if_modified(|snapshot| {
            if snapshot
                .committed
                .iter()
                .any(|(kept, committed)| *kept == origin && *committed > at)
            {
                return false;
            }
            let row = snapshot
                .rows
                .iter()
                .position(|(_, change)| change.origin == origin);
            let entry = (
                at,
                RefusedBackgroundChange {
                    origin,
                    message,
                    candidate_snapshot_id: Some(candidate),
                },
            );
            match row {
                Some(row) if snapshot.rows[row].0 > at => return false,
                Some(row) => snapshot.rows[row] = entry,
                None => snapshot.rows.push(entry),
            }
            snapshot.seq += 1;
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_refusal_cannot_replace_a_newer_result_or_reopen_a_committed_origin() {
        use BackgroundChangeOrigin::{ActionClashMode as Mode, ActionTunMode as Tun};
        let record = RefusedChanges::new();
        let fail = |origin, version, order, ch: &str| {
            record.refused(
                origin,
                version,
                order,
                format!("failed {ch}"),
                CandidateSnapshotId::parse(ch.repeat(21)).unwrap(),
            );
        };
        let early = record.next_refusal();
        let late = record.next_refusal();
        fail(Mode, 2, late, "a");
        fail(Mode, 2, early, "b");
        fail(Tun, 2, early, "c");
        assert_eq!(record.snapshot().seq, 2);
        assert_eq!(
            record.snapshot().entries().next().unwrap().message,
            "failed a"
        );
        record.committed(&[Mode], 3);
        fail(Mode, 2, record.next_refusal(), "d");
        let snapshot = record.snapshot();
        assert_eq!(snapshot.seq, 3);
        assert_eq!(
            snapshot.entries().map(|row| row.origin).collect::<Vec<_>>(),
            [Tun]
        );
        // A check begun after the commit, even at the same version, is new.
        fail(Mode, 3, record.next_refusal(), "e");
        assert_eq!(record.snapshot().entries().count(), 2);
        record.committed(&[Mode, Tun], 4);
        assert!(record.snapshot().entries().next().is_none());
    }
}
