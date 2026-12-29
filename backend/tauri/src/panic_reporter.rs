//! Isolated panic reporter based on ref's `cmds/panic_dialog.rs` and
//! `nyanpasu-crash-reporter::PanicDetails`. This command does not construct a
//! Tauri App, claim a single instance or open the running app's storage.
use std::{
    io::Write as _,
    process::{Command, ExitCode, Stdio},
};

use anyhow::{Context as _, bail};
use serde::{Deserialize, Serialize};

use crate::cmds::{panic_dialog, reporter_language};

const PANIC_DIALOG: &str = "panic-dialog";
const REPORTER_FLAG: &str = "--chimera-internal-panic-dialog";
pub(crate) const MAX_REPORT_BYTES: u64 = 1024 * 1024;

/// Keep the same fields as the upstream crash reporter protocol.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanicDetails {
    pub parent_pid: u32,
    pub payload: Option<String>,
    pub location: Option<String>,
    pub backtrace: String,
}

/// The CLI must dispatch before path discovery. Reporter processes
/// never install the panic hook or recursively launch another reporter.
pub fn maybe_run_from_command_line() -> Option<ExitCode> {
    let language =
        match reporter_language(PANIC_DIALOG, REPORTER_FLAG, std::env::args_os().skip(1))? {
            Ok(language) => language,
            Err(()) => {
                eprintln!("invalid panic reporter arguments");
                return Some(ExitCode::FAILURE);
            }
        };
    Some(match panic_dialog::show(language) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The JSON decoder's source can contain the submitted field value.
            eprintln!("failed to display Chimera panic: {error}");
            ExitCode::FAILURE
        }
    })
}

pub(crate) fn format_report(details: &PanicDetails) -> String {
    format!(
        "Chimera {} ({}) encountered a fatal panic.\n\nParent PID: {}\nOS: {} / {}\nPayload: {}\nLocation: {}\n\nBacktrace:\n{}",
        crate::consts::BUILD_INFO.pkg_version,
        crate::consts::BUILD_INFO.commit_hash,
        details.parent_pid,
        std::env::consts::OS,
        std::env::consts::ARCH,
        details.payload.as_deref().unwrap_or("<non-string payload>"),
        details.location.as_deref().unwrap_or("<unknown>"),
        details.backtrace,
    )
}

pub(crate) fn encode_report(details: &PanicDetails) -> anyhow::Result<Vec<u8>> {
    let json = serde_json::to_vec(details).context("failed to encode panic details")?;
    if json.len() as u64 > MAX_REPORT_BYTES {
        bail!("panic details exceed maximum permitted size");
    }
    Ok(json)
}

/// A panic hook cannot wait on a GUI process and must not retain its stdin.
/// Synchronous JSON transmission is all we wait for; the independent reporter
/// keeps its own event loop after the panicking parent exits.
#[allow(clippy::zombie_processes)]
pub(crate) fn spawn_from_hook(details: &PanicDetails) -> anyhow::Result<()> {
    let json = encode_report(details)?;
    let exe = tauri::utils::platform::current_exe()
        .context("failed to locate panic reporter executable")?;
    let mut child = Command::new(exe)
        .args([PANIC_DIALOG, "--language", rust_i18n::locale().as_ref()])
        .stdin(Stdio::piped())
        .spawn()
        .context("failed to spawn independent panic reporter")?;
    let mut stdin = child.stdin.take().context("panic reporter stdin missing")?;
    stdin
        .write_all(&json)
        .context("failed to transmit panic details")?;
    drop(stdin); // The child receives EOF before its independent event loop.
    Ok(())
}

/// The main thread cannot hand work back to its own interrupted event loop.
/// A worker must return from its hook so its stack can unwind before the drain.
pub(crate) fn exit_after_panic<R: tauri::Runtime>(
    app_handle: Option<&tauri::AppHandle<R>>,
    on_main_thread: bool,
    report: impl FnOnce() -> anyhow::Result<()>,
    fallback: impl FnOnce(),
    request_exit: impl FnOnce(&tauri::AppHandle<R>, i32),
) {
    if let Err(error) = report() {
        let _ = writeln!(
            std::io::stderr(),
            "cannot spawn independent panic reporter: {error}"
        );
        // A modal dialog here would keep the worker's locks until dismissal.
        if on_main_thread {
            fallback();
        }
    }
    match app_handle {
        Some(app_handle) if on_main_thread => {
            crate::utils::exit::shutdown_on_main_thread(app_handle);
            std::process::exit(1);
        }
        Some(app_handle) => request_exit(app_handle, 1),
        None => std::process::exit(1),
    }
}

#[cfg(test)]
mod tests;
