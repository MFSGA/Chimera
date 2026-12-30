//! Shared backup catalog. The desktop shell still verifies and writes snapshots.
use serde::Serialize;
use std::{
    io,
    path::{Path, PathBuf},
};
mod store;

pub use store::{
    Backup, BackupName, BackupOrigin, BackupParseError, BackupStore, BackupTime, CreatedAtSource,
    ListedBackup,
};
pub const MIGRATION_PREFIX: &str = "migration-";
pub const MANUAL_PREFIX: &str = "manual-";
pub const KEEP_MIGRATION_BACKUPS: usize = 3;
pub const KEEP_MANUAL_BACKUPS: usize = 3;

const MANIFEST_FILE: &str = "manifest.json";
const PARTIAL_SUFFIX: &str = ".partial";
/// Length of the `YYYYMMDDTHHMMSSZ` stamp that follows a backup name's prefix.
const STAMP_LEN: usize = 16;

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("failed to access {}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("not the name of a backup in the backups directory: {name:?}")]
    InvalidName { name: String },
    #[error("not a backup")]
    NotABackup(#[from] BackupParseError),
}
/// What the manifest says made a backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum ManifestKind {
    Manual,
    Migration,
    /// Written by a version that knows a kind this one does not.
    #[serde(other)]
    Unknown,
}
fn io_error(path: &Path) -> impl FnOnce(io::Error) -> BackupError + '_ {
    move |source| BackupError::Io {
        path: path.to_owned(),
        source,
    }
}

fn is_partial(name: &str) -> bool {
    name.starts_with('.') && name.ends_with(PARTIAL_SUFFIX)
}
