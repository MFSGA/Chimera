//! Application paths classified for the rule-provider file boundary.
//! The manifest alone does not enable synchronization or move any files.

/// What an application path is for.
///
/// Exactly one class describes a path. Only [`PathClass::Portable`] entries can
/// sync; the others exist so backup, diagnostics and sync share one answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathClass {
    /// Syncable configuration or user asset.
    Portable,
    /// Configuration or bookkeeping bound to this device.
    Device,
    /// Durable local state: stores, history, the sync baseline and backups.
    State,
    /// Rebuilt from configuration: runtime documents, sockets and the PID.
    Derived,
    /// Regenerable downloads and script runtime directories.
    Cache,
    Logs,
    /// Credentials. Never synced, backed up or archived for diagnostics.
    Secret,
    /// Core binaries, geodata and what ships beside a core.
    Binary,
    /// Inputs that only migrations read.
    Legacy,
}

/// The root a [`PathEntry`] is relative to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Root {
    Config,
    Data,
}

/// Which configuration document a portable projection encodes.
///
/// These are the upstream manifest values. Classification is read-only here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncDocumentKind {
    Application,
    Clash,
    Profiles,
}

/// How an item's portable bytes are produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemCodec {
    /// Portable projection of a configuration document, canonical JSON.
    Document(SyncDocumentKind),
    /// UTF-8 text, LF line endings, no BOM.
    Text,
    /// Opaque bytes.
    Binary,
}

/// How many files a row contributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    /// The entry is one file.
    File,
    /// Every regular file under the directory.
    Tree,
    /// Only the files the caller selects, such as non-remote profile files.
    SelectedTree,
}

/// How a portable row becomes sync items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncRule {
    /// The logical key of a [`Membership::File`] item, or the logical prefix a
    /// tree's files are joined to.
    pub base: &'static str,
    pub codec: ItemCodec,
    pub membership: Membership,
}

/// One row of the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathEntry {
    /// A stable name for tests and diagnostics, such as `application`.
    pub id: &'static str,
    pub class: PathClass,
    pub root: Root,
    /// Forward-slash relative path; an empty string names the root itself.
    pub relative: &'static str,
    /// `Some` exactly when `class == PathClass::Portable`.
    pub sync: Option<SyncRule>,
}

impl PathEntry {
    const fn device(id: &'static str, root: Root, relative: &'static str) -> Self {
        Self {
            id,
            class: PathClass::Device,
            root,
            relative,
            sync: None,
        }
    }

    const fn other(id: &'static str, class: PathClass, root: Root, relative: &'static str) -> Self {
        Self {
            id,
            class,
            root,
            relative,
            sync: None,
        }
    }

    const fn portable(
        id: &'static str,
        root: Root,
        relative: &'static str,
        sync: SyncRule,
    ) -> Self {
        Self {
            id,
            class: PathClass::Portable,
            root,
            relative,
            sync: Some(sync),
        }
    }
}

const fn document(base: &'static str, kind: SyncDocumentKind) -> SyncRule {
    SyncRule {
        base,
        codec: ItemCodec::Document(kind),
        membership: Membership::File,
    }
}

const fn tree(base: &'static str, codec: ItemCodec) -> SyncRule {
    SyncRule {
        base,
        codec,
        membership: Membership::Tree,
    }
}

const fn selected_tree(base: &'static str, codec: ItemCodec) -> SyncRule {
    SyncRule {
        base,
        codec,
        membership: Membership::SelectedTree,
    }
}

/// Every path the application knows, with its class.
///
/// The runtime directory is still the pre-move `<config>/runtime` location;
/// relocating it to `<data>/runtime` is a separate layout migration that does
/// not change its class. Paths discovered by name, such as core binaries and
/// geodata, are [`PathClass::Binary`] by convention rather than by row.
pub const MANIFEST: &[PathEntry] = &[
    PathEntry::portable(
        "application",
        Root::Config,
        "application.yaml",
        document("app/application", SyncDocumentKind::Application),
    ),
    PathEntry::portable(
        "clash",
        Root::Config,
        "clash-config.yaml",
        document("app/clash", SyncDocumentKind::Clash),
    ),
    PathEntry::portable(
        "profiles_catalog",
        Root::Config,
        "profiles.yaml",
        document("app/profiles", SyncDocumentKind::Profiles),
    ),
    PathEntry::portable(
        "profile_files",
        Root::Config,
        "profiles",
        selected_tree("profiles", ItemCodec::Text),
    ),
    PathEntry::other(
        "profile_materialization",
        PathClass::Device,
        Root::Config,
        "profiles/.profile-materialization-v1",
    ),
    PathEntry::portable(
        "icons",
        Root::Config,
        "icons",
        tree("icons", ItemCodec::Binary),
    ),
    PathEntry::device("sync_settings", Root::Config, "local/sync.yaml"),
    // Relocating this under `local/` is a layout migration of its own; the
    // class does not depend on where the file sits.
    PathEntry::device("session_state", Root::Config, "session-state.yaml"),
    PathEntry::device("migration_state", Root::Config, "migration-state.yaml"),
    PathEntry::device(
        "storage_relocation",
        Root::Config,
        "local/storage-relocation.json",
    ),
    PathEntry::device(
        "storage_relocation_cleanup",
        Root::Config,
        "local/storage-relocation-cleanup.json",
    ),
    PathEntry::other("runtime", PathClass::Derived, Root::Config, "runtime"),
    PathEntry::other(
        "legacy_chimera_config",
        PathClass::Legacy,
        Root::Config,
        "chimera-config.yaml",
    ),
    PathEntry::other(
        "legacy_nyanpasu_config",
        PathClass::Legacy,
        Root::Config,
        "nyanpasu-config.yaml",
    ),
    PathEntry::other(
        "legacy_clash_guard_overrides",
        PathClass::Legacy,
        Root::Config,
        "clash-guard-overrides.yaml",
    ),
    PathEntry::other(
        "legacy_typed_clash",
        PathClass::Legacy,
        Root::Config,
        "clash.yaml",
    ),
    PathEntry::other("storage", PathClass::State, Root::Data, "storage.db"),
    PathEntry::other(
        "script_storage",
        PathClass::State,
        Root::Data,
        "script-storage.redb",
    ),
    PathEntry::other("jobs", PathClass::State, Root::Data, "jobs.redb"),
    PathEntry::other("backups", PathClass::State, Root::Data, "backups"),
    PathEntry::other("logs", PathClass::Logs, Root::Data, "logs"),
    PathEntry::other("core_logs", PathClass::Logs, Root::Data, "logs/core"),
    PathEntry::other(
        "migration_log",
        PathClass::Logs,
        Root::Data,
        "migration.log",
    ),
    PathEntry::other("cache", PathClass::Cache, Root::Data, "cache"),
    PathEntry::other("icon_cache", PathClass::Cache, Root::Data, "cache/icons"),
    PathEntry::other(
        "geodata_cache",
        PathClass::Cache,
        Root::Data,
        "cache/geodata",
    ),
    PathEntry::other("pac_script", PathClass::Cache, Root::Data, "cache/pac.js"),
    PathEntry::other("traffic", PathClass::State, Root::Data, "traffic"),
    PathEntry::other("scripts", PathClass::Cache, Root::Data, "scripts"),
    PathEntry::other("cores", PathClass::Binary, Root::Data, "cores"),
    PathEntry::other("clash_pid", PathClass::Derived, Root::Data, "clash.pid"),
    PathEntry::other(
        "remote_access",
        PathClass::Secret,
        Root::Data,
        "remote-access",
    ),
    PathEntry::other(
        "sync_state",
        PathClass::State,
        Root::Data,
        "sync/state.redb",
    ),
    PathEntry::other(
        "sync_credentials",
        PathClass::Secret,
        Root::Data,
        "sync/credentials.json",
    ),
    PathEntry::other("sync_staging", PathClass::Cache, Root::Data, "sync/staging"),
    PathEntry::other(
        "sync_snapshots",
        PathClass::State,
        Root::Data,
        "sync/snapshots",
    ),
];
