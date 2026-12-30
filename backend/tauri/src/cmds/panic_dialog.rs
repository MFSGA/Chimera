use std::io::{self, Read as _};

use anyhow::{Context as _, bail};
use chimera_config::application::I18nLanguage;

#[cfg(test)]
use crate::panic_reporter::format_report;
use crate::{
    consts::BUILD_INFO,
    panic_reporter::{MAX_REPORT_BYTES, PanicDetails},
    utils,
};
use chimera_crash_reporter::{CrashReport, ReporterInput, ReporterText, show_report};
use rust_i18n::t;
use sysinfo::System;

pub(crate) fn show(language: Option<I18nLanguage>) -> anyhow::Result<()> {
    let locale = language
        .map(|language| language.as_str())
        .unwrap_or_else(utils::help::detect_system_i18n_key);
    rust_i18n::set_locale(locale);
    read_and_show(io::stdin().lock(), |details| {
        let (sender, events) = std::sync::mpsc::channel();
        let report = CrashReport {
            app: format!("{} ({})", BUILD_INFO.pkg_version, BUILD_INFO.commit_hash),
            os: format!(
                "{} {} ({})",
                System::long_os_version().unwrap_or_else(|| "<unknown>".into()),
                System::kernel_version().unwrap_or_default(),
                System::cpu_arch(),
            ),
            panic: details,
        };
        let text = ReporterText {
            manual_heading: t!("dialog.crash_reporter.manual_heading").into_owned(),
            manual_description: t!("dialog.crash_reporter.manual_description").into_owned(),
            collecting: t!("dialog.crash_reporter.collecting").into_owned(),
            steps: [
                t!("dialog.crash_reporter.step_host").into_owned(),
                t!("dialog.crash_reporter.step_webview").into_owned(),
                t!("dialog.crash_reporter.step_core").into_owned(),
                t!("dialog.crash_reporter.step_app_logs").into_owned(),
                t!("dialog.crash_reporter.step_core_logs").into_owned(),
            ],
            ready: t!("dialog.crash_reporter.ready").into_owned(),
            failed: t!("dialog.crash_reporter.failed").into_owned(),
            interrupted: t!("dialog.crash_reporter.interrupted").into_owned(),
            show_in_folder: t!("dialog.crash_reporter.show_in_folder").into_owned(),

            heading: t!("dialog.crash_reporter.heading").into_owned(),
            description: t!("dialog.crash_reporter.description").into_owned(),
            version: t!("dialog.crash_reporter.version").into_owned(),
            system: t!("dialog.crash_reporter.system").into_owned(),
            error: t!("dialog.crash_reporter.error").into_owned(),
            location: t!("dialog.crash_reporter.location").into_owned(),
            backtrace: t!("dialog.crash_reporter.backtrace").into_owned(),
            environment: t!("dialog.crash_reporter.environment").into_owned(),
            copy: t!("dialog.crash_reporter.copy").into_owned(),
            copied: t!("dialog.crash_reporter.copied").into_owned(),
            copy_section: t!("dialog.crash_reporter.copy_section").into_owned(),
            section_copied: t!("dialog.crash_reporter.section_copied").into_owned(),
            copy_failed: t!("dialog.crash_reporter.copy_failed").into_owned(),
            close: t!("dialog.crash_reporter.close").into_owned(),
            report_issue: t!("dialog.crash_reporter.report_issue").into_owned(),
            issue_opened: t!("dialog.crash_reporter.issue_opened").into_owned(),
            open_failed: t!("dialog.crash_reporter.open_failed").into_owned(),
            issue_template: "bug_report.yaml".into(),
        };
        let input = ReporterInput::Crash(report);
        if let Ok(paths) = crate::host_paths::current() {
            let around = (input.head(), input.tail());
            let parent_pid = match &input {
                ReporterInput::Crash(report) => report.panic.parent_pid,
                _ => 0,
            };
            std::thread::spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build();
                let Ok(runtime) = runtime else {
                    return;
                };
                let _guard = runtime.enter();
                utils::collect::diagnose(
                    &paths,
                    None,
                    Default::default(),
                    around,
                    parent_pid,
                    true,
                    |event| {
                        let _ = sender.send(event);
                    },
                );
            });
        } else {
            drop(sender);
        }
        let fallback = input.text();
        if let Err(error) = show_report(input, &text, events) {
            tracing::error!(?error, "Failed to show the crash reporter");
            let report = fallback;
            let lines: Vec<_> = report.lines().collect();
            let mut message = lines
                .iter()
                .take(40)
                .copied()
                .collect::<Vec<_>>()
                .join("\n");
            if lines.len() > 40 {
                message.push_str(&format!("\n… ({} more lines)", lines.len() - 40));
            }
            utils::dialog::panic_dialog(&message);
        }
        Ok(())
    })
}

/// An injectable presentation boundary mirrors the upstream parser and
/// keeps malformed input from creating a GUI or touching user data.
fn read_and_show(
    mut input: impl io::Read,
    show: impl FnOnce(PanicDetails) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let mut json = Vec::new();
    input
        .by_ref()
        .take(MAX_REPORT_BYTES + 1)
        .read_to_end(&mut json)
        .context("failed to read panic report from stdin")?;
    if json.len() as u64 > MAX_REPORT_BYTES {
        bail!("panic report exceeds maximum permitted size");
    }
    let details: PanicDetails =
        serde_json::from_slice(&json).context("failed to decode panic details")?;
    show(details)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_upstream_panic_detail_wire_without_starting_gui() {
        let report = PanicDetails {
            parent_pid: 32,
            payload: Some("unexpected state".into()),
            location: Some("src/main.rs:20".into()),
            backtrace: "0: 0x123".into(),
        };
        let wire = br#"{"parent_pid":32,"payload":"unexpected state","location":"src/main.rs:20","backtrace":"0: 0x123"}"#;
        let encoded = crate::panic_reporter::encode_report(&report).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&encoded).unwrap(),
            serde_json::from_slice::<serde_json::Value>(wire).unwrap()
        );
        read_and_show(wire.as_slice(), |decoded| {
            assert_eq!(decoded.parent_pid, 32);
            assert_eq!(decoded.payload.as_deref(), Some("unexpected state"));
            assert_eq!(decoded.location.as_deref(), Some("src/main.rs:20"));
            assert_eq!(decoded.backtrace, "0: 0x123");
            assert!(format_report(&decoded).contains("0: 0x123"));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn the_report_limit_applies_to_encoded_bytes_in_both_directions() {
        let mut report = PanicDetails {
            parent_pid: 12,
            payload: Some("多字节".into()),
            location: None,
            backtrace: String::new(),
        };
        let overhead = serde_json::to_vec(&report).unwrap().len();
        report.backtrace = "a".repeat(MAX_REPORT_BYTES as usize - overhead);
        let mut wire = crate::panic_reporter::encode_report(&report).unwrap();
        assert_eq!(wire.len(), MAX_REPORT_BYTES as usize);
        let mut displayed = false;
        read_and_show(wire.as_slice(), |details| {
            assert_eq!(details.payload.as_deref(), Some("多字节"));
            assert_eq!(details.backtrace, report.backtrace);
            displayed = true;
            Ok(())
        })
        .unwrap();
        assert!(displayed);

        report.backtrace.push('a');
        assert!(crate::panic_reporter::encode_report(&report).is_err());
        // A space after the document would still be valid JSON.
        wire.push(b' ');
        let error = read_and_show(wire.as_slice(), |_| {
            panic!("over-limit input reached display")
        })
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "panic report exceeds maximum permitted size"
        );
    }

    #[test]
    fn malformed_and_oversized_panic_reports_fail_before_display() {
        assert!(
            read_and_show(b"invalid".as_slice(), |_| {
                panic!("a malformed input must never display a window");
            })
            .is_err()
        );
        assert!(
            read_and_show(vec![b'x'; MAX_REPORT_BYTES as usize + 1].as_slice(), |_| {
                panic!("oversized input must never display a window");
            })
            .is_err()
        );
    }
}
