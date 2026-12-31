//! Tauri storage wiring and legacy window-event compatibility.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

pub use chimera_core::storage::{
    NYANPASU_TABLE, Storage, StorageInner, StorageItem, StorageOperationError, StorageRevision,
    WebStorage,
};

/// Emitted after the change stream falls behind. Consumers should reread keys.
/// Event name: `storage-resync-event`.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct StorageResyncEvent {}

/// Event emitted to all windows when a storage value changes.
/// Event name: `storage-value-changed-event`
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct StorageValueChangedEvent {
    pub key: String,
    /// The new JSON-encoded value, or `None` if the key was removed.
    pub value: Option<String>,
    pub revision: StorageRevision,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_paths::PathResolver;

    #[test]
    fn startup_storage_uses_the_injected_data_root() {
        let temp = tempfile::tempdir().unwrap();
        let config_dir = temp.path().join("isolated-config");
        let data_dir = temp.path().join("isolated-data");
        std::fs::create_dir_all(&data_dir).unwrap();
        let paths = PathResolver::with_base_dirs(
            config_dir.clone().try_into().unwrap(),
            data_dir.clone().try_into().unwrap(),
        );

        let _storage = Storage::try_new(paths.storage_path().as_std_path())
            .expect("startup storage should use injected paths");

        assert!(paths.storage_path().is_file());
        assert!(!config_dir.exists());
        assert_eq!(std::fs::read_dir(&data_dir).unwrap().count(), 1);
    }

    #[test]
    fn startup_preserves_confirmed_bad_database_before_rebuilding() {
        let temp = tempfile::tempdir().unwrap();
        let data_dir = temp.path().join("isolated-data");
        std::fs::create_dir_all(&data_dir).unwrap();
        let paths = PathResolver::with_base_dirs(
            temp.path().join("isolated-config").try_into().unwrap(),
            data_dir.clone().try_into().unwrap(),
        );
        let storage_path = paths.storage_path();
        let original = b"preserve this file";
        std::fs::write(&storage_path, original).unwrap();

        let storage = Storage::try_new(paths.storage_path().as_std_path())
            .expect("confirmed corrupt storage can be rebuilt");
        assert_eq!(storage.get_item::<u64>("unknown").unwrap().value, None);
        let evidence: Vec<_> = std::fs::read_dir(&data_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|entry| entry.to_string_lossy().contains(".corrupt-"))
            .collect();
        assert_eq!(evidence.len(), 1, "the original must be preserved once");
        assert_eq!(std::fs::read(&evidence[0]).unwrap(), original);
        assert!(storage_path.is_file(), "the replacement must exist");
    }
}
