//! Resolved storage locations, disk usage and backup catalog.
use camino::Utf8PathBuf;
use chimera_config::application::ClashCore;
use chimera_migration::backup::{BackupError, BackupName, BackupStore, ListedBackup};
use chimera_paths::usage::{self, MeasureError, StorageUsage};
use enumflags2::BitFlags;
use std::path::PathBuf;
use tokio::sync::watch;

use super::ChimeraClient;

/// The directories the storage page lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageLocations {
    pub config: Utf8PathBuf,
    pub data: Utf8PathBuf,
    pub logs: Utf8PathBuf,
    pub backups: Utf8PathBuf,
    /// The directory of the executable and its bundled cores; `None` when it is unknown.
    pub install: Option<Utf8PathBuf>,
}

impl ChimeraClient {
    /// The resolved directories; nothing is read from disk.
    pub fn storage_locations(&self) -> StorageLocations {
        let paths = &self.inner.paths;
        StorageLocations {
            config: paths.app_config_dir().to_owned(),
            data: paths.app_data_dir().to_owned(),
            logs: paths.app_logs_dir(),
            backups: paths.backups_dir(),
            install: paths.app_install_dir().ok().map(ToOwned::to_owned),
        }
    }

    /// Measures the config and data roots and waits for the whole walk, which reads
    /// metadata only; core executables in the data root count as binaries.
    ///
    /// `progress` receives the running totals while the walk goes on, as
    /// [`usage::measure`] describes, and the returned value last. It is dropped when the
    /// measurement ends, so a receiver's `changed()` then fails.
    pub async fn measure_storage_usage(
        &self,
        progress: watch::Sender<StorageUsage>,
    ) -> Result<StorageUsage, MeasureError> {
        let paths = self.inner.paths.clone();
        chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || {
                let binary_names: Vec<&str> = BitFlags::<ClashCore>::all()
                    .iter()
                    .map(|core| core.binary_name())
                    .collect();
                usage::measure(&paths, &binary_names, &progress)
            })
            .await,
        )
    }

    /// The backups, newest first.
    pub async fn list_config_backups(&self) -> Result<Vec<ListedBackup>, BackupError> {
        let backups = self.backup_store();
        chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || backups.list()).await,
        )
    }

    /// Deletes one backup directory.
    pub async fn delete_config_backup(&self, name: BackupName) -> Result<(), BackupError> {
        let backups = self.backup_store();
        chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || backups.delete(&name)).await,
        )
    }

    /// The path of an existing backup directory, for a frontend to open.
    pub fn config_backup_path(&self, name: &BackupName) -> Result<PathBuf, BackupError> {
        Ok(self.backup_store().get(name)?.path)
    }

    pub(super) fn backup_store(&self) -> BackupStore {
        BackupStore::new(self.inner.paths.backups_dir().into_std_path_buf())
    }
}
