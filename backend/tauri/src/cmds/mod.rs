//! Desktop commands that must finish without constructing a Tauri application.

use std::{
    ffi::OsString,
    process::{Command, ExitCode},
};

use chimera_config::application::I18nLanguage;
use chimera_paths::PathResolver;
use clap::{Parser, Subcommand};
use serde::Deserialize as _;
use snafu::ResultExt as _;

pub(crate) mod migrate;
pub(crate) mod panic_dialog;
pub(crate) mod relocate;
pub(crate) mod startup_failed;

/// Internal children run before path discovery, the panic hook or any
/// instance claim. In particular the migration child uses the parent's roots.
pub(crate) fn run_if_asked() -> Option<ExitCode> {
    #[cfg(windows)]
    if let Some(result) = chimera_utils::process::windows_shutdown_helper_entry() {
        return Some(match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Windows core shutdown helper failed: {error}");
                ExitCode::FAILURE
            }
        });
    }

    crate::widget::maybe_run_from_command_line()
        .or_else(crate::panic_reporter::maybe_run_from_command_line)
        .or_else(crate::startup_reporter::maybe_run_from_command_line)
        .or_else(migrate::maybe_run_from_command_line)
        .or_else(crate::migration_child::maybe_run_from_command_line)
}

#[derive(Parser, Debug)]
#[command(name = "clash-chimera", disable_help_flag = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    #[command(hide = true)]
    RelocateStorage(relocate::RelocateOpts),
    /// Wait for the old instance, then start the application with its original arguments.
    Launch {
        #[arg(raw = true)]
        args: Vec<OsString>,
    },
}

#[derive(clap::Parser, Debug)]
#[command(disable_help_flag = true)]
pub(crate) struct ReporterOptions {
    /// Use the parent's application language instead of the OS UI language.
    #[arg(long, value_parser = parse_reporter_language)]
    pub(crate) language: Option<I18nLanguage>,
}

pub(crate) fn reporter_language(
    name: &str,
    legacy_flag: &str,
    mut args: impl Iterator<Item = OsString>,
) -> Option<Result<Option<I18nLanguage>, ()>> {
    let command = args.next()?;
    // Keep the original child invocation strict for older launchers.
    if command == legacy_flag {
        return Some(args.next().is_none().then_some(None).ok_or(()));
    }
    if command != name {
        return None;
    }
    Some(
        ReporterOptions::try_parse_from(std::iter::once(command).chain(args))
            .map(|options| options.language)
            .map_err(|_| ()),
    )
}

fn parse_reporter_language(value: &str) -> Result<I18nLanguage, serde::de::value::Error> {
    I18nLanguage::deserialize(serde::de::value::StrDeserializer::new(value))
}

#[derive(Debug, snafu::Snafu)]
pub(crate) enum Error {
    // Never include the raw arguments in diagnostics: a URL may hold a secret.
    #[snafu(display("invalid application relaunch command"))]
    InvalidLaunch,
    #[snafu(display("storage relocation requires matching startup paths"))]
    InvalidRelocation,
    #[snafu(display("failed to resolve the current application"))]
    CurrentExe { source: std::io::Error },
    #[snafu(display("failed to relaunch the application"))]
    Relaunch { source: std::io::Error },
}

fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Option<Cli>, Error> {
    // Leave OS-specific launch flags and unknown arguments to the GUI.
    let Some(exe) = args.next() else {
        return Ok(None);
    };
    let Some(command) = args
        .next()
        .filter(|arg| arg == "launch" || arg == "relocate-storage")
    else {
        return Ok(None);
    };
    Cli::try_parse_from([exe, command].into_iter().chain(args))
        .map(Some)
        .map_err(|_| Error::InvalidLaunch)
}

pub fn parse(paths: &PathResolver) -> Result<bool, Error> {
    let Some(cli) = parse_args(std::env::args_os())? else {
        return Ok(false);
    };
    dispatch(cli, paths)?;
    Ok(true)
}

fn dispatch(cli: Cli, paths: &PathResolver) -> Result<(), Error> {
    match cli.command {
        Commands::RelocateStorage(opts) => {
            if cfg!(feature = "e2e") || !opts.matches_parent(paths) {
                return Err(Error::InvalidRelocation);
            }
            relocate::parse(&opts, paths);
        }
        Commands::Launch { args } => {
            // Drop the transient claim before spawning. On timeout the new GUI
            // negotiates with the previous owner through instance::acquire.
            if !cfg!(feature = "e2e")
                && let Err(error) = chimera_utils::runtime::get_runtime_handle().block_on(
                    crate::desktop::instance::wait_for_release(
                        crate::host_paths::INSTANCE_NAMESPACE,
                        paths.app_config_dir().as_std_path(),
                        Some(std::time::Duration::from_secs(5)),
                    ),
                )
            {
                eprintln!("{}", snafu::Report::from_error(&error));
            }
            let path =
                tauri::process::current_binary(&tauri::Env::default()).context(CurrentExeSnafu)?;
            #[allow(clippy::zombie_processes)]
            Command::new(path)
                .args(args)
                .spawn()
                .context(RelaunchSnafu)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Option<Cli>, Error> {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn restart_strips_exactly_one_envelope_and_forwards_the_original_arguments() {
        for original in [
            &[][..],
            &["chimera://install-config?url=https%3A%2F%2Fexample.invalid"],
            &["--flag", "space in path", "--", "launch"],
        ] {
            let argv = std::iter::once(OsString::from("chimera"))
                .chain(original.iter().map(OsString::from));
            let relaunch = crate::utils::exit::relaunch_args(argv).collect::<Vec<_>>();
            assert_eq!(relaunch, [&["launch", "--"][..], original].concat());
            let child = std::iter::once(OsString::from("chimera")).chain(relaunch);
            let Commands::Launch { args } = parse_args(child).unwrap().unwrap().command else {
                panic!("expected launch")
            };
            assert_eq!(args, original);
        }
    }

    #[test]
    fn ordinary_invocations_pass_through_but_invalid_relaunches_do_not_open_a_gui() {
        for args in [
            &["chimera"][..],
            &["chimera", "-psn_0"],
            &["chimera", "chimera://open"],
        ] {
            assert!(parse(args).unwrap().is_none());
        }
        assert!(matches!(
            parse(&["chimera", "launch", "--unexpected"]),
            Err(Error::InvalidLaunch)
        ));
    }
}
