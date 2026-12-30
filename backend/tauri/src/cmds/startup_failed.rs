//! Stdin-to-EOF startup reporter adapter. No application owners are started here.
#[cfg(desktop)]
use chimera_config::application::I18nLanguage;
use rust_i18n::t;
#[cfg(desktop)]
use snafu::ResultExt as _;

use crate::startup_failure::FailureKind;
use crate::startup_failure::{Report, StartupStage};

#[cfg(desktop)]
pub(crate) const MAX_INPUT_BYTES: u64 = 1024 * 1024;

#[cfg(desktop)]
#[derive(Debug, snafu::Snafu)]
pub(crate) enum Error {
    #[snafu(display("failed to read startup failure from stdin"))]
    ReadInput { source: std::io::Error },
    #[snafu(display("failed to decode startup failure"))]
    DecodeInput { source: serde_json::Error },
    #[snafu(display("startup failure report exceeds the maximum permitted size"))]
    InputTooLarge,
    #[snafu(display("failed to show startup failure"))]
    ShowWindow {
        source: chimera_crash_reporter::ReporterError,
    },
}

#[cfg(desktop)]
pub(crate) fn show(language: Option<I18nLanguage>) -> Result<(), Error> {
    read_and_show(std::io::stdin().lock(), language, |report, text| {
        chimera_crash_reporter::show_startup_failure(report.input(), text)
    })
}

#[cfg(desktop)]
fn read_and_show(
    input: impl std::io::Read,
    language: Option<I18nLanguage>,
    show: impl FnOnce(
        Report,
        &chimera_crash_reporter::StartupFailureText,
    ) -> Result<(), chimera_crash_reporter::ReporterError>,
) -> Result<(), Error> {
    use std::io::Read as _;

    let mut json = Vec::new();
    input
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut json)
        .context(ReadInputSnafu)?;
    if json.len() as u64 > MAX_INPUT_BYTES {
        return InputTooLargeSnafu.fail();
    }
    let report: Report = serde_json::from_slice(&json).context(DecodeInputSnafu)?;
    let locale = language
        .map(|language| language.as_str())
        .unwrap_or_else(crate::utils::help::detect_system_i18n_key);
    let mut text = text(report.failure.kind, locale);
    if report.failure.kind == FailureKind::UserConfig {
        let native = report_text(&report, locale);
        text.description = native.description;
        text.recovery = native.recovery;
    }
    show(report, &text).context(ShowWindowSnafu)
}

// The native fallback has no buttons for opening folders or copying details.
pub(crate) struct StartupFailureText {
    pub heading: String,
    pub description: String,
    pub recovery: String,
    pub path: String,
    pub details: String,
    pub unresolved_path: String,
    pub during: String,
    pub verified_migration_backup: String,
}

pub(crate) fn report_text(report: &Report, locale: &str) -> StartupFailureText {
    let mut labels = native_text(report.failure.kind, locale);
    if report.failure.kind == FailureKind::UserConfig {
        // TypedClient also constructs observers and may only know the config root.
        let unlocated =
            report.failure.stage == StartupStage::TypedClient || report.failure.path.is_none();
        if unlocated {
            labels.description = t!("dialog.client_initialization", locale = locale).into_owned();
        }
        if unlocated || report.backups_dir.is_none() {
            labels.recovery = t!("dialog.check_startup_path", locale = locale).into_owned();
        }
    }
    labels
}

pub(crate) fn native_text(kind: FailureKind, locale: &str) -> StartupFailureText {
    let key = match kind {
        FailureKind::Directories => "directories",
        FailureKind::MigrationFailed => "migration_failed",
        FailureKind::NewerVersion => "newer_version",
        FailureKind::UserConfig => "user_config",
        FailureKind::CoreRuntimeDirectory => "core_runtime_directory",
        FailureKind::JobsDatabase => "jobs_database",
        FailureKind::WebView2 => "web_view2",
        FailureKind::Logging => "logging",
        FailureKind::StorageLocation => "storage_location",
        FailureKind::Permission => "permission",
        FailureKind::Busy => "busy",
        FailureKind::Internal => "internal",
    };
    let get = |key: &str| {
        let key = format!("dialog.startup_failure.{key}");
        t!(&key, locale = locale).into_owned()
    };
    StartupFailureText {
        heading: get("heading"),
        description: get(&format!("{key}.description")),
        recovery: get(&format!("{key}.recovery")),
        path: get("path"),
        details: get("details"),
        unresolved_path: get("unresolved_path"),
        during: t!("dialog.startup_stage", locale = locale).into_owned(),
        verified_migration_backup: t!("dialog.verified_migration_backup", locale = locale)
            .into_owned(),
    }
}

#[cfg(desktop)]
pub(crate) fn text(kind: FailureKind, locale: &str) -> chimera_crash_reporter::StartupFailureText {
    let key = match kind {
        FailureKind::Directories => "directories",
        FailureKind::MigrationFailed => "migration_failed",
        FailureKind::NewerVersion => "newer_version",
        FailureKind::UserConfig => "user_config",
        FailureKind::CoreRuntimeDirectory => "core_runtime_directory",
        FailureKind::JobsDatabase => "jobs_database",
        FailureKind::WebView2 => "web_view2",
        FailureKind::Logging => "logging",
        FailureKind::StorageLocation => "storage_location",
        FailureKind::Permission => "permission",
        FailureKind::Busy => "busy",
        FailureKind::Internal => "internal",
    };
    let get = |key: &str| {
        let key = format!("dialog.startup_failure.{key}");
        t!(&key, locale = locale).into_owned()
    };
    chimera_crash_reporter::StartupFailureText {
        heading: get("heading"),
        description: get(&format!("{key}.description")),
        recovery: get(&format!("{key}.recovery")),
        path: get("path"),
        details: get("details"),
        open_containing: get("open_containing"),
        open_backups: get("open_backups"),
        open_logs: get("open_logs"),
        copy: get("copy"),
        copied: get("copied"),
        copy_failed: get("copy_failed"),
        open_failed: get("open_failed"),
        exit: get("exit"),
    }
}

#[cfg(all(test, desktop))]
mod tests {
    use super::*;
    use crate::startup_failure::{self, FailureKind, StartupFailure, StartupStage};
    use std::path::PathBuf;

    fn sample() -> Report {
        Report {
            failure: StartupFailure {
                stage: StartupStage::MigrationRun,
                kind: FailureKind::NewerVersion,
                path: Some(PathBuf::from("/isolated/config/profiles.yaml")),
                detail: "future document schema".to_owned(),
                revision: None,
            },
            version: "Chimera test build".to_owned(),
            logs_dir: PathBuf::from("/isolated/logs"),
            backups_dir: None,
        }
    }

    #[test]
    fn reports_structured_stdin_until_eof_without_tauri_or_gui() {
        let json = serde_json::to_vec(&sample()).unwrap();
        let mut shown = false;
        read_and_show(json.as_slice(), None, |received, labels| {
            shown = true;
            assert_eq!(received, sample());
            assert!(!labels.heading.is_empty());
            assert!(received.input().details.contains("future document schema"));
            let message = startup_failure::report_message(&received);
            assert!(message.contains("future document schema"));
            Ok(())
        })
        .unwrap();
        assert!(shown);
    }

    #[test]
    fn rejects_malformed_or_oversized_stdin_without_showing_window() {
        let mut shown = false;
        let invalid = read_and_show(b"{invalid".as_slice(), None, |_, _| {
            shown = true;
            Ok(())
        });
        assert!(invalid.is_err());
        assert!(!shown);
        let oversized = vec![b'x'; MAX_INPUT_BYTES as usize + 1];
        let invalid = read_and_show(oversized.as_slice(), None, |_, _| {
            shown = true;
            Ok(())
        });
        assert!(matches!(invalid, Err(Error::InputTooLarge)));
        assert!(!shown);
    }

    #[test]
    fn reads_to_eof_and_passes_host_language_and_report_to_window() {
        let input = br#"{"failure":{"stage":"jobs","kind":"jobs_database","path":"jobs.redb","detail":"journal failed"},"version":"test version","logs_dir":"logs","backups_dir":null}"#;
        let mut called = false;
        read_and_show(
            input.as_slice(),
            Some(I18nLanguage::SimplifiedChinese),
            |report, labels| {
                called = true;
                assert_eq!(report.failure.kind, FailureKind::JobsDatabase);
                assert_eq!(
                    report.failure.path.unwrap(),
                    std::path::PathBuf::from("jobs.redb")
                );
                assert_eq!(labels.heading, "启动失败");
                assert!(labels.recovery.contains("jobs.redb"));
                Ok(())
            },
        )
        .unwrap();
        assert!(called);
    }
}
