use std::{fs, path::Path, path::PathBuf};

use anyhow::{Context as _, Result};
use chimera_migration::modules::profiles::ProfilesFormat;
use chimera_persistence::format::Format;
use serde::Serialize;

use crate::{
    config::{chimera::IVerge, clash::IClashTemp},
    utils::path::PathResolver,
};

pub(crate) mod logging;
pub use logging::refresh_logger;

/// The migration-only child must finish before logging reads preferences,
/// defaults change the baseline, or any runtime owner opens the databases.
pub(crate) fn run_pending_migrations(
    paths: &chimera_paths::PathResolver,
    capture: &parking_lot::Mutex<Option<crate::startup_failure::Report>>,
) -> Result<Option<crate::core::backup::BackupInfo>> {
    let legacy = PathResolver::from(paths);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return migrate_in_process(&legacy, capture);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let path = paths.migration_log_path().into_std_path_buf();
        let file = open_migration_log(&path).inspect_err(|error| {
            let mut report = crate::startup_failure::Report::from_error(
                error.as_ref(),
                crate::startup_failure::StartupStage::MigrationPrepare,
                &legacy,
            );
            report.failure.kind = crate::startup_failure::FailureKind::Logging;
            report.failure.path = Some(path.clone());
            *capture.lock() = Some(report);
        })?;
        crate::migration_child::run_subprocess(&legacy, file, capture)
    }
}

/// Persist a private, empty log before spawning. Truncating the previous
/// inode in place could also truncate a linked user file.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn open_migration_log(path: &Path) -> Result<fs::File> {
    chimera_migration::fs::validate_destination(path)?;
    let dir = path.parent().context("missing migration log directory")?;
    tempfile::NamedTempFile::new_in(dir)?
        .persist(path)
        .map_err(|err| err.error)
        .with_context(|| format!("failed to open migration log {}", path.display()))
}

#[cfg(any(test, target_os = "android", target_os = "ios"))]
pub(crate) fn migrate_in_process(
    paths: &PathResolver,
    capture: &parking_lot::Mutex<Option<crate::startup_failure::Report>>,
) -> anyhow::Result<Option<crate::core::backup::BackupInfo>> {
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
pub(crate) fn init_config(paths: &chimera_paths::PathResolver) -> Result<()> {
    fs::create_dir_all(paths.app_profiles_dir()).context("failed to create profiles directory")?;
    let path = paths.profiles_path();
    if !crate::core::corrupt::config_node_exists(path.as_std_path())
        .with_context(|| format!("failed to inspect startup config {path}"))?
    {
        let mut content = Vec::new();
        ProfilesFormat::default()
            .serialize(
                &mut content,
                &chimera_config::profile::Profiles::default(),
                Some("# Clash Chimera"),
            )
            .context("failed to serialize default profiles")?;
        save_default(path.as_std_path(), &content)?;
    } else {
        // An existing, readable link is a supported input. A missing target
        // or directory must never be mistaken for an initialized document.
        let meta = fs::metadata(&path)
            .with_context(|| format!("failed to inspect startup config {path}"))?;
        anyhow::ensure!(meta.is_file(), "expected a profiles file at {path}");
    }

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
    use atomicwrites::{AtomicFile, OverwriteBehavior};
    use std::io::Write as _;
    AtomicFile::new(path, OverwriteBehavior::DisallowOverwrite)
        .write(|file| file.write_all(bytes))
        .with_context(|| format!("failed to create startup config {}", path.display()))
}

/// A dangling symlink is an existing config node, not an empty installation.
/// Defaults run *after* typed migration and must never erase links or evidence.
fn initialize_default_yaml<T: Serialize>(path: &Path, template: &T) -> Result<()> {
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
