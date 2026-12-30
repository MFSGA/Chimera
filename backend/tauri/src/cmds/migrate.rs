//! Startup-only subset of the upstream migration command. Resolve neither
//! root here: the primary already selected and claimed the post-relocation pair.
use crate::migration_child::{execute_to_file, parse_child_arguments};
use clap::Parser;
use std::{ffi::OsString, process::ExitCode};

#[derive(Debug, Parser)]
#[command(name = "migrate", disable_help_flag = true)]
pub struct MigrateOpts {
    /// Write a structured failure report for the startup parent.
    #[arg(long, hide = true)]
    result_file: std::path::PathBuf,
}

pub(super) fn maybe_run_from_command_line() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "migrate" {
        return None;
    }
    Some(parse(args).unwrap_or_else(|| {
        eprintln!("invalid migration child invocation");
        ExitCode::FAILURE
    }))
}

pub(crate) fn parse(args: impl IntoIterator<Item = OsString>) -> Option<ExitCode> {
    let args =
        MigrateOpts::try_parse_from(std::iter::once(OsString::from("migrate")).chain(args)).ok()?;
    let result = std::env::var_os("CHIMERA_MIGRATION_RESULT")?;
    if result != args.result_file.as_os_str() {
        return None;
    }
    let (paths, result) = parse_child_arguments(vec![
        std::env::var_os("CHIMERA_MIGRATION_CONFIG")?,
        std::env::var_os("CHIMERA_MIGRATION_DATA")?,
        result,
    ])
    .ok()?;
    Some(execute_to_file(&paths, &result))
}
