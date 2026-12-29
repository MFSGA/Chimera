//! GUI package inputs for the frontend-independent directory resolver.
use camino::Utf8PathBuf;
use chimera_paths::InstallDirError;
#[cfg(feature = "e2e")]
use chimera_paths::Root;
use chimera_paths::{DiscoverError, PathResolver};
#[cfg(not(feature = "e2e"))]
use chimera_paths::{HostInputs, StorageEnvironment};
#[cfg(not(feature = "e2e"))]
use std::collections::BTreeMap;
use std::sync::Arc;

#[cfg(not(feature = "verge-dev"))]
pub(crate) const APP_NAME: &str = "clash-chimera";
#[cfg(feature = "verge-dev")]
pub(crate) const APP_NAME: &str = "clash-chimera-dev";

/// The single-instance endpoints of this build, apart from the other build's.
#[cfg(all(desktop, not(feature = "verge-dev")))]
pub(crate) const INSTANCE_NAMESPACE: chimera_single_instance::endpoint::Namespace =
    chimera_single_instance::endpoint::Namespace::new("clash-chimera-instance");
#[cfg(all(desktop, feature = "verge-dev"))]
pub(crate) const INSTANCE_NAMESPACE: chimera_single_instance::endpoint::Namespace =
    chimera_single_instance::endpoint::Namespace::new("clash-chimera-dev-instance");

// Legacy callers cannot receive a Tauri state handle. Share the resolver
// selected by this process even if the location file changes while it runs.
static STARTUP_PATHS: std::sync::OnceLock<PathResolver> = std::sync::OnceLock::new();

pub(crate) fn install(paths: &PathResolver) {
    STARTUP_PATHS
        .set(paths.clone())
        .expect("startup paths already installed");
}

pub(crate) fn current() -> Result<PathResolver, DiscoverError> {
    #[cfg(not(test))]
    let fallback = discover;
    #[cfg(test)]
    let fallback = test_paths;
    STARTUP_PATHS.get().cloned().map_or_else(fallback, Ok)
}

// Legacy test clients still use the process facade for compatibility files.
// Never discover the user's directories, even if environment overrides exist.
// A multithreaded test that requires shared files must inject its own resolver.
#[cfg(test)]
fn test_paths() -> Result<PathResolver, DiscoverError> {
    thread_local! {
        static ROOT: tempfile::TempDir = tempfile::tempdir().expect("private desktop test root");
    }
    ROOT.with(|directory| {
        let root = Utf8PathBuf::from_path_buf(directory.path().to_owned()).map_err(|path| {
            DiscoverError::NotUtf8 {
                root: chimera_paths::Root::Config,
                path,
            }
        })?;
        Ok(PathResolver::with_base_dirs_and_install_dir(
            root.join("config"),
            root.join("data"),
            executable_install_dir(),
        ))
    })
}

/// Collects the host inputs once and resolves the process's directories from them. `run()`
/// calls this once and passes the resolver down.
#[cfg(feature = "e2e")]
pub fn discover() -> Result<PathResolver, DiscoverError> {
    // Fail closed if the E2E runner omits either isolated root: never read or
    // write the user's real configuration from a test executable.
    e2e_roots()
}

fn executable_install_dir() -> Result<Utf8PathBuf, InstallDirError> {
    tauri::utils::platform::current_exe()
        .map_err(|error| InstallDirError::Executable {
            source: Arc::new(error),
        })
        .and_then(|executable| chimera_paths::installation_dir(&executable))
}

#[cfg(not(feature = "e2e"))]
pub fn discover() -> Result<PathResolver, DiscoverError> {
    let install_dir = executable_install_dir();
    // Only Windows has a portable layout. The marker is a package property, read from the
    // same install dir the resolver is given.
    #[cfg(windows)]
    let portable = install_dir
        .as_ref()
        .is_ok_and(|dir| crate::bundle::is_portable(dir.as_std_path()));
    #[cfg(not(windows))]
    let portable = false;
    PathResolver::discover(HostInputs {
        app_name: APP_NAME.to_owned(),
        install_dir,
        portable,
        development_binaries: development_binaries(),
        environment: StorageEnvironment::from_process(APP_NAME),
    })
}

#[cfg(feature = "e2e")]
fn e2e_roots() -> Result<PathResolver, DiscoverError> {
    e2e_roots_for(
        std::env::var_os("CHIMERA_E2E_CONFIG_DIR"),
        std::env::var_os("CHIMERA_E2E_DATA_DIR"),
        executable_install_dir(),
    )
}

/// Pure converter for test isolation, without changing process environment.
#[cfg(feature = "e2e")]
fn e2e_roots_for(
    config: Option<std::ffi::OsString>,
    data: Option<std::ffi::OsString>,
    install_dir: Result<Utf8PathBuf, InstallDirError>,
) -> Result<PathResolver, DiscoverError> {
    let (config, data) = match (config, data) {
        (Some(config), Some(data)) => (config, data),
        (None, _) => return Err(DiscoverError::MissingE2ERoot { root: Root::Config }),
        (_, None) => return Err(DiscoverError::MissingE2ERoot { root: Root::Data }),
    };
    let config =
        Utf8PathBuf::from_path_buf(config.into()).map_err(|path| DiscoverError::NotUtf8 {
            root: Root::Config,
            path,
        })?;
    let data = Utf8PathBuf::from_path_buf(data.into()).map_err(|path| DiscoverError::NotUtf8 {
        root: Root::Data,
        path,
    })?;
    Ok(PathResolver::with_base_dirs_and_install_dir(
        config,
        data,
        install_dir,
    ))
}

// Exercise the implicit legacy lookup with conflicting, parent-owned
// environment roots. No test here may look up or change an installed app.
#[cfg(all(test, desktop))]
#[tokio::test]
async fn uninstalled_legacy_paths_are_private_to_each_test_thread() {
    use crate::{desktop::test_process, utils::dirs};

    const CASE: &str = "host_paths::uninstalled_legacy_paths_are_private_to_each_test_thread";
    const MARKER: &str = "legacy paths isolated";
    let Some(mode) = test_process::mode(CASE) else {
        test_process::run(CASE, "paths", 0, MARKER).await;
        return;
    };
    assert_eq!(mode, "paths");
    let workers = ["first", "second"].map(|value| {
        std::thread::spawn(move || {
            let paths = current().unwrap();
            let config = paths.app_config_dir().as_std_path();
            let data = paths.app_data_dir().as_std_path();
            let root = std::env::temp_dir();
            for (path, name) in [(config, "config"), (data, "data")] {
                assert!(path.starts_with(&root));
                assert_ne!(path, root.join(name));
            }
            assert_ne!(config, data);
            let profiles = dirs::app_profiles_dir().unwrap();
            let logs = dirs::app_logs_dir().unwrap();
            assert_eq!(profiles, config.join("profiles"));
            assert_eq!(logs, data.join("logs"));
            for directory in [profiles, logs] {
                let file = directory.join("fixture");
                assert!(!file.try_exists().unwrap());
                std::fs::write(&file, value).unwrap();
                assert_eq!(std::fs::read_to_string(&file).unwrap(), value);
            }
            (config.to_owned(), data.to_owned())
        })
    });
    let [first, second] = workers.map(|worker| worker.join());
    let (first, second) = (first.unwrap(), second.unwrap());
    assert_ne!(first.0, second.0);
    assert_ne!(first.1, second.1);
    println!("{MARKER}");
}

// Installing the process resolver is irreversible. Keep the process-global
// fixture and its conflicting discovery inputs out of the other tests.
#[cfg(test)]
#[tokio::test]
async fn legacy_consumers_keep_the_installed_pair_for_the_process_lifetime() {
    use crate::utils::{dirs, path};
    const CHILD: &str = "CHIMERA_TEST_STARTUP_ROOT";
    const CASE: &str =
        "host_paths::legacy_consumers_keep_the_installed_pair_for_the_process_lifetime";
    if let Some(root) = std::env::var_os(CHILD) {
        let root = std::path::PathBuf::from(root);
        // Avoid consulting the host registry or location file during a test.
        #[cfg(not(feature = "e2e"))]
        let discovered = {
            let environment = StorageEnvironment::from_process(APP_NAME);
            PathResolver::with_base_dirs(
                environment.config.unwrap().into_string().unwrap().into(),
                environment.data.unwrap().into_string().unwrap().into(),
            )
        };
        #[cfg(feature = "e2e")]
        let discovered = discover().unwrap();
        assert_eq!(
            discovered.app_config_dir().as_std_path(),
            root.join("other-config")
        );
        assert_eq!(
            discovered.app_data_dir().as_std_path(),
            root.join("other-data")
        );
        let selected = PathResolver::with_base_dirs(
            root.join("selected-config").try_into().unwrap(),
            root.join("selected-data").try_into().unwrap(),
        );
        install(&selected);
        let legacy = path::PathResolver::from_env().unwrap();
        assert_eq!(
            legacy.app_config_dir(),
            selected.app_config_dir().as_std_path()
        );
        assert_eq!(legacy.app_data_dir(), selected.app_data_dir().as_std_path());
        assert_eq!(
            dirs::discover_config_dir().unwrap(),
            legacy.app_config_dir()
        );
        assert_eq!(dirs::discover_data_dir().unwrap(), legacy.app_data_dir());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        println!("startup resolver verified");
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let mut command = tokio::process::Command::new(std::env::current_exe().unwrap());
    let root = temp.path();
    command
        .args(["--exact", CASE, "--nocapture"])
        .env(CHILD, root);
    for prefix in ["CLASH_CHIMERA", "CLASH_CHIMERA_DEV", "CHIMERA_E2E"] {
        command
            .env(format!("{prefix}_CONFIG_DIR"), root.join("other-config"))
            .env(format!("{prefix}_DATA_DIR"), root.join("other-data"));
    }
    let output = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        command.kill_on_drop(true).output(),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        output.status.success()
            && String::from_utf8_lossy(&output.stdout).contains("startup resolver verified"),
        "{output:?}"
    );
}

#[cfg(all(test, feature = "e2e"))]
mod tests {
    use super::*;

    #[test]
    fn e2e_directory_overrides_must_be_a_complete_pair() {
        assert!(matches!(
            e2e_roots_for(None, None, Ok("/app".into())),
            Err(DiscoverError::MissingE2ERoot { root: Root::Config })
        ));
        assert!(matches!(
            e2e_roots_for(Some("config".into()), None, Ok("/app".into())),
            Err(DiscoverError::MissingE2ERoot { root: Root::Data })
        ));
        assert!(matches!(
            e2e_roots_for(None, Some("data".into()), Ok("/app".into())),
            Err(DiscoverError::MissingE2ERoot { root: Root::Config })
        ));
    }

    #[test]
    fn e2e_directory_overrides_are_passed_through_without_host_lookup() {
        let temp = tempfile::tempdir().unwrap();
        let config = temp.path().join("isolated-config");
        let data = temp.path().join("isolated-data");
        let paths = e2e_roots_for(
            Some(config.clone().into_os_string()),
            Some(data.clone().into_os_string()),
            Ok("/e2e/install".into()),
        )
        .unwrap();
        assert_eq!(paths.app_config_dir().as_std_path(), config);
        assert_eq!(paths.app_data_dir().as_std_path(), data);
        assert_eq!(
            paths.app_install_dir().unwrap(),
            camino::Utf8Path::new("/e2e/install")
        );
        assert!(!config.exists());
        assert!(!data.exists());
    }

    #[test]
    fn e2e_preserves_actual_executable_dir_without_discovering_host_roots() {
        let expected = executable_install_dir().expect("running test executable has a directory");
        let paths = e2e_roots_for(
            Some("isolated-config".into()),
            Some("isolated-data".into()),
            executable_install_dir(),
        )
        .unwrap();
        assert_eq!(paths.app_install_dir().unwrap(), expected);
        assert_eq!(paths.app_config_dir().as_str(), "isolated-config");
        assert_eq!(paths.app_data_dir().as_str(), "isolated-data");
    }

    #[test]
    fn e2e_install_dir_error_does_not_fall_back_to_real_config_roots() {
        let paths = e2e_roots_for(
            Some("isolated-config".into()),
            Some("isolated-data".into()),
            Err(InstallDirError::Unknown),
        )
        .expect("isolated roots are valid despite an unavailable executable path");
        assert!(matches!(
            paths.app_install_dir(),
            Err(InstallDirError::Unknown)
        ));
        assert_eq!(paths.app_config_dir().as_str(), "isolated-config");
        assert_eq!(paths.app_data_dir().as_str(), "isolated-data");
    }
}

#[cfg(all(debug_assertions, not(feature = "e2e")))]
fn development_binaries() -> BTreeMap<String, Utf8PathBuf> {
    let Ok(triple) = tauri::utils::platform::target_triple() else {
        return BTreeMap::new();
    };
    chimera_utils::core::CoreType::get_supported_cores()
        .iter()
        .map(|core| {
            let name = core.get_executable_name();
            let stem = name
                .strip_suffix(std::env::consts::EXE_SUFFIX)
                .unwrap_or(name);
            let path = Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("sidecar")
                .join(format!("{stem}-{triple}{}", std::env::consts::EXE_SUFFIX));
            (name.to_owned(), path)
        })
        .collect()
}
#[cfg(all(not(debug_assertions), not(feature = "e2e")))]
fn development_binaries() -> BTreeMap<String, Utf8PathBuf> {
    BTreeMap::new()
}
