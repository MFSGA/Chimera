//! Per-uid background refresh/watch services owned by ProfilesActor.

use std::{collections::HashMap, path::PathBuf};

use super::actor::ProfilesActorMessage;
use anyhow::Context as _;
use chimera_config::profile::{
    ExternalMode, ExternalProfilePath, LocalBinding, ProfileId, ProfileSource, Profiles,
};
use notify_debouncer_full::{
    DebounceEventResult, DebouncedEvent, Debouncer, RecommendedCache, new_debouncer,
    notify::{RecommendedWatcher, RecursiveMode},
};
use ractor::ActorRef;

struct WatchEntry {
    watch_path: PathBuf,
    _debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
}

#[derive(Default)]
pub(super) struct ExternalWatchers {
    entries: HashMap<ProfileId, WatchEntry>,
}

impl ExternalWatchers {
    pub(super) fn reconcile(
        &mut self,
        profiles: &Profiles,
        actor: &ActorRef<ProfilesActorMessage>,
    ) {
        let desired: HashMap<ProfileId, PathBuf> = profiles
            .items
            .iter()
            .filter_map(|(uid, item)| match item.definition.source() {
                Some(ProfileSource::Local {
                    binding: LocalBinding::External { target, mode, .. },
                }) => Some((uid.clone(), watch_path(target, *mode))),
                _ => None,
            })
            .collect();

        let stale: Vec<ProfileId> = self
            .entries
            .iter()
            .filter(|(uid, entry)| desired.get(*uid) != Some(&entry.watch_path))
            .map(|(uid, _)| uid.clone())
            .collect();
        for uid in stale {
            self.entries.remove(&uid);
        }

        for (uid, watch_path) in desired {
            if self.entries.contains_key(&uid) {
                continue;
            }

            let actor = actor.clone();
            let event_uid = uid.clone();
            let mut debouncer = match new_debouncer(
                std::time::Duration::from_millis(500),
                None,
                move |events: DebounceEventResult| match events {
                    Ok(events) => {
                        if external_target_changed(&events) {
                            let _ = actor.cast(ProfilesActorMessage::ExternalFileChanged {
                                uid: event_uid.clone(),
                            });
                        }
                    }
                    Err(errors) => {
                        tracing::warn!(?errors, "failed to debounce external profile event");
                    }
                },
            ) {
                Ok(debouncer) => debouncer,
                Err(error) => {
                    tracing::warn!(
                        uid = %uid,
                        path = %watch_path.display(),
                        error = %error,
                        "failed to create external profile watcher"
                    );
                    continue;
                }
            };

            if let Err(error) = debouncer
                .watch(&watch_path, RecursiveMode::NonRecursive)
                .with_context(|| format!("watch external profile {}", watch_path.display()))
            {
                tracing::warn!(
                    uid = %uid,
                    path = %watch_path.display(),
                    error = %error,
                    "failed to watch external profile target"
                );
                continue;
            }

            self.entries.insert(
                uid,
                WatchEntry {
                    watch_path,
                    _debouncer: debouncer,
                },
            );
        }
    }

    pub(super) fn shutdown(&mut self) {
        self.entries.clear();
    }
}

fn external_target_changed(events: &[DebouncedEvent]) -> bool {
    use notify_debouncer_full::notify::event::{AccessKind, AccessMode, EventKind};

    // inotify also reports our own opens while comparing or syncing a mirror.
    events.iter().any(|event| {
        event.need_rescan()
            || !matches!(
                event.kind,
                EventKind::Access(
                    AccessKind::Open(_)
                        | AccessKind::Read
                        | AccessKind::Close(AccessMode::Read | AccessMode::Execute)
                )
            )
    })
}

fn watch_path(target: &ExternalProfilePath, mode: ExternalMode) -> PathBuf {
    match mode {
        ExternalMode::Symlink => std::fs::canonicalize(target.as_path())
            .unwrap_or_else(|_| target.as_path().to_path_buf()),
        ExternalMode::Mirror => target.as_path().to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use notify_debouncer_full::notify::{
        Event, EventKind,
        event::{AccessKind, AccessMode, CreateKind, Flag, ModifyKind, RemoveKind},
    };

    fn notification(kind: EventKind) -> DebouncedEvent {
        DebouncedEvent::new(
            Event::new(kind).add_path("external.yaml".into()),
            std::time::Instant::now(),
        )
    }

    #[test]
    fn external_reads_do_not_retrigger_the_mirror_transaction() {
        let open = notification(EventKind::Access(AccessKind::Open(AccessMode::Any)));
        assert!(!external_target_changed(&[]));
        assert!(!external_target_changed(std::slice::from_ref(&open)));
        assert!(!external_target_changed(&[
            open,
            notification(EventKind::Access(AccessKind::Read)),
            notification(EventKind::Access(AccessKind::Close(AccessMode::Read))),
        ]));
    }

    #[test]
    fn external_writes_and_rescans_survive_a_mixed_batch() {
        let open = notification(EventKind::Access(AccessKind::Open(AccessMode::Any)));
        for kind in [
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
            EventKind::Modify(ModifyKind::Any),
            EventKind::Create(CreateKind::File),
            EventKind::Remove(RemoveKind::File),
            EventKind::Any,
        ] {
            assert!(
                external_target_changed(&[open.clone(), notification(kind)]),
                "{kind:?}"
            );
        }
        let mut rescan = open;
        rescan.event.attrs.set_flag(Flag::Rescan);
        assert!(external_target_changed(&[rescan]));
    }

    #[test]
    fn mirror_watch_path_preserves_the_configured_target_path() {
        let directory = tempfile::tempdir().unwrap();
        let parent = directory.path().join("profiles");
        std::fs::create_dir(&parent).unwrap();
        let target_path = directory
            .path()
            .join("profiles")
            .join("..")
            .join("profiles")
            .join("external.yaml");
        std::fs::write(&target_path, "proxies: []\n").unwrap();
        let target = ExternalProfilePath::new(target_path.to_string_lossy().into_owned()).unwrap();
        let canonical_path = std::fs::canonicalize(target.as_path()).unwrap();
        let configured_path = target.as_path().to_path_buf();

        assert_ne!(configured_path, canonical_path);
        assert_eq!(watch_path(&target, ExternalMode::Mirror), configured_path);
    }
}
