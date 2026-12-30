use chimera_paths::PathResolver;
use std::{fs, path::Path, path::PathBuf};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Write},
    process::{Child, Command, ExitStatus},
    sync::Arc,
    thread::JoinHandle,
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri::utils::platform::current_exe;

use anyhow::Result;
use chimera_migration::modules::profiles::ProfilesFormat;
use chimera_persistence::format::Format;
use serde::Serialize;

use crate::{
    config::{chimera::IVerge, clash::IClashTemp},
    utils::path::PathResolver as LegacyPathResolver,
};

pub(crate) mod logging;
#[cfg(desktop)]
pub(crate) mod relocation;

#[derive(Debug, snafu::Snafu)]
pub(crate) enum Error {
    #[snafu(display("failed to locate the executable"))]
    LocateExecutable { source: std::io::Error },
    #[snafu(display("failed to canonicalize executable"))]
    CanonicalizeExecutable { source: std::io::Error },
    #[snafu(display("failed to open migration stdout pipe"))]
    OpenStdoutPipe { source: std::io::Error },
    #[snafu(display("failed to open migration stderr pipe"))]
    OpenStderrPipe { source: std::io::Error },
    #[snafu(display("failed to spawn migration child"))]
    SpawnMigration { source: std::io::Error },
    #[snafu(display("failed to wait for migration child"))]
    WaitMigration { source: std::io::Error },
    // The existing Format port returns anyhow; do not erase or reformat that source.
    #[snafu(display("failed to serialize initial profiles"))]
    SerializeProfiles { source: anyhow::Error },
    #[snafu(display("failed to save initial profiles {}", path.display()))]
    SaveProfiles {
        path: PathBuf,
        source: anyhow::Error,
    },
}

/// The migration-only child must finish before logging reads preferences,
/// defaults change the baseline, or any runtime owner opens the databases.
pub(crate) fn run_pending_migrations(
    paths: &PathResolver,
    capture: &parking_lot::Mutex<Option<crate::startup_failure::Report>>,
) -> Result<Option<crate::core::backup::BackupInfo>> {
    let legacy = LegacyPathResolver::from(paths);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return migrate_in_process(&legacy, capture);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        use snafu::ResultExt as _;
        let current_exe = current_exe().context(LocateExecutableSnafu)?;
        let current_exe = dunce::canonicalize(current_exe).context(CanonicalizeExecutableSnafu)?;
        let log_path = paths.migration_log_path().into_std_path_buf();
        let file = open_migration_log(&log_path).inspect_err(|error| {
            let mut report = crate::startup_failure::Report::from_error(
                error.as_ref(),
                crate::startup_failure::StartupStage::MigrationPrepare,
                &legacy,
            );
            report.failure.kind = crate::startup_failure::FailureKind::Logging;
            report.failure.path = Some(log_path.clone());
            *capture.lock() = Some(report);
        })?;
        let mut command = Command::new(current_exe);
        crate::migration_child::run_with_spawn(&legacy, capture, file, |result_path, log| {
            command
                .env("CHIMERA_MIGRATION_CONFIG", legacy.app_config_dir())
                .env("CHIMERA_MIGRATION_DATA", legacy.app_data_dir())
                .env("CHIMERA_MIGRATION_RESULT", result_path)
                .arg("migrate")
                .arg("--result-file")
                .arg(result_path);
            run_migration_command(command, log.try_clone()?)
        })
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn run_migration_command(
    mut command: Command,
    file: File,
) -> anyhow::Result<ExitStatus> {
    use snafu::ResultExt as _;
    let file = Arc::new(parking_lot::Mutex::new(file));
    let (stdout_reader, stdout_writer) = os_pipe::pipe().context(OpenStdoutPipeSnafu)?;
    let (stderr_reader, stderr_writer) = os_pipe::pipe().context(OpenStderrPipeSnafu)?;
    let mut child = command
        .stdin(std::process::Stdio::null())
        .stderr(stderr_writer)
        .stdout(stdout_writer)
        .spawn()
        .context(SpawnMigrationSnafu)?;
    // Command owns the parent's write handles until dropped; readers need them closed for EOF.
    drop(command);
    // Keep diagnostics as bytes in the private log. The outcome adapter
    // reads a bounded excerpt only if no valid result was returned.
    let [stdout_thread, stderr_thread] = [stdout_reader, stderr_reader].map(|pipe| {
        let file = file.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(pipe);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) => break,
                    Ok(_) => {
                        let _ = file.lock().write_all(&buf);
                    }
                    Err(e) => {
                        eprintln!("failed to read migration output: {e:?}");
                        break;
                    }
                }
            }
        })
    });
    let result = wait_for_migration_output(&mut child, [stdout_thread, stderr_thread]);
    Ok(result.context(WaitMigrationSnafu)?)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn wait_for_migration_output(
    child: &mut Child,
    readers: [JoinHandle<()>; 2],
) -> io::Result<ExitStatus> {
    let result = child.wait();
    // Join both readers before returning or resuming a reader's panic.
    let reader_results = readers.map(JoinHandle::join);
    for result in reader_results {
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }
    result
}

/// Persist a private, empty log before spawning. Truncating the previous
/// inode in place could also truncate a linked user file.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn open_migration_log(path: &Path) -> Result<fs::File> {
    use anyhow::Context as _;
    chimera_migration::fs::validate_destination(path)?;
    let dir = path.parent().context("missing migration log directory")?;
    tempfile::NamedTempFile::new_in(dir)?
        .persist(path)
        .map_err(|err| err.error)
        .with_context(|| format!("failed to open migration log {}", path.display()))
}

#[cfg(any(test, target_os = "android", target_os = "ios"))]
pub(crate) fn migrate_in_process(
    paths: &LegacyPathResolver,
    capture: &parking_lot::Mutex<Option<crate::startup_failure::Report>>,
) -> anyhow::Result<Option<crate::core::backup::BackupInfo>> {
    use anyhow::Context as _;
    let mut migrations = crate::startup_failure::report_boundary_with_backup_and_capture(
        crate::core::migration::Runner::with_paths(paths.clone(), false)
            .context("failed to setup config migrations"),
        crate::startup_failure::StartupStage::MigrationPrepare,
        paths,
        None,
        Some(capture),
    )?;
    crate::startup_failure::report_boundary_with_backup_and_capture(
        migrations
            .run_pending()
            .context("failed to run config migrations before client setup"),
        crate::startup_failure::StartupStage::MigrationRun,
        paths,
        migrations.backup_info(),
        Some(capture),
    )?;
    Ok(migrations.backup_info().cloned())
}

/// Initialize missing documents only after the migration has committed.
pub(crate) fn init_config(paths: &PathResolver) -> Result<()> {
    use snafu::ResultExt as _;
    anyhow::Context::context(
        fs::create_dir_all(paths.app_profiles_dir()),
        "failed to create profiles directory",
    )?;
    let path = paths.profiles_path();
    if !anyhow::Context::with_context(
        crate::core::corrupt::config_node_exists(path.as_std_path()),
        || format!("failed to inspect startup config {path}"),
    )? {
        // Stamped like every later write, since the app refuses to load
        // an unstamped profiles.yaml.
        let mut content = Vec::new();
        ProfilesFormat::default()
            .serialize(
                &mut content,
                &chimera_config::profile::Profiles::default(),
                Some("# Clash Chimera"),
            )
            .context(SerializeProfilesSnafu)?;
        save_default(path.as_std_path(), &content).context(SaveProfilesSnafu {
            path: path.as_std_path(),
        })?;
    } else {
        // An existing, readable link is a supported input. A missing target
        // or directory must never be mistaken for an initialized document.
        let meta = anyhow::Context::with_context(fs::metadata(&path), || {
            format!("failed to inspect startup config {path}")
        })?;
        anyhow::ensure!(meta.is_file(), "expected a profiles file at {path}");
    }

    init_legacy_config(paths)
}

fn init_legacy_config(paths: &PathResolver) -> Result<()> {
    // The legacy projection still reads these two files. Keep its templates
    // out of the typed migration baseline and the original backup.
    initialize_default_yaml(
        paths.clash_guard_overrides_path().as_std_path(),
        &IClashTemp::template().0,
    )?;
    initialize_default_yaml(
        paths.chimera_config_path().as_std_path(),
        &IVerge::template(),
    )
}

fn save_default(path: &Path, bytes: &[u8]) -> Result<()> {
    use anyhow::Context as _;
    use atomicwrites::{AtomicFile, OverwriteBehavior};
    use std::io::Write as _;
    AtomicFile::new(path, OverwriteBehavior::DisallowOverwrite)
        .write(|file| file.write_all(bytes))
        .with_context(|| format!("failed to create startup config {}", path.display()))
}

/// A dangling symlink is an existing config node, not an empty installation.
/// Defaults run *after* typed migration and must never erase links or evidence.
fn initialize_default_yaml<T: Serialize>(path: &Path, template: &T) -> Result<()> {
    use anyhow::Context as _;
    if !crate::core::corrupt::config_node_exists(path)
        .with_context(|| format!("failed to inspect startup config {}", path.display()))?
    {
        let yaml = serde_yaml::to_string(template)?;
        save_default(path, format!("# Clash Chimera\n\n{yaml}").as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;

/// The bundled `resources` directory, which only Tauri can locate.
pub fn bundled_resources_dir(manager: &impl tauri::Manager<tauri::Wry>) -> tauri::Result<PathBuf> {
    Ok(manager.path().resource_dir()?.join("resources"))
}

/// Initialize app resources after Tauri setup, using the already-resolved data root.
pub fn init_resources(app_dir: &Path, res_dir: Option<&Path>) -> Result<()> {
    let res_dir = res_dir.ok_or_else(|| anyhow::anyhow!("failed to locate bundled resources"))?;

    if !app_dir.exists() {
        let _ = fs::create_dir_all(app_dir);
    }
    if !res_dir.exists() {
        let _ = fs::create_dir_all(res_dir);
    }

    #[cfg(target_os = "windows")]
    let file_list = ["Country.mmdb", "geoip.dat", "geosite.dat", "wintun.dll"];
    #[cfg(not(target_os = "windows"))]
    let file_list = ["Country.mmdb", "geoip.dat", "geosite.dat"];

    // copy the resource file
    // if the source file is newer than the destination file, copy it over
    for file in file_list.iter() {
        let src_path = res_dir.join(file);
        let dest_path = app_dir.join(file);

        let handle_copy = || {
            match fs::copy(&src_path, &dest_path) {
                Ok(_) => log::debug!(target: "app", "resources copied '{file}'"),
                Err(err) => {
                    log::error!(target: "app", "failed to copy resources '{file}', {err:?}")
                }
            };
        };

        if src_path.exists() && !dest_path.exists() {
            handle_copy();
            continue;
        }

        let src_modified = fs::metadata(&src_path).and_then(|m| m.modified());
        let dest_modified = fs::metadata(&dest_path).and_then(|m| m.modified());

        match (src_modified, dest_modified) {
            (Ok(src_modified), Ok(dest_modified)) => {
                if src_modified > dest_modified {
                    handle_copy();
                } else {
                    log::debug!(target: "app", "skipping resource copy '{file}'");
                }
            }
            _ => {
                log::debug!(target: "app", "failed to get modified '{file}'");
                handle_copy();
            }
        };
    }

    Ok(())
}

/// initialize service resources
/// after tauri setup
#[tracing::instrument(skip(client))]
pub async fn init_service(client: crate::client::ChimeraClient) -> Result<()> {
    use anyhow::Context as _;
    tracing::debug!("init services");
    let check_service_update = client
        .get_app_config()
        .context("failed to read typed Service Mode preference during startup")?
        .enable_service_mode;
    if check_service_update {
        match crate::core::service::control::probe_service_status().await {
            Ok(status) => {
                tracing::info!("service mode is enabled and service is running, do a update check");
                let service_version = status.server.as_ref().and_then(|info| {
                    chimera_core::service::compat::parse_service_version(info.version.as_ref())
                });
                let app_version =
                    chimera_core::service::compat::parse_service_version(status.version.as_ref());
                match (service_version, app_version) {
                    (Some(server_ver), Some(app_ver)) if app_ver > server_ver => {
                        tracing::info!(
                            "client service ver is newer than exist one, do service update"
                        );
                        if let Err(error) =
                            crate::core::service::update_service_for_startup(&client).await
                        {
                            log::error!(target: "app", "failed to update service: {error:?}");
                        }
                    }
                    (Some(_), Some(_)) => {}
                    _ => tracing::warn!(
                        "service version not comparable; skipping the auto-update check"
                    ),
                }
            }
            Err(error) => {
                log::error!(target: "app", "failed to get service status: {error:?}");
            }
        }
    }
    crate::core::service::init_service(client).await?;
    Ok(())
}
