//! IO classification for errors hidden by application storage and core-control libraries.

use std::io;

use crate::redb_ext::{RedbFailure, find_failure};
use chimera_utils::io::{IoFailure, classify};

/// Finds IO hidden by libraries whose error implementation does not expose it.
pub fn error_io(error: &(dyn std::error::Error + 'static)) -> Option<IoFailure> {
    if let Some(error) = error.downcast_ref::<io::Error>() {
        return Some(classify(error));
    }
    if let Some(error) = error.downcast_ref::<atomicwrites::Error<io::Error>>() {
        let (atomicwrites::Error::Internal(source) | atomicwrites::Error::User(source)) = error;
        return Some(classify(source));
    }
    match find_failure(error) {
        Some(RedbFailure::AlreadyOpen) => return Some(IoFailure::Transient),
        Some(RedbFailure::Io(failure)) => return Some(failure),
        // A redb data or program failure is not an IO failure.
        Some(_) => return None,
        None => {}
    }
    if let Some(error) = error.downcast_ref::<chimera_core_manager::Error>() {
        match error {
            chimera_core_manager::Error::Io(source)
            | chimera_core_manager::Error::LogSinkIo { source, .. } => {
                return Some(classify(source));
            }
            chimera_core_manager::Error::RuntimeDirectoryOwned(_) => {
                return Some(IoFailure::Transient);
            }
            _ => {}
        }
    }
    error.source().and_then(error_io)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    use atomicwrites::{AtomicFile, OverwriteBehavior};
    use chimera_contracts::profiles::error::ProfileFileError;

    #[test]
    fn core_log_io_errors_keep_the_filesystem_classification() {
        for kind in [
            io::ErrorKind::Interrupted,
            io::ErrorKind::PermissionDenied,
            io::ErrorKind::Other,
        ] {
            let error = chimera_core_manager::Error::LogSinkIo {
                path: "runtime/logs/core-000001.jsonl".into(),
                source: io::Error::from(kind),
            };
            assert_eq!(error_io(&error), Some(classify(&io::Error::from(kind))));
        }
    }

    #[test]
    fn atomic_write_errors_keep_hidden_io_classification() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("profile.yaml");
        std::fs::create_dir(&path).unwrap();
        for behavior in [
            OverwriteBehavior::AllowOverwrite,
            OverwriteBehavior::DisallowOverwrite,
        ] {
            let source = AtomicFile::new(&path, behavior)
                .write(|file| file.write_all(b"profile: true\n"))
                .unwrap_err();
            let (atomicwrites::Error::Internal(io) | atomicwrites::Error::User(io)) = &source;
            let expected = error_io(io);
            let error = ProfileFileError::AtomicWrite {
                path: path.clone().into(),
                source: Box::new(source),
            };
            assert!(expected.is_some());
            assert_eq!(error_io(&error), expected);
        }
    }
}
