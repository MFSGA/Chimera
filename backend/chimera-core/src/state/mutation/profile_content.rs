//! Keeps build inputs consistent across managed profile file and document writes.

use std::sync::Arc;

use crate::state::{StateSnapshot, VersionedState};
use chimera_config::profile::Profiles;

/// Why managed profile content cannot be paired with the cached catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, snafu::Snafu)]
pub enum ProfileRecoveryRequired {
    #[snafu(display("profile materialization journal recovery is pending"))]
    Journal,
    #[snafu(display("restart the application to reload the profile catalog"))]
    Catalog,
}

/// Held by the Profiles owner through catalog publication or compensation.
/// The owner records unresolved recovery before releasing the exclusive guard,
/// so readers cannot pair promoted files with a stale catalog. Readers and
/// writers fail promptly while fenced so the owner can process journal replay.
#[derive(Clone, Default)]
pub struct ProfileContentLock(Arc<tokio::sync::RwLock<Option<ProfileRecoveryRequired>>>);

impl ProfileContentLock {
    pub async fn write(
        &self,
    ) -> tokio::sync::OwnedRwLockWriteGuard<Option<ProfileRecoveryRequired>> {
        self.0.clone().write_owned().await
    }

    pub(crate) async fn ensure_available(&self) -> Result<(), ProfileRecoveryRequired> {
        self.0.read().await.map_or(Ok(()), Err)
    }
}

/// The only way to read managed profile files together with the document they
/// belong to. A reader that loads the document and the files separately can
/// pair a promoted file with the document that preceded it, or read content a
/// failed write is about to compensate.
#[derive(Clone)]
pub struct ProfileContentReader {
    pub(crate) script_storage_revision:
        crate::client::reconciler::preparation::ScriptStorageRevisionReader,
    committed: StateSnapshot<Profiles>,
    lock: ProfileContentLock,
}

impl ProfileContentReader {
    pub fn new(committed: StateSnapshot<Profiles>, lock: ProfileContentLock) -> Self {
        Self {
            committed,
            lock,
            script_storage_revision: Default::default(),
        }
    }
    pub fn with_script_storage_revision(
        mut self,
        reader: crate::client::reconciler::preparation::ScriptStorageRevisionReader,
    ) -> Self {
        self.script_storage_revision = reader;
        self
    }

    /// Runs `read` on the committed document. No profile write replaces a file
    /// or publishes a document until the returned future completes, so `read`
    /// must stay local: it holds every profile write back.
    pub(crate) async fn committed<T, Fut>(
        &self,
        read: impl FnOnce(Arc<VersionedState<Profiles>>) -> Fut,
    ) -> Result<T, ProfileRecoveryRequired>
    where
        Fut: Future<Output = T>,
    {
        self.candidate(async { read(self.committed.load()).await })
            .await
    }

    /// Reads the files a candidate document refers to, under the same guarantee.
    /// The caller brings the candidate; the committed document is not involved.
    pub(crate) async fn candidate<T>(
        &self,
        read: impl Future<Output = T>,
    ) -> Result<T, ProfileRecoveryRequired> {
        let guard = self.lock.0.read().await;
        if let Some(error) = *guard {
            return Err(error);
        }
        Ok(read.await)
    }

    pub(crate) fn committed_version(&self) -> crate::state::Version {
        self.committed.load().version
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::PersistentStateManagerSetup;

    #[tokio::test]
    async fn committed_read_pins_snapshot_and_blocks_a_concurrent_file_writer() {
        let dir = tempfile::tempdir().unwrap();
        let file = camino::Utf8PathBuf::from_path_buf(dir.path().join("profiles.yaml")).unwrap();
        let manager = PersistentStateManagerSetup::<Profiles>::builder()
            .config_path(file)
            .assemble()
            .from_state(Profiles::default())
            .await
            .unwrap();
        let lock = ProfileContentLock::default();
        let reader = ProfileContentReader::new(manager.snapshot_handle(), lock.clone());
        let (entered, read_entered) = tokio::sync::oneshot::channel();
        let (resume, resume_read) = tokio::sync::oneshot::channel();
        let reader_task = tokio::spawn(async move {
            reader
                .committed(|snapshot| async move {
                    entered.send(()).unwrap();
                    resume_read.await.unwrap();
                    snapshot.version
                })
                .await
        });
        read_entered.await.unwrap();
        let mut write = Box::pin(lock.write());
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(30), &mut write)
                .await
                .is_err()
        );
        resume.send(()).unwrap();
        assert_eq!(
            reader_task.await.unwrap().unwrap(),
            crate::state::Version::new(0)
        );
        let _guard = tokio::time::timeout(std::time::Duration::from_secs(1), write)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn promoted_file_cannot_be_read_with_its_pre_commit_document() {
        let dir = tempfile::tempdir().unwrap();
        let config = camino::Utf8PathBuf::from_path_buf(dir.path().join("profiles.yaml")).unwrap();
        let managed = dir.path().join("active.yaml");
        tokio::fs::write(&managed, b"before").await.unwrap();
        let mut manager = PersistentStateManagerSetup::<Profiles>::builder()
            .config_path(config)
            .assemble()
            .from_state(Profiles::default())
            .await
            .unwrap();
        let lock = ProfileContentLock::default();
        let reader = ProfileContentReader::new(manager.snapshot_handle(), lock.clone());
        let (promoted, promoted_rx) = tokio::sync::oneshot::channel();
        let (publish, publish_rx) = tokio::sync::oneshot::channel();
        let file_for_writer = managed.clone();
        let writer = tokio::spawn(async move {
            let guard = lock.write().await;
            tokio::fs::write(&file_for_writer, b"after").await.unwrap();
            promoted.send(()).unwrap();
            publish_rx.await.unwrap();
            manager.upsert(Profiles::default()).await.unwrap();
            drop(guard);
        });
        promoted_rx.await.unwrap();
        let mut read = Box::pin(reader.committed(|snapshot| async move {
            let bytes = tokio::fs::read(&managed).await.unwrap();
            (snapshot.version, bytes)
        }));
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(30), &mut read)
                .await
                .is_err()
        );
        publish.send(()).unwrap();
        let (version, bytes) = read.await.unwrap();
        assert_eq!(version, crate::state::Version::new(1));
        assert_eq!(bytes, b"after");
        writer.await.unwrap();
    }

    #[tokio::test]
    async fn recovery_blocks_both_reads_before_polling_content() {
        let lock = ProfileContentLock::default();
        let reader = ProfileContentReader::new(
            PersistentStateManagerSetup::<Profiles>::builder()
                .config_path(camino::Utf8PathBuf::from("unused.yaml"))
                .assemble()
                .from_state(Profiles::default())
                .await
                .unwrap()
                .snapshot_handle(),
            lock.clone(),
        );
        use super::ProfileRecoveryRequired::{Catalog, Journal};
        for reason in [Journal, Catalog] {
            *lock.write().await = Some(reason);
            assert_eq!(lock.ensure_available().await, Err(reason));
            assert_eq!(
                reader
                    .candidate::<()>(async { panic!("read during recovery") })
                    .await,
                Err(reason)
            );
            assert_eq!(
                reader
                    .committed::<(), _>(|_| async { panic!("read during recovery") })
                    .await,
                Err(reason)
            );
        }
        *lock.write().await = None;
        assert_eq!(reader.candidate(async { 42 }).await, Ok(42));
    }

    #[tokio::test]
    async fn candidate_read_cannot_observe_a_file_during_promotion() {
        let lock = ProfileContentLock::default();
        let guard = lock.write().await;
        let reader = ProfileContentReader::new(
            PersistentStateManagerSetup::<Profiles>::builder()
                .config_path(camino::Utf8PathBuf::from("unused.yaml"))
                .assemble()
                .from_state(Profiles::default())
                .await
                .unwrap()
                .snapshot_handle(),
            lock,
        );
        let mut read = Box::pin(reader.candidate(async { 42 }));
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(30), &mut read)
                .await
                .is_err()
        );
        drop(guard);
        assert_eq!(read.await.unwrap(), 42);
    }
}
