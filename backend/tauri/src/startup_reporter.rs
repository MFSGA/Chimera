//! Standalone startup-failure reporter entry, modelled on ref's
//! `cmds/startup_failed.rs`. A reporter process reads a structured JSON
//! report until EOF and displays it without constructing Tauri owners.
use crate::cmds::{reporter_language, startup_failed};
use std::process::ExitCode;

const REPORTER_FLAG: &str = "--chimera-internal-startup-failed";
const STARTUP_FAILED: &str = "startup-failed";

/// This dispatch must run before path discovery, and hence before the
/// Tauri application, single-instance hook, windows or client are started.
pub fn maybe_run_from_command_line() -> Option<ExitCode> {
    let language =
        match reporter_language(STARTUP_FAILED, REPORTER_FLAG, std::env::args_os().skip(1))? {
            Ok(language) => language,
            Err(()) => {
                eprintln!("invalid startup failure reporter arguments");
                return Some(ExitCode::FAILURE);
            }
        };
    Some(match startup_failed::show(language) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("failed to display Chimera startup failure: {error}");
            ExitCode::FAILURE
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chimera_config::application::I18nLanguage;
    use std::ffi::OsString;

    #[test]
    fn startup_reporter_accepts_host_languages_and_preserves_the_original_flag() {
        let parse = |args: &[&str]| {
            reporter_language(
                STARTUP_FAILED,
                REPORTER_FLAG,
                args.iter().map(OsString::from),
            )
        };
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
