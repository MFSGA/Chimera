//! The storage page's operations: where the application keeps its files, how much
//! space they take, the configuration backups, and moving the directories elsewhere.
//!
//! Stateless filesystem reads (and deleting a backup) over the injected
//! [`PathResolver`](chimera_paths::PathResolver); blocking work runs on
//! `spawn_blocking`, like desktop backup creation. A relocation is only
//! checked and scheduled here. Chimera has not yet connected the startup worker that
//! must consume the intent before opening any store.

use std::path::PathBuf;

use camino::Utf8PathBuf;
use chimera_config::application::ClashCore;
use chimera_ipc::types::ServiceStatus;
use chimera_migration::{
    backup::{BackupError, BackupName, BackupStore, ListedBackup},
    relocation::{
        self, CleanupOutcome, IntentError, IntentState, LedgerError, Probes, RelocationBlocker,
        RelocationCheck, RelocationFailure, RelocationRequest, RootBytes, Target,
    },
};
use chimera_paths::{
    DirSource, PathResolver, Root, ShadowedSource,
    usage::{self, MeasureError, StorageUsage},
};
use enumflags2::BitFlags;
use snafu::Snafu;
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

/// Where one directory is and whether the user can move it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirLocation {
    pub path: Utf8PathBuf,
    pub source: DirSource,
    pub default: Utf8PathBuf,
    /// The portable layout and environment variables fix a directory.
    pub changeable: bool,
    /// Lower sources that name another directory and are ignored.
    pub shadowed: Vec<ShadowedSource>,
}

/// The storage page's view of the directory locations and of past relocations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageRelocation {
    pub config: DirLocation,
    pub data: DirLocation,
    /// A relocation is scheduled for the next launch.
    pub scheduled: bool,
    /// The last relocation failed and the user has not dismissed it.
    pub last_failure: Option<RelocationFailure>,
    /// Originals a relocation could not delete.
    pub leftovers: Vec<Utf8PathBuf>,
}

/// A notice on the storage page the user can dismiss.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageNotice {
    /// The last relocation failed.
    RelocationFailed,
    /// Originals that could not be deleted; they stay on disk.
    CleanupLeftovers,
}

#[derive(Debug, Snafu)]
pub enum RelocationError {
    #[snafu(display("service status unavailable for storage relocation"))]
    ServiceUnavailable,
    #[snafu(context(false), display("failed to access the relocation intent"))]
    Intent { source: IntentError },
    #[snafu(
        context(false),
        display("failed to access the relocation cleanup ledger")
    )]
    Ledger { source: LedgerError },
    #[snafu(context(false), display("failed to measure the directories"))]
    Measure { source: MeasureError },
    /// The request is not allowed; the check says why.
    #[snafu(display("the storage relocation is not allowed"))]
    Blocked { check: Box<RelocationCheck> },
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

    /// Where both directories are, how they were chosen, and what past relocations left.
    pub async fn storage_relocation(&self) -> Result<StorageRelocation, RelocationError> {
        let paths = self.inner.paths.clone();
        chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || {
                let intent = relocation::read_intent(paths.app_config_dir())?;
                let ledger = relocation::read_ledger(paths.app_config_dir())?;
                Ok(StorageRelocation {
                    config: dir_location(&paths, Root::Config),
                    data: dir_location(&paths, Root::Data),
                    scheduled: intent
                        .as_ref()
                        .is_some_and(|intent| !matches!(intent.state, IntentState::Failed { .. })),
                    last_failure: intent.and_then(|intent| match intent.state {
                        IntentState::Failed { failure } => Some(failure),
                        _ => None,
                    }),
                    leftovers: ledger.map(|ledger| ledger.leftovers()).unwrap_or_default(),
                })
            })
            .await,
        )
    }

    /// Checks a request: each target, the space on each volume, and that no system
    /// service runs the core with the current directories.
    pub async fn check_storage_relocation(
        &self,
        request: RelocationRequest,
    ) -> Result<RelocationCheck, RelocationError> {
        let paths = self.inner.paths.clone();
        let observed = self.service_status();
        if observed.status == ServiceStatus::NotInstalled
            && observed.phase != chimera_runtime_values::core_status::ServicePhase::NotInstalled
        {
            return Err(RelocationError::ServiceUnavailable);
        }
        let service = observed.status;
        chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || {
                let mut check = check_relocation(&paths, &request)?;
                block_for_service(&mut check, &service);
                Ok(check)
            })
            .await,
        )
    }

    /// Checks the request again and writes the intent for a startup worker. Restarting
    /// the current desktop build alone does not execute the move.
    ///
    /// # Errors
    /// [`RelocationError::Blocked`] with the check when anything blocks the request.
    pub async fn schedule_storage_relocation(
        &self,
        request: RelocationRequest,
    ) -> Result<(), RelocationError> {
        let check = self.check_storage_relocation(request).await?;
        let Some(moves) = check.moves() else {
            return Err(RelocationError::Blocked {
                check: Box::new(check),
            });
        };
        let paths = self.inner.paths.clone();
        chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || relocation::schedule(&paths, moves)).await,
        )?;
        Ok(())
    }

    /// Tries again to delete the originals a relocation left.
    pub async fn retry_storage_cleanup(&self) -> Result<CleanupOutcome, RelocationError> {
        let paths = self.inner.paths.clone();
        Ok(chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || relocation::retry_cleanup(&paths)).await,
        )?)
    }

    /// Hides a notice. Dismissing leftovers forgets them; the files stay on disk.
    pub async fn dismiss_storage_notice(
        &self,
        notice: StorageNotice,
    ) -> Result<(), RelocationError> {
        let paths = self.inner.paths.clone();
        chimera_owner_support::blocking::join(
            tokio::task::spawn_blocking(move || -> Result<(), RelocationError> {
                match notice {
                    StorageNotice::RelocationFailed => relocation::dismiss(&paths)?,
                    StorageNotice::CleanupLeftovers => relocation::dismiss_cleanup(&paths)?,
                }
                Ok(())
            })
            .await,
        )
    }

    pub(super) fn backup_store(&self) -> BackupStore {
        BackupStore::new(self.inner.paths.backups_dir().into_std_path_buf())
    }
}

fn dir_location(paths: &PathResolver, root: Root) -> DirLocation {
    let location = paths.location(root);
    DirLocation {
        path: location.path.clone(),
        source: location.source.clone(),
        default: location.default.clone(),
        changeable: !matches!(
            location.source,
            DirSource::Portable | DirSource::Environment { .. }
        ),
        shadowed: location.shadowed.clone(),
    }
}

/// An installed service keeps running the core with the directories it was installed with,
/// and tells whose it is by the config dir only; every form waits until it is uninstalled.
fn block_for_service(check: &mut RelocationCheck, service: &ServiceStatus) {
    if *service != ServiceStatus::NotInstalled {
        check.blockers.push(RelocationBlocker::ServiceInstalled);
    }
}

/// Probes the targets and weighs them against what each root holds now.
fn check_relocation(
    paths: &PathResolver,
    request: &RelocationRequest,
) -> Result<RelocationCheck, MeasureError> {
    let probe = |root: Root| {
        request.target(root).map(|target| {
            let path = match target {
                Target::Folder(path) => path.clone(),
                Target::Default => paths.location(root).default.clone(),
            };
            relocation::probe_target(&path)
        })
    };
    let probes = Probes {
        config: probe(Root::Config),
        data: probe(Root::Data),
    };
    // The roots are measured as the storage page measures them; a root nested in the
    // other counts in both, which can only make the space check stricter.
    let (progress, _) = watch::channel(StorageUsage::default());
    let usage = usage::measure(paths, &[], &progress)?;
    let bytes_of = |root: Root| {
        usage
            .roots
            .iter()
            .find(|usage| usage.root == root)
            .map_or(0, |usage| usage.bytes)
    };
    Ok(relocation::evaluate(
        paths,
        request,
        &probes,
        RootBytes {
            config: bytes_of(Root::Config),
            data: bytes_of(Root::Data),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installed_service_blocks_every_form() {
        for status in [ServiceStatus::Stopped, ServiceStatus::Running] {
            let mut check = RelocationCheck {
                dirs: Vec::new(),
                volumes: Vec::new(),
                blockers: Vec::new(),
            };
            block_for_service(&mut check, &status);
            assert_eq!(check.blockers, vec![RelocationBlocker::ServiceInstalled]);
        }
        let mut check = RelocationCheck {
            dirs: Vec::new(),
            volumes: Vec::new(),
            blockers: Vec::new(),
        };
        block_for_service(&mut check, &ServiceStatus::NotInstalled);
        assert!(check.blockers.is_empty());
    }
}
