//! Structured, source-preserving startup diagnostics.
//!
//! Converts the shared migration child failure diagnostics into Chimera's
//! existing startup report, while retaining platform-owned Core/Jobs, backup
//! and user-config classifications. This module is deliberately read-only:
//! it does not create backups or reset configuration.

use std::{error::Error as StdError, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    core::{
        backup::{BackupError, BackupInfo},
        corrupt,
        migration::MigrationCheckError,
        session_state,
    },
    utils::{path::PathResolver, recovery_io::IoFailure},
};
use chimera_migration::{
    child_result::{Failure as MigrationFailure, FailureStage},
    runner::ExecutionError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FailureKind {
    Directories,
    MigrationFailed,
    NewerVersion,
    UserConfig,
    CoreRuntimeDirectory,
    JobsDatabase,
    WebView2,
    Logging,
    /// An environment variable or the location file names a directory that cannot be used.
    StorageLocation,
    Permission,
    Busy,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StartupFailure {
    pub stage: StartupStage,
    pub kind: FailureKind,
    pub path: Option<PathBuf>,
    pub detail: String,
    pub revision: Option<RevisionFailure>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StartupStage {
    PreTauri,
    Setup,
    Jobs,
    MigrationPrepare,
    MigrationRun,
    Storage,
    CoreHost,
    TypedClient,
}

pub(crate) use chimera_migration::child_result::RevisionFailure;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Report {
    pub failure: StartupFailure,
    pub version: String,
    pub logs_dir: PathBuf,
    /// None until a real, verified migration backup exists. A config directory
    /// is not a backup simply because a plausible backup path can be named.
    pub backups_dir: Option<PathBuf>,
}

impl StartupFailure {
    pub(crate) fn from_setup(
        error: &crate::setup::Error,
        paths: &chimera_paths::PathResolver,
    ) -> Self {
        use crate::setup::Error;
        let stage = match error {
            Error::BuildCoreHost { .. }
            | Error::LocateShutdownHelper { .. }
            | Error::SpawnCoreActor { .. }
            | Error::SpawnServiceActor { .. } => StartupStage::CoreHost,
            Error::StartJobs { .. } => StartupStage::Jobs,
            Error::OpenStorage { .. } | Error::OpenScriptStorage { .. } => StartupStage::Storage,
            Error::BuildClient { .. } => StartupStage::TypedClient,
            _ => StartupStage::Setup,
        };
        // Preserve revision conflicts, permission and lock errors as well as
        // the exact config file that failed while selecting a Chimera core.
        let mut failure = Self::from_error(error, stage, &PathResolver::from(paths));
        match error {
            Error::LocateInstallDirectory { source } => {
                if failure.kind == FailureKind::Internal {
                    failure.kind = FailureKind::Directories;
                }
                if let chimera_paths::InstallDirError::NotUtf8 { path } = source {
                    failure.path = Some(path.clone());
                }
            }
            Error::BuildCoreHost {
                source: chimera_core::actor_v2::local_host::Error::BuildManager { source },
            } => {
                use chimera_core_manager::Error as ManagerError;
                let (kind, path) = match source {
                    ManagerError::RuntimeDirectoryOwned(path) => (FailureKind::Busy, path.clone()),
                    ManagerError::UnsafeRuntimeArtifact(path) => {
                        (FailureKind::CoreRuntimeDirectory, path.clone())
                    }
                    ManagerError::LogSinkIo { path, .. } => (FailureKind::Logging, path.clone()),
                    _ => (
                        FailureKind::CoreRuntimeDirectory,
                        paths.runtime_dir().join("control"),
                    ),
                };
                if failure.kind == FailureKind::Internal {
                    failure.kind = kind;
                }
                failure.path = Some(path.into_std_path_buf());
            }
            Error::StartJobs { .. } => failure.path = Some(paths.jobs_path().into_std_path_buf()),
            Error::OpenScriptStorage { .. } => {
                failure.path = Some(paths.script_storage_path().into_std_path_buf())
            }
            Error::OpenStorage { .. } => {
                failure.path = Some(paths.storage_path().into_std_path_buf())
            }
            _ => {}
        }
        failure
    }

    #[cfg(desktop)]
    pub(crate) fn from_rpc(error: &crate::setup::UnifiedRpcError) -> Self {
        Self {
            stage: StartupStage::Setup,
            kind: FailureKind::Internal,
            path: None,
            detail: snafu::Report::from_error(error).to_string(),
            revision: None,
        }
    }

    pub(crate) fn from_error(
        error: &(dyn StdError + 'static),
        stage: StartupStage,
        paths: &PathResolver,
    ) -> Self {
        let default_kind = match stage {
            StartupStage::PreTauri | StartupStage::Setup => FailureKind::Internal,
            StartupStage::Jobs => FailureKind::JobsDatabase,
            StartupStage::MigrationPrepare | StartupStage::MigrationRun => {
                FailureKind::MigrationFailed
            }
            StartupStage::Storage | StartupStage::CoreHost => FailureKind::Internal,
            StartupStage::TypedClient => FailureKind::UserConfig,
        };
        // The shared migration failure collector owns the original error
        // chain, typed revision and migration-owned path extraction. Tauri
        // only augments it with host/backup paths and UI classification.
        // Revision and path extraction is useful to every startup stage; the
        // shared FailureStage is internal here and only reaches the child
        // protocol for MigrationPrepare/MigrationRun reports.
        let shared = MigrationFailure::from_error(
            error,
            if stage == StartupStage::MigrationPrepare {
                FailureStage::RunnerConstruction
            } else {
                FailureStage::Migration
            },
            paths.app_config_dir().to_owned(),
            paths.backups_dir(),
            false,
            corrupt::error_io(error),
        );
        let mut path = shared.paths.last().cloned();
        let revision = shared.revision;

        let mut host_user_config = false;
        // RecordFailure exposes its independent persistence error as a field,
        // not a source (the original step failure remains the source).
        let chain = shared.chain;
        let mut current = Some(error);
        while let Some(error) = current {
            if let Some(execution) = error.downcast_ref::<ExecutionError>() {
                match execution {
                    ExecutionError::PersistState { path: actual, .. }
                    | ExecutionError::StampDocument { path: actual, .. }
                    | ExecutionError::LoadState { path: actual, .. }
                    | ExecutionError::ReadConfigDirectory { path: actual, .. } => {
                        path = Some(actual.clone());
                    }
                    ExecutionError::RecordFailure { persistence, .. } => {
                        if let Some(ExecutionError::PersistState { path: actual, .. }) =
                            persistence.downcast_ref::<ExecutionError>()
                        {
                            // A later source may reveal a more precise path to
                            // the original step failure; use this as fallback.
                            path.get_or_insert_with(|| actual.clone());
                        }
                    }
                    _ => {}
                }
            }
            if let Some(check) = error.downcast_ref::<MigrationCheckError>() {
                match check {
                    MigrationCheckError::Io { path: actual, .. }
                    | MigrationCheckError::Parse { path: actual, .. }
                    | MigrationCheckError::Storage { path: actual, .. }
                    | MigrationCheckError::Stamp { path: actual, .. } => {
                        path = Some(actual.clone());
                    }
                    MigrationCheckError::Unrecognized(_) => {}
                }
            }
            if let Some(error) = error.downcast_ref::<BackupError>() {
                match error {
                    BackupError::Io { path: actual, .. }
                    | BackupError::Snapshot { path: actual, .. }
                    | BackupError::InvalidNode { path: actual } => path = Some(actual.clone()),
                    BackupError::Manifest(_) | BackupError::Verification(_) => {}
                }
            }
            if let Some(session_state::Error::ReadState { path: actual, .. }) =
                error.downcast_ref::<session_state::Error>()
            {
                path = Some(actual.clone());
            }
            if let Some(corrupt::Error::PreserveEvidence { path: actual, .. }) =
                error.downcast_ref::<corrupt::Error>()
            {
                path = Some(actual.clone());
            }
            if let Some(host_error) =
                error.downcast_ref::<chimera_core::actor_v2::local_host::Error>()
            {
                match host_error {
                    chimera_core::actor_v2::local_host::Error::InspectConfig {
                        path: actual,
                        ..
                    } => {
                        path = Some(actual.clone());
                    }
                    chimera_core::actor_v2::local_host::Error::ReadCoreKind {
                        path: actual,
                        ..
                    } => {
                        path = Some(actual.clone());
                        host_user_config = true;
                    }
                    chimera_core::actor_v2::local_host::Error::BuildManager { .. } => {}
                }
            }
            current = error.source();
        }

        if let Some(revision) = &revision {
            path = Some(revision.path().clone());
        }
        // Classify the first IO failure in the primary error chain. If the
        // original step failed without an IO cause, the independently failed
        // state flush still needs to surface permission/busy diagnostics.
        let kind = match migration_io_failure(error) {
            Some(IoFailure::PermissionDenied) => FailureKind::Permission,
            Some(IoFailure::Transient) => FailureKind::Busy,
            _ if revision.as_ref().is_some_and(RevisionFailure::is_newer) => {
                FailureKind::NewerVersion
            }
            _ if host_user_config && stage == StartupStage::CoreHost => FailureKind::UserConfig,
            _ => default_kind,
        };
        let path = path.or_else(|| match stage {
            StartupStage::PreTauri | StartupStage::Setup => None,
            StartupStage::Jobs => Some(paths.jobs_path()),
            StartupStage::Storage => Some(paths.storage_path()),
            StartupStage::MigrationPrepare
            | StartupStage::MigrationRun
            | StartupStage::CoreHost
            | StartupStage::TypedClient => Some(paths.app_config_dir().to_owned()),
        });
        Self {
            stage,
            kind,
            path,
            detail: chain.join("\nCaused by: "),
            revision,
        }
    }
}

/// Preserve the original step IO classification when a later attempt to
/// persist `Failed` also errors. The second failure is held outside `source()`
/// by `ExecutionError::RecordFailure`, so normal error-chain scanning alone
/// cannot detect its permission or lock status.
pub(crate) fn migration_io_failure(error: &(dyn StdError + 'static)) -> Option<IoFailure> {
    let primary = corrupt::error_io(error);
    if matches!(
        primary,
        Some(IoFailure::PermissionDenied | IoFailure::Transient)
    ) {
        return primary;
    }
    let mut current = Some(error);
    while let Some(cause) = current {
        if let Some(ExecutionError::RecordFailure { persistence, .. }) =
            cause.downcast_ref::<ExecutionError>()
        {
            if let Some(secondary) = corrupt::error_io(persistence.as_ref()) {
                return Some(secondary);
            }
        }
        current = cause.source();
    }
    primary
}

impl Report {
    pub(crate) fn for_setup(
        failure: StartupFailure,
        paths: &chimera_paths::PathResolver,
        backup: Option<&BackupInfo>,
    ) -> Self {
        let mut report =
            Self::new(failure, &PathResolver::from(paths)).with_verified_backup(backup);
        report.logs_dir = paths.app_logs_dir().into_std_path_buf();
        report
    }

    pub(crate) fn new(failure: StartupFailure, paths: &PathResolver) -> Self {
        Self {
            failure,
            version: format!(
                "Clash Chimera {} ({})",
                crate::consts::BUILD_INFO.pkg_version,
                crate::consts::BUILD_INFO.commit_hash
            ),
            logs_dir: paths.app_logs_dir(),
            backups_dir: None,
        }
    }

    /// Convert a v2 migration-only Failure into the unchanged host-facing
    /// startup report. Never trust the child-provided root or backup hint as
    /// proof of recovery: the caller validates roots and the backup manifest.
    pub(crate) fn from_migration_failure(
        failure: MigrationFailure,
        paths: &PathResolver,
        backup: Option<&BackupInfo>,
    ) -> Self {
        let stage = match failure.stage {
            FailureStage::RunnerConstruction => StartupStage::MigrationPrepare,
            FailureStage::Backup | FailureStage::Migration => StartupStage::MigrationRun,
        };
        let kind = match failure.io_failure {
            Some(IoFailure::PermissionDenied) => FailureKind::Permission,
            Some(IoFailure::Transient) => FailureKind::Busy,
            _ if failure
                .revision
                .as_ref()
                .is_some_and(RevisionFailure::is_newer) =>
            {
                FailureKind::NewerVersion
            }
            _ => FailureKind::MigrationFailed,
        };
        let path = failure
            .revision
            .as_ref()
            .map(|revision| revision.path().clone())
            .or_else(|| failure.paths.last().cloned())
            .or_else(|| Some(paths.app_config_dir().to_owned()));
        let detail = failure.chain.join("\nCaused by: ");
        Self::new(
            StartupFailure {
                stage,
                kind,
                path,
                detail,
                revision: failure.revision,
            },
            paths,
        )
        .with_verified_backup(backup)
    }

    pub(crate) fn from_error(
        error: &(dyn StdError + 'static),
        stage: StartupStage,
        paths: &PathResolver,
    ) -> Self {
        Self::new(StartupFailure::from_error(error, stage, paths), paths)
    }

    pub(crate) fn from_error_with_backup(
        error: &(dyn StdError + 'static),
        stage: StartupStage,
        paths: &PathResolver,
        backup: Option<&BackupInfo>,
    ) -> Self {
        Self::from_error(error, stage, paths).with_verified_backup(backup)
    }

    fn with_verified_backup(mut self, backup: Option<&BackupInfo>) -> Self {
        // Report the root only after the migration Runner has a committed,
        // still-present snapshot with a manifest. Never infer availability
        // from an existing backups directory alone.
        self.backups_dir = backup
            .filter(|backup| backup.is_available())
            .and_then(|backup| backup.path.parent().map(|path| path.to_owned()));
        self
    }
}

/// Annotate only the currently identifiable startup boundaries. The original
/// source error remains in the anyhow chain for the existing Tauri caller.
pub(crate) fn report_boundary<T>(
    result: anyhow::Result<T>,
    stage: StartupStage,
    paths: &PathResolver,
) -> anyhow::Result<T> {
    report_boundary_with_backup(result, stage, paths, None)
}

pub(crate) fn report_boundary_with_backup<T>(
    result: anyhow::Result<T>,
    stage: StartupStage,
    paths: &PathResolver,
    backup: Option<&BackupInfo>,
) -> anyhow::Result<T> {
    report_boundary_with_backup_and_capture(result, stage, paths, backup, None)
}

pub(crate) fn report_boundary_with_backup_and_capture<T>(
    result: anyhow::Result<T>,
    stage: StartupStage,
    paths: &PathResolver,
    backup: Option<&BackupInfo>,
    capture: Option<&parking_lot::Mutex<Option<Report>>>,
) -> anyhow::Result<T> {
    result.map_err(|source| {
        let report = Report::from_error_with_backup(source.as_ref(), stage, paths, backup);
        if let Some(capture) = capture {
            *capture.lock() = Some(report.clone());
        }
        tracing::error!(
            stage = ?report.failure.stage,
            kind = ?report.failure.kind,
            path = ?report.failure.path,
            revision = ?report.failure.revision,
            backups_dir = ?report.backups_dir,
            detail = %report.failure.detail,
            "startup boundary failed"
        );
        eprintln!(
            "Chimera startup failed at {:?} ({:?}){}: {}",
            report.failure.stage,
            report.failure.kind,
            report
                .failure
                .path
                .as_ref()
                .map(|path| format!(" [{}]", path.display()))
                .unwrap_or_default(),
            report.failure.detail
        );
        source.context(format!(
            "startup {:?} failed ({:?})",
            report.failure.stage, report.failure.kind
        ))
    })
}

#[cfg(desktop)]
impl Report {
    pub(crate) fn input(&self) -> chimera_crash_reporter::StartupFailureInput {
        let containing_dir = match self.failure.kind {
            FailureKind::Internal | FailureKind::Logging | FailureKind::WebView2 => None,
            _ => self
                .failure
                .path
                .as_ref()
                .and_then(|path| path.parent().map(ToOwned::to_owned)),
        };
        chimera_crash_reporter::StartupFailureInput {
            version: self.version.clone(),
            path: self.failure.path.clone(),
            details: format!(
                "{}\n{}\n{}\n\n{}",
                self.version,
                self.failure
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                self.logs_dir.display(),
                self.failure.detail
            ),
            containing_dir,
            backups_dir: self.backups_dir.clone(),
            logs_dir: Some(self.logs_dir.clone()),
        }
    }
}

#[cfg(desktop)]
use snafu::ResultExt as _;
#[cfg(desktop)]
use std::{
    io::{self, Write as _},
    process::{Command, Stdio},
};
#[cfg(desktop)]
#[derive(Debug, snafu::Snafu)]
enum Error {
    #[snafu(display("failed to encode startup failure"))]
    Encode { source: serde_json::Error },
    #[snafu(display("startup failure report exceeds the maximum permitted size"))]
    InputTooLarge,
    #[snafu(display("failed to locate reporter executable"))]
    LocateExecutable { source: io::Error },
    #[snafu(display("failed to spawn startup reporter"))]
    Spawn { source: io::Error },
    #[snafu(display("failed to send startup failure"))]
    Write { source: io::Error },
    #[snafu(display("failed to wait for startup reporter"))]
    Wait { source: io::Error },
    #[snafu(display("startup reporter exited with {status}"))]
    ChildExited { status: std::process::ExitStatus },
}

/// Waits only for the dialog. Owner cleanup begins after setup returns to Tauri.
#[cfg(desktop)]
pub(crate) fn show(report: &Report) {
    show_with(
        report,
        || {
            let exe = tauri::utils::platform::current_exe().context(LocateExecutableSnafu)?;
            let mut command = Command::new(exe);
            command.args(["startup-failed", "--language", rust_i18n::locale().as_ref()]);
            run_child(command, report)
        },
        crate::utils::dialog::error_dialog,
    );
}

#[cfg(desktop)]
fn show_with(
    report: &Report,
    child: impl FnOnce() -> Result<(), Error>,
    fallback: impl FnOnce(String),
) {
    if let Err(error) = child() {
        tracing::error!(error = %snafu::Report::from_error(&error), "startup reporter unavailable");
        fallback(report_message(report));
    }
}

#[cfg(desktop)]
fn run_child(mut command: Command, report: &Report) -> Result<(), Error> {
    let json = serde_json::to_vec(report).context(EncodeSnafu)?;
    snafu::ensure!(
        json.len() as u64 <= crate::cmds::startup_failed::MAX_INPUT_BYTES,
        InputTooLargeSnafu
    );
    let mut child = command.stdin(Stdio::piped()).spawn().context(SpawnSnafu)?;
    let mut stdin = child.stdin.take().expect("the reporter stdin is piped");
    let written = stdin.write_all(&json).context(WriteSnafu);
    drop(stdin); // The child reads until EOF; waiting with this open deadlocks.
    let status = child.wait().context(WaitSnafu)?;
    written?;
    snafu::ensure!(status.success(), ChildExitedSnafu { status });
    Ok(())
}

/// Presents a structured setup failure after Tauri has returned its setup error.
/// The builder error does not retain the stage/path classification in a form
/// the entry point can use, so callers retain this report across that boundary.
pub(crate) fn show_report(report: &Report) {
    let message = report_message(report);
    tracing::error!(
        stage = ?report.failure.stage,
        kind = ?report.failure.kind,
        path = ?report.failure.path,
        revision = ?report.failure.revision,
        backups_dir = ?report.backups_dir,
        detail = %report.failure.detail,
        "application startup failed"
    );
    eprintln!("{message}");
    // Upstream presents the startup failure from an independent command so
    // Tauri Core/Service/Jobs remain out of the error UI lifecycle. Preserve
    // the existing dialog as a last-resort fallback on spawn/protocol errors.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    show(report);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    crate::utils::dialog::error_dialog(message);
}

pub(crate) fn report_message(report: &Report) -> String {
    let text = crate::cmds::startup_failed::report_text(report, rust_i18n::locale().as_ref());
    report_message_with_text(report, &text)
}

pub(crate) fn report_message_with_text(
    report: &Report,
    text: &crate::cmds::startup_failed::StartupFailureText,
) -> String {
    let failure = &report.failure;
    let location = failure
        .path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| text.unresolved_path.clone());
    let backup = report
        .backups_dir
        .as_ref()
        .map(|path| format!("\n\n{}: {}", text.verified_migration_backup, path.display()))
        .unwrap_or_default();
    format!(
        "{}\n\n{}\n\n{}\n\n{}: {}{}\n\n{}: {} {} {:?} ({:?})\n\n{}",
        text.heading,
        text.description,
        text.recovery,
        text.path,
        location,
        backup,
        text.details,
        report.version,
        text.during,
        failure.stage,
        failure.kind,
        failure.detail
    )
}

/// Report a failure after the logging worker started but before Tauri can
/// own shutdown. Keep only a still-available, verified migration backup.
pub(crate) fn show_internal(
    error: &(dyn StdError + 'static),
    paths: &PathResolver,
    backup: Option<&BackupInfo>,
    logging: &crate::utils::init::logging::LoggingShutdown,
) {
    let report = Report::from_error_with_backup(error, StartupStage::Setup, paths, backup);
    logging.record_startup_failure(report.failure.detail.clone());
    show_report(&report);
    logging.finish_blocking();
}

/// Resolves the directories. While the location file names a directory that is missing,
/// such as one on an unplugged drive, `retry` decides whether to look again; the app never
/// starts with an empty directory in its place. Any other failure is shown, and `None`
/// returned.
pub(crate) fn discover_paths(
    mut discover: impl FnMut() -> Result<chimera_paths::PathResolver, chimera_paths::DiscoverError>,
    mut retry: impl FnMut(&chimera_paths::location::StorageLocationError) -> bool,
) -> Option<chimera_paths::PathResolver> {
    use chimera_paths::{DiscoverError, InstallDirError, location::StorageLocationError};
    loop {
        let error = match discover() {
            Ok(paths) => return Some(paths),
            Err(error) => error,
        };
        let (kind, path) = match &error {
            DiscoverError::StorageLocation {
                source: source @ StorageLocationError::DirUnavailable { .. },
            } => {
                if retry(source) {
                    continue;
                }
                return None;
            }
            DiscoverError::StorageLocation { source } => {
                (FailureKind::StorageLocation, source.path())
            }
            DiscoverError::NotUtf8 { path, .. } => (FailureKind::Directories, Some(path.clone())),
            DiscoverError::PortableInstallDir {
                source: InstallDirError::NotUtf8 { path },
            } => (FailureKind::Directories, Some(path.clone())),
            _ => (FailureKind::Directories, None),
        };
        show_one_shot(kind, path, &error, None);
        return None;
    }
}

/// Asks whether to look for a missing directory again, naming it and the file that set it.
pub(crate) fn ask_retry_unavailable_dir(
    error: &chimera_paths::location::StorageLocationError,
) -> bool {
    use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
    use rust_i18n::t;
    let chimera_paths::location::StorageLocationError::DirUnavailable { root, file, path } = error
    else {
        return false;
    };
    let dir = match root {
        chimera_paths::Root::Config => t!("dialog.storage_location.config_dir"),
        chimera_paths::Root::Data => t!("dialog.storage_location.data_dir"),
    };
    let message = t!(
        "dialog.storage_location.unavailable",
        dir = dir,
        path = path,
        file = file
    );
    tracing::error!(%root, %path, %file, "a relocated directory is unavailable");
    eprintln!("{message}");
    let retry = t!("dialog.storage_location.retry").into_owned();
    let exit = t!("dialog.startup_failure.exit").into_owned();
    match MessageDialog::new()
        .set_level(MessageLevel::Error)
        .set_title("Clash Chimera")
        .set_description(message)
        .set_buttons(MessageButtons::OkCancelCustom(retry.clone(), exit))
        .show()
    {
        MessageDialogResult::Ok => true,
        MessageDialogResult::Custom(label) => label == retry,
        _ => false,
    }
}

/// Presents pre-Tauri failures without starting a reporter or event loop.
pub(crate) fn show_one_shot(
    kind: FailureKind,
    path: Option<PathBuf>,
    error: &(dyn StdError + 'static),
    recovery_key: Option<&str>,
) {
    let failure = StartupFailure {
        stage: StartupStage::PreTauri,
        revision: None,
        kind,
        path,
        detail: snafu::Report::from_error(error).to_string(),
    };
    tracing::error!(kind = ?failure.kind, path = ?failure.path, error = %failure.detail, "application startup failed");
    let message = one_shot_message(&failure, rust_i18n::locale().as_ref(), recovery_key);
    eprintln!("{message}");
    crate::utils::dialog::error_dialog(message);
}

fn one_shot_message(failure: &StartupFailure, locale: &str, recovery_key: Option<&str>) -> String {
    let text = crate::cmds::startup_failed::native_text(failure.kind, locale);
    let recovery = recovery_key.map_or(text.recovery, |key| {
        let key = format!("dialog.startup_failure.{key}");
        rust_i18n::t!(&key, locale = locale).into_owned()
    });
    let path = failure
        .path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| {
            rust_i18n::t!("dialog.startup_failure.unresolved_path", locale = locale).into_owned()
        });
    format!(
        "{}\n\n{}\n\n{}\n\n{}: {}\n\n{}",
        text.heading, text.description, recovery, text.path, path, failure.detail
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::migration::{
        runner::RevisionError,
        store::{MigrationStore, SchemaError},
    };

    #[test]
    fn webview_recovery_distinguishes_portable_and_installed_packages() {
        let failure = StartupFailure {
            stage: StartupStage::PreTauri,
            kind: FailureKind::WebView2,
            path: Some("package/WebView2".into()),
            detail: "missing msedgewebview2.exe".to_owned(),
            revision: None,
        };
        let portable = one_shot_message(&failure, "zh-cn", Some("web_view2.portable_recovery"));
        let installed = one_shot_message(&failure, "zh-cn", Some("web_view2.installed_recovery"));
        for message in [&portable, &installed] {
            assert!(message.starts_with("启动失败"));
            assert!(message.contains("WebView2 运行时不可用"));
            assert!(message.contains("package/WebView2"));
            assert!(message.contains("missing msedgewebview2.exe"));
            assert!(!message.contains("web_view2."));
        }
        assert!(portable.contains("请重新下载便携版软件包。"));
        assert!(!portable.contains("重新安装"));
        assert!(installed.contains("请重新安装 Clash Chimera。"));
        assert!(!installed.contains("便携版"));
    }

    #[test]
    fn pre_tauri_errors_use_localized_recovery_even_without_a_path() {
        for (locale, heading) in [
            ("en", "Startup failed"),
            ("ja", "起動できませんでした"),
            ("ko", "시작하지 못했습니다"),
            ("ru", "Не удалось запустить приложение"),
            ("zh-cn", "启动失败"),
            ("zh-tw", "啟動失敗"),
        ] {
            for kind in [
                FailureKind::Directories,
                FailureKind::StorageLocation,
                FailureKind::Logging,
                FailureKind::Internal,
                FailureKind::WebView2,
            ] {
                let failure = StartupFailure {
                    stage: StartupStage::PreTauri,
                    kind,
                    path: None,
                    detail: "source error".into(),
                    revision: None,
                };
                let message = one_shot_message(&failure, locale, None);
                assert!(message.starts_with(heading), "{locale} {kind:?}: {message}");
                assert!(message.ends_with("source error"));
                assert!(!message.contains("dialog.startup_failure"));
                assert!(!message.contains("Nyanpasu"));
                if locale == "zh-cn" {
                    assert!(message.contains("无法解析路径，请查看下方详情。"));
                }
            }
        }
    }

    #[test]
    fn unavailable_storage_retries_discovery_or_exits_without_creating_defaults() {
        use chimera_paths::{DiscoverError, Root, location::StorageLocationError};
        let temp = tempfile::tempdir().unwrap();
        let root = camino::Utf8Path::from_path(temp.path()).unwrap();
        let file = root.join("storage-location.yaml");
        let data = root.join("detached-disk");
        let discover = || {
            if data.is_dir() {
                Ok(chimera_paths::PathResolver::with_base_dirs(
                    root.join("config"),
                    data.clone(),
                ))
            } else {
                Err(DiscoverError::StorageLocation {
                    source: StorageLocationError::DirUnavailable {
                        root: Root::Data,
                        file: file.clone(),
                        path: data.clone(),
                    },
                })
            }
        };
        let mut asked = 0;
        assert!(
            discover_paths(discover, |err| {
                asked += 1;
                assert_eq!(err.path().as_deref(), Some(data.as_std_path()));
                false
            })
            .is_none()
        );
        assert_eq!(asked, 1);
        assert_eq!(std::fs::read_dir(root).unwrap().count(), 0);
        let paths = discover_paths(discover, |_| {
            asked += 1;
            std::fs::create_dir(&data).unwrap();
            true
        })
        .unwrap();
        assert_eq!(asked, 2);
        assert_eq!(paths.app_data_dir(), data);
        assert!(!paths.app_config_dir().exists());
    }

    fn fixture() -> (tempfile::TempDir, PathResolver) {
        let temp = tempfile::tempdir().unwrap();
        let paths =
            PathResolver::with_base_dirs(temp.path().join("config"), temp.path().join("data"));
        std::fs::create_dir_all(paths.app_config_dir()).unwrap();
        std::fs::create_dir_all(paths.app_data_dir()).unwrap();
        (temp, paths)
    }

    #[test]
    fn newer_and_older_schema_reports_keep_exact_revision_and_original_file() {
        for (value, newer) in [(99, true), (1, false)] {
            let (temp, paths) = fixture();
            let path = paths.app_config_dir().join("migration-state.yaml");
            let original = format!("store_schema_version: {value}\n");
            std::fs::write(&path, &original).unwrap();
            let error = MigrationStore::load(&path).unwrap_err();
            let report = Report::from_error(error.as_ref(), StartupStage::MigrationPrepare, &paths);
            assert_eq!(
                report.failure.kind,
                if newer {
                    FailureKind::NewerVersion
                } else {
                    FailureKind::MigrationFailed
                }
            );
            assert_eq!(report.failure.path, Some(path.clone()));
            match report.failure.revision.as_ref().unwrap() {
                RevisionFailure::NewerStoreSchema {
                    path: p,
                    read,
                    supported,
                } if newer => assert_eq!((p, *read, *supported), (&path, value, 2)),
                RevisionFailure::OlderStoreSchema {
                    path: p,
                    read,
                    supported,
                } if !newer => assert_eq!((p, *read, *supported), (&path, value, 2)),
                other => panic!("unexpected revision {other:?}"),
            }
            assert_eq!(report.backups_dir, None);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
            assert_eq!(
                std::fs::read_dir(paths.app_config_dir()).unwrap().count(),
                1
            );
            let json = serde_json::to_vec(&report).unwrap();
            assert_eq!(serde_json::from_slice::<Report>(&json).unwrap(), report);
            drop(temp);
        }
    }

    #[test]
    fn future_document_and_applied_module_are_reported_without_string_heuristics() {
        let (_temp, paths) = fixture();
        let document = paths.profiles_path();
        let state = paths.app_config_dir().join("migration-state.yaml");
        let cases = [
            (
                RevisionError::NewerDocument {
                    path: document.clone(),
                    read: 42,
                    supported: 4,
                },
                document.clone(),
            ),
            (
                RevisionError::NewerAppliedModule {
                    path: state.clone(),
                    module: "profiles".into(),
                    read: 42,
                    supported: 4,
                },
                state.clone(),
            ),
        ];
        for (error, path) in cases {
            let report = Report::from_error(&error, StartupStage::MigrationRun, &paths);
            assert_eq!(report.failure.kind, FailureKind::NewerVersion);
            assert_eq!(report.failure.path, Some(path));
            assert!(report.failure.revision.is_some());
            assert!(report.backups_dir.is_none());
        }
    }

    #[test]
    fn migration_consistency_errors_report_structured_paths_without_claiming_newer_version() {
        let (_temp, paths) = fixture();
        let document = paths.profiles_path();
        let state = paths.app_config_dir().join("migration-state.yaml");
        let cases = [
            (
                RevisionError::DocumentBehindState {
                    path: document.clone(),
                    state_path: state.clone(),
                    module: "profiles".into(),
                    read: 2,
                    applied: 4,
                },
                document.clone(),
                "document_behind_state",
            ),
            (
                RevisionError::MissingDocumentStamp {
                    path: document.clone(),
                    state_path: state.clone(),
                },
                document.clone(),
                "missing_document_stamp",
            ),
            (
                RevisionError::FilesBehindState {
                    state_path: state.clone(),
                    module: "profiles".into(),
                    applied: 4,
                    reason: "profiles missing expected field".into(),
                },
                state.clone(),
                "files_behind_state",
            ),
        ];
        for (error, expected_path, expected_kind) in cases {
            // Keep the source reachable when Tauri decorates the error at setup.
            let wrapped = anyhow::Error::new(error).context("migration startup boundary");
            let report = Report::from_error(wrapped.as_ref(), StartupStage::MigrationRun, &paths);
            assert_eq!(report.failure.kind, FailureKind::MigrationFailed);
            assert_eq!(report.failure.path, Some(expected_path));
            let revision = report
                .failure
                .revision
                .as_ref()
                .expect("typed revision mismatch");
            let json = serde_json::to_value(revision).unwrap();
            assert_eq!(json["kind"], expected_kind);
            assert_eq!(
                serde_json::from_value::<Report>(serde_json::to_value(&report).unwrap()).unwrap(),
                report
            );
            assert_eq!(report.backups_dir, None);
        }
    }

    #[test]
    fn migration_io_permission_and_busy_take_priority_over_generic_failure() {
        for (kind, expected) in [
            (
                std::io::ErrorKind::PermissionDenied,
                FailureKind::Permission,
            ),
            (std::io::ErrorKind::WouldBlock, FailureKind::Busy),
        ] {
            let (_temp, paths) = fixture();
            let path = paths.app_config_dir().join("application.yaml");
            let error = MigrationCheckError::Io {
                path: path.clone(),
                source: std::io::Error::from(kind),
            };
            let report = Report::from_error(&error, StartupStage::MigrationPrepare, &paths);
            assert_eq!(report.failure.kind, expected);
            assert_eq!(report.failure.path, Some(path));
            assert_eq!(report.backups_dir, None);
        }
    }

    #[test]
    fn typed_migration_execution_errors_reach_startup_report_with_original_sources() {
        use chimera_migration::runner::ExecutionError;
        let (_temp, paths) = fixture();
        let config = paths.application_config_path();
        let source = MigrationCheckError::Io {
            path: config.clone(),
            source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        };
        let error = anyhow::Error::new(ExecutionError::CheckStep {
            step: "typed_config/split_legacy_config".into(),
            source,
        })
        .context("failed at migration boundary");
        let report = Report::from_error(error.as_ref(), StartupStage::MigrationRun, &paths);
        assert_eq!(report.failure.kind, FailureKind::Permission);
        assert_eq!(report.failure.path, Some(config));
        assert!(
            report
                .failure
                .detail
                .contains("failed to check migration typed_config/split_legacy_config")
        );
        assert!(
            report
                .failure
                .detail
                .contains("failed at migration boundary")
        );
        assert!(report.failure.revision.is_none());
        assert!(report.backups_dir.is_none());

        // The original runtime failure remains reachable through the source
        // chain even when writing the failed state *also* fails.
        let error = anyhow::Error::new(ExecutionError::RecordFailure {
            step: "storage/hotkeys_to_kv".into(),
            source: ExecutionError::RunStep {
                step: "storage/hotkeys_to_kv".into(),
                source: anyhow::anyhow!("original KV write denied"),
            }
            .into(),
            persistence: anyhow::anyhow!("migration-state atomic write denied"),
        })
        .context("failed at migration boundary");
        let report = Report::from_error(error.as_ref(), StartupStage::MigrationRun, &paths);
        assert_eq!(report.failure.kind, FailureKind::MigrationFailed);
        assert!(report.failure.detail.contains("original KV write denied"));
        assert!(
            report
                .failure
                .detail
                .contains("migration-state atomic write denied")
        );
        assert!(report.failure.detail.contains("storage/hotkeys_to_kv"));
        assert_eq!(report.backups_dir, None);
    }

    #[test]
    fn migration_load_state_keeps_newer_schema_and_original_state_file() {
        let (_temp, paths) = fixture();
        let state_path = paths.app_config_dir().join("migration-state.yaml");
        let original = b"store_schema_version: 99\n";
        std::fs::write(&state_path, original).unwrap();
        let error = crate::core::migration::Runner::with_paths(paths.clone(), false)
            .expect_err("future migration state cannot be used by this release");
        assert!(matches!(error.downcast_ref::<ExecutionError>(),
            Some(ExecutionError::LoadState { path, source })
                if path == &state_path && matches!(source.downcast_ref::<SchemaError>(),
                    Some(SchemaError::Newer { read: 99, supported: 2, .. }))));
        let report = Report::from_error(error.as_ref(), StartupStage::MigrationPrepare, &paths);
        assert_eq!(report.failure.kind, FailureKind::NewerVersion);
        assert_eq!(report.failure.path, Some(state_path.clone()));
        assert!(matches!(
            report.failure.revision,
            Some(RevisionFailure::NewerStoreSchema {
                read: 99,
                supported: 2,
                ..
            })
        ));
        assert!(report.backups_dir.is_none());
        assert_eq!(std::fs::read(&state_path).unwrap(), original);
    }

    #[test]
    fn read_config_directory_failure_is_reported_with_exact_path_and_io_kind() {
        let (_temp, paths) = fixture();
        let config_path = paths.app_config_dir().to_owned();
        let error = anyhow::Error::new(ExecutionError::ReadConfigDirectory {
            path: config_path.clone(),
            source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        })
        .context("migration snapshot inspection");
        let report = Report::from_error(error.as_ref(), StartupStage::MigrationRun, &paths);
        assert_eq!(report.failure.kind, FailureKind::Permission);
        assert_eq!(report.failure.path, Some(config_path));
        assert!(
            report
                .failure
                .detail
                .contains("migration snapshot inspection")
        );
        assert!(report.backups_dir.is_none());
    }

    #[test]
    fn typed_migration_persistence_backup_and_stamp_failures_report_exact_paths() {
        let (_temp, paths) = fixture();
        let state_path = paths.app_config_dir().join("migration-state.yaml");
        let persist = anyhow::Error::new(ExecutionError::PersistState {
            operation: "successful migration state".to_owned(),
            path: state_path.clone(),
            source: std::io::Error::from(std::io::ErrorKind::PermissionDenied).into(),
        })
        .context("migration startup boundary");
        let report = Report::from_error(persist.as_ref(), StartupStage::MigrationRun, &paths);
        assert_eq!(report.failure.kind, FailureKind::Permission);
        assert_eq!(report.failure.path, Some(state_path.clone()));
        assert!(report.failure.detail.contains("successful migration state"));
        assert!(report.backups_dir.is_none());

        let unsafe_backup = paths.backups_dir();
        let create = anyhow::Error::new(ExecutionError::CreateBackup {
            source: BackupError::InvalidNode {
                path: unsafe_backup.clone(),
            }
            .into(),
        });
        let report = Report::from_error(create.as_ref(), StartupStage::MigrationRun, &paths);
        assert_eq!(report.failure.kind, FailureKind::MigrationFailed);
        assert_eq!(report.failure.path, Some(unsafe_backup));
        assert!(
            report
                .failure
                .detail
                .contains("failed to back up the config")
        );
        assert!(
            report.backups_dir.is_none(),
            "a failed snapshot is never advertised"
        );

        let profiles = paths.profiles_path();
        let stamp = anyhow::Error::new(ExecutionError::StampDocument {
            module: "profiles".to_owned(),
            path: profiles.clone(),
            source: anyhow::anyhow!("refused to replace a symbolic link"),
        });
        let report = Report::from_error(stamp.as_ref(), StartupStage::MigrationRun, &paths);
        assert_eq!(report.failure.kind, FailureKind::MigrationFailed);
        assert_eq!(report.failure.path, Some(profiles));
        assert!(report.failure.detail.contains("symbolic link"));
        assert!(report.backups_dir.is_none());
    }

    #[test]
    fn secondary_persistence_error_preserves_original_failure_and_permission_diagnosis() {
        let (_temp, paths) = fixture();
        let state_path = paths.app_config_dir().join("migration-state.yaml");
        let error = anyhow::Error::new(ExecutionError::RecordFailure {
            step: "storage/hotkeys_to_kv".to_owned(),
            source: ExecutionError::RunStep {
                step: "storage/hotkeys_to_kv".to_owned(),
                source: anyhow::anyhow!("original malformed hotkey data"),
            }
            .into(),
            persistence: ExecutionError::PersistState {
                operation: "storage/hotkeys_to_kv failed state".to_owned(),
                path: state_path.clone(),
                source: std::io::Error::from(std::io::ErrorKind::PermissionDenied).into(),
            }
            .into(),
        })
        .context("migration startup boundary");
        let report = Report::from_error(error.as_ref(), StartupStage::MigrationRun, &paths);
        assert_eq!(report.failure.kind, FailureKind::Permission);
        assert_eq!(report.failure.path, Some(state_path));
        assert!(
            report
                .failure
                .detail
                .contains("original malformed hotkey data")
        );
        assert!(
            report
                .failure
                .detail
                .contains("failed to persist storage/hotkeys_to_kv failed state")
        );
        assert!(report.failure.revision.is_none());
        assert!(report.backups_dir.is_none());
    }

    #[test]
    fn jobs_and_user_config_have_stage_specific_safe_fallback_paths() {
        let (_temp, paths) = fixture();
        let error = std::io::Error::from(std::io::ErrorKind::InvalidData);
        let jobs = Report::from_error(&error, StartupStage::Jobs, &paths);
        assert_eq!(jobs.failure.kind, FailureKind::JobsDatabase);
        assert_eq!(jobs.failure.path, Some(paths.jobs_path()));
        let user = Report::from_error(&error, StartupStage::TypedClient, &paths);
        assert_eq!(user.failure.kind, FailureKind::UserConfig);
        assert_eq!(user.failure.path, Some(paths.app_config_dir().to_owned()));
        assert!(!user.failure.detail.is_empty());
        let expected = format!(
            "Clash Chimera {} ({})",
            env!("CHIMERA_VERSION"),
            env!("COMMIT_HASH")
        );
        assert_eq!(user.version, expected);
        let labels = crate::cmds::startup_failed::report_text(&user, "zh-cn");
        let message = report_message_with_text(&user, &labels);
        assert!(message.contains(&expected));
        assert!(message.contains("应用初始化失败"));
        assert!(message.contains("请检查下方路径和错误详情"));
        assert!(message.contains(&paths.app_config_dir().display().to_string()));
        assert!(!message.contains("下方文件"));
        assert!(!message.contains("备份目录"));
        assert!(!message.contains("Clash Chimera Clash Chimera"));

        let setup = Report::from_error(&error, StartupStage::Setup, &paths);
        assert_eq!(setup.failure.kind, FailureKind::Internal);
        assert_eq!(setup.failure.path, None);
    }

    #[tokio::test]
    async fn malformed_typed_core_config_is_reported_at_the_host_boundary() {
        let (temp, paths) = fixture();
        let typed_config = paths.application_config_path();
        std::fs::write(&typed_config, "invalid: [\n").unwrap();
        std::fs::write(paths.chimera_config_path(), "core: mihomo\n").unwrap();
        let resolved = chimera_paths::PathResolver::with_base_dirs(
            paths.app_config_dir().to_owned().try_into().unwrap(),
            paths.app_data_dir().to_owned().try_into().unwrap(),
        );
        let result = chimera_core::actor_v2::local_host::build(
            &resolved,
            &temp.path().join("helper.exe"),
            std::sync::Arc::new(chimera_utils::process::AtomicStopStrategy::new(
                chimera_utils::process::StopStrategy::default(),
            )),
        )
        .await;
        let Err(error) = result else {
            panic!("the malformed typed config must be rejected");
        };

        let failure = StartupFailure::from_setup(
            &crate::setup::Error::BuildCoreHost { source: error },
            &resolved,
        );
        let report = Report::for_setup(failure, &resolved, None);
        assert_eq!(report.failure.stage, StartupStage::CoreHost);
        assert_eq!(report.failure.kind, FailureKind::UserConfig);
        assert_eq!(report.failure.path, Some(typed_config));
        assert!(report.failure.detail.contains("failed to read core kind"));
        assert!(report.backups_dir.is_none());
        let labels = crate::cmds::startup_failed::report_text(&report, "zh-cn");
        let message = report_message_with_text(&report, &labels);
        assert!(message.contains("无法读取或验证配置文件"));
        assert!(message.contains("请检查下方路径和错误详情"));
        assert!(!message.contains("备份目录"));
    }

    #[test]
    fn invalid_host_path_reports_the_exact_path() {
        let (_temp, paths) = fixture();
        let actual = paths.app_data_dir().join("unrepresentable-native-path");
        let error = chimera_core::actor_v2::local_host::Error::InspectConfig {
            path: actual.clone(),
            source: std::io::Error::from(std::io::ErrorKind::InvalidInput),
        };

        let report = Report::from_error(&error, StartupStage::CoreHost, &paths);
        assert_eq!(report.failure.kind, FailureKind::Internal);
        assert_eq!(report.failure.path, Some(actual));
    }

    #[test]
    fn backup_dir_is_advertised_only_for_a_committed_existing_snapshot() {
        use crate::core::backup::{self, BackupKind, BackupRequest, StorageSource};
        let (_temp, paths) = fixture();
        let legacy = paths.chimera_config_path();
        std::fs::write(&legacy, b"legacy yaml").unwrap();
        let storage = paths.storage_path();
        let target = semver::Version::new(2, 0, 0);
        let backup = backup::create_backup(&BackupRequest {
            paths: &paths,
            storage: StorageSource::File(&storage),
            kind: BackupKind::Migration {
                from: None,
                target: &target,
            },
            now: time::OffsetDateTime::now_utc(),
        })
        .unwrap();
        let error = std::io::Error::from(std::io::ErrorKind::InvalidData);
        let report = Report::from_error_with_backup(
            &error,
            StartupStage::MigrationRun,
            &paths,
            Some(&backup),
        );
        assert_eq!(report.backups_dir, Some(paths.backups_dir()));
        let client = Report::from_error_with_backup(
            &error,
            StartupStage::TypedClient,
            &paths,
            Some(&backup),
        );
        let labels = crate::cmds::startup_failed::report_text(&client, "zh-cn");
        let message = report_message_with_text(&client, &labels);
        assert!(message.contains("已验证的迁移备份"));
        assert!(message.contains("请检查下方路径和错误详情"));
        assert!(!message.contains("下方文件"));
        let backed_up = backup.path.join("config/chimera-config.yaml");
        assert_eq!(std::fs::read(&backed_up).unwrap(), b"legacy yaml");
        std::fs::write(&backed_up, b"tampered!!!").unwrap();
        let corrupt = Report::from_error_with_backup(
            &error,
            StartupStage::MigrationRun,
            &paths,
            Some(&backup),
        );
        assert!(
            corrupt.backups_dir.is_none(),
            "a damaged snapshot must not be advertised"
        );
        std::fs::write(&backed_up, b"legacy yaml").unwrap();
        assert_eq!(
            Report::from_error_with_backup(
                &error,
                StartupStage::MigrationRun,
                &paths,
                Some(&backup)
            )
            .backups_dir,
            Some(paths.backups_dir())
        );
        std::fs::remove_dir_all(&backup.path).unwrap();
        let stale = Report::from_error_with_backup(
            &error,
            StartupStage::MigrationRun,
            &paths,
            Some(&backup),
        );
        assert!(
            stale.backups_dir.is_none(),
            "missing snapshot is not a valid recovery claim"
        );
        let absent =
            Report::from_error_with_backup(&error, StartupStage::MigrationRun, &paths, None);
        assert!(absent.backups_dir.is_none());
    }

    #[test]
    fn boundary_preserves_source_error_chain_and_does_not_write_report_files() {
        let (_temp, paths) = fixture();
        let path = paths.app_config_dir().join("application.yaml");
        let root = MigrationCheckError::Io {
            path: path.clone(),
            source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        };
        let error = anyhow::Error::new(root).context("migration boundary");
        let annotated =
            report_boundary::<()>(Err(error), StartupStage::MigrationRun, &paths).unwrap_err();
        assert!(
            annotated
                .to_string()
                .contains("startup MigrationRun failed")
        );
        assert!(annotated.downcast_ref::<MigrationCheckError>().is_some());
        assert!(
            std::fs::read_dir(paths.app_config_dir())
                .unwrap()
                .next()
                .is_none()
        );
    }

    #[test]
    fn captured_storage_report_keeps_its_path_and_verified_backup_for_the_setup_dialog() {
        use crate::core::backup::{self, BackupKind, BackupRequest, StorageSource};

        let (_temp, paths) = fixture();
        std::fs::write(paths.chimera_config_path(), b"legacy yaml").unwrap();
        let storage = paths.storage_path();
        let target = semver::Version::new(2, 0, 0);
        let backup = backup::create_backup(&BackupRequest {
            paths: &paths,
            storage: StorageSource::File(&storage),
            kind: BackupKind::Migration {
                from: None,
                target: &target,
            },
            now: time::OffsetDateTime::now_utc(),
        })
        .unwrap();
        let capture = parking_lot::Mutex::new(None);
        let error = anyhow::anyhow!("storage database is malformed");

        let annotated = report_boundary_with_backup_and_capture::<()>(
            Err(error),
            StartupStage::Storage,
            &paths,
            Some(&backup),
            Some(&capture),
        )
        .unwrap_err();

        assert!(annotated.to_string().contains("startup Storage failed"));
        let report = capture.lock().clone().expect("startup report was captured");
        assert_eq!(report.failure.stage, StartupStage::Storage);
        assert_eq!(report.failure.kind, FailureKind::Internal);
        assert_eq!(report.failure.path, Some(paths.storage_path()));
        assert_eq!(report.backups_dir, Some(paths.backups_dir()));

        let resolved = chimera_paths::PathResolver::with_base_dirs(
            paths.app_config_dir().to_owned().try_into().unwrap(),
            paths.app_data_dir().to_owned().try_into().unwrap(),
        )
        .with_overrides(chimera_paths::PathOverrides {
            logs_dir: Some(paths.app_data_dir().join("diagnostics").try_into().unwrap()),
            ..Default::default()
        });
        let report = Report::for_setup(report.failure, &resolved, Some(&backup));
        assert_eq!(report.logs_dir, resolved.app_logs_dir().into_std_path_buf());
        assert_eq!(report.backups_dir, Some(paths.backups_dir()));
        let message = report_message(&report);
        assert!(message.contains("during Storage (Internal)"));
        assert!(message.contains(&format!("Path: {}", paths.storage_path().display())));
        assert!(message.contains(&format!(
            "Verified migration backup: {}",
            paths.backups_dir().display()
        )));
        assert!(!message.contains("Path: unresolved path"));
    }
}
