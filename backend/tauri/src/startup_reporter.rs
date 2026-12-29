//! Standalone startup-failure reporter entry, modelled on ref's
//! `cmds/startup_failed.rs`. A reporter process reads a structured JSON
//! report until EOF and displays it without constructing Tauri owners.
use std::{
    ffi::{OsStr, OsString},
    io::Write as _,
    process::{Command, ExitCode, Stdio},
};

use anyhow::{Context as _, bail};

use chimera_config::application::I18nLanguage;
use clap::Parser as _;

use crate::{
    cmds::{
        ReporterOptions,
        startup_failed::{self, MAX_INPUT_BYTES},
    },
    startup_failure::Report,
};

const REPORTER_FLAG: &str = "--chimera-internal-startup-failed";
const STARTUP_FAILED: &str = "startup-failed";

/// This dispatch must run before path discovery, and hence before the
/// Tauri application, single-instance hook, windows or client are started.
pub fn maybe_run_from_command_line() -> Option<ExitCode> {
    let language = match reporter_language(std::env::args_os().skip(1))? {
        Ok(language) => language,
        Err(()) => {
            eprintln!("invalid startup failure reporter arguments");
            return Some(ExitCode::FAILURE);
        }
    };
    Some(match startup_failed::show(language) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("failed to display Chimera startup failure: {error:#}");
            ExitCode::FAILURE
        }
    })
}

fn reporter_language(
    mut args: impl Iterator<Item = OsString>,
) -> Option<Result<Option<I18nLanguage>, ()>> {
    let command = args.next()?;
    // Keep the original child invocation strict for older launchers.
    if command == OsStr::new(REPORTER_FLAG) {
        return Some(args.next().is_none().then_some(None).ok_or(()));
    }
    if command != OsStr::new(STARTUP_FAILED) {
        return None;
    }
    Some(
        ReporterOptions::try_parse_from(std::iter::once(command).chain(args))
            .map(|options| options.language)
            .map_err(|_| ()),
    )
}

/// Wait until the independent reporter dialog is dismissed, as upstream does.
/// Close stdin before waiting or the child will wait forever for EOF. This
/// process never relaunches migration or opens application databases.
pub(crate) fn show_in_subprocess(report: &Report) -> anyhow::Result<()> {
    let payload = serde_json::to_vec(report).context("failed to encode startup failure")?;
    if payload.len() as u64 > MAX_INPUT_BYTES {
        bail!("startup failure report exceeds the maximum permitted size");
    }
    let exe = std::env::current_exe().context("failed to locate reporter executable")?;
    let mut child = Command::new(exe)
        .args([STARTUP_FAILED, "--language", rust_i18n::locale().as_ref()])
        .stdin(Stdio::piped())
        .spawn()
        .context("failed to spawn startup failure reporter")?;
    let write_result = (|| -> anyhow::Result<()> {
        let mut input = child
            .stdin
            .take()
            .context("startup failure reporter stdin was not piped")?;
        input
            .write_all(&payload)
            .context("failed to transmit startup failure report")
    })();
    // `stdin` is dropped by the closure before waiting for the child.
    let status = child
        .wait()
        .context("failed to wait for startup reporter")?;
    write_result?;
    if !status.success() {
        bail!("startup reporter exited with {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_reporter_accepts_host_languages_and_preserves_the_original_flag() {
        let parse = |args: &[&str]| reporter_language(args.iter().map(OsString::from));
        assert_eq!(parse(&[REPORTER_FLAG]), Some(Ok(None)));
        assert_eq!(parse(&[REPORTER_FLAG, "extra"]), Some(Err(())));
        assert_eq!(parse(&["launch", "--", STARTUP_FAILED]), None);
        assert_eq!(parse(&[STARTUP_FAILED]), Some(Ok(None)));
        assert_eq!(
            parse(&[STARTUP_FAILED, "--language", "invalid"]),
            Some(Err(()))
        );
        for (locale, expected) in [
            ("en", I18nLanguage::English),
            ("ja", I18nLanguage::Japanese),
            ("ko", I18nLanguage::Korean),
            ("ru", I18nLanguage::Russian),
            ("zh-cn", I18nLanguage::SimplifiedChinese),
            ("zh-tw", I18nLanguage::TraditionalChinese),
            ("zh-CN", I18nLanguage::SimplifiedChinese),
        ] {
            assert_eq!(
                parse(&[STARTUP_FAILED, "--language", locale]),
                Some(Ok(Some(expected)))
            );
        }
    }
}
