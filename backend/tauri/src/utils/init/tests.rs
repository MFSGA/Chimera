use super::*;
use crate::config::profile::profiles::Profiles;

#[test]
fn default_config_initialization_uses_only_injected_config_root() {
    let temp = tempfile::tempdir().unwrap();
    let config_dir = temp.path().join("isolated-config");
    let data_dir = temp.path().join("untouched-data");
    let paths = chimera_paths::PathResolver::with_base_dirs(
        config_dir.clone().try_into().unwrap(),
        data_dir.clone().try_into().unwrap(),
    );
    fs::create_dir_all(&config_dir).unwrap();

    init_config(&paths).unwrap();

    assert!(paths.app_profiles_dir().is_dir());
    for path in [
        paths.clash_guard_overrides_path(),
        paths.chimera_config_path(),
        paths.profiles_path(),
    ] {
        assert!(path.is_file(), "startup did not initialize {}", path);
    }
    assert!(
        !data_dir.exists(),
        "defaults must not resolve or create a separate data root"
    );
}

#[test]
fn missing_legacy_file_gets_its_original_default_header() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("chimera-config.yaml");
    initialize_default_yaml(&path, &IVerge::template()).unwrap();
    let actual = std::fs::read_to_string(&path).unwrap();
    assert!(actual.starts_with("# Clash Chimera\n\n"));
    assert!(actual.contains("clash_core:"));
}

#[test]
fn existing_legacy_file_is_never_overwritten() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("profiles.yaml");
    std::fs::write(&path, b"existing: user-profile\n").unwrap();
    initialize_default_yaml(&path, &Profiles::default()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"existing: user-profile\n");
}

#[cfg(unix)]
#[test]
fn dangling_legacy_config_symlink_is_not_replaced_by_a_default() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    for name in [
        "chimera-config.yaml",
        "clash-guard-overrides.yaml",
        "profiles.yaml",
    ] {
        let path = temp.path().join(name);
        let target = temp.path().join(format!("missing-{name}"));
        symlink(&target, &path).unwrap();
        initialize_default_yaml(&path, &IVerge::template()).unwrap();
        assert_eq!(std::fs::read_link(&path).unwrap(), target);
        assert!(!target.exists());
    }
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 3);
}

#[cfg(unix)]
#[test]
fn unreadable_parent_shape_is_an_error_without_creating_a_file() {
    let temp = tempfile::tempdir().unwrap();
    let parent = temp.path().join("parent-is-a-file");
    std::fs::write(&parent, b"keep").unwrap();
    let path = parent.join("chimera-config.yaml");
    let error = initialize_default_yaml(&path, &IVerge::template()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("failed to inspect startup config")
    );
    assert_eq!(std::fs::read(&parent).unwrap(), b"keep");
}

#[test]
fn resource_initialization_uses_the_injected_data_and_bundle_directories() {
    let temp = tempfile::tempdir().unwrap();
    let data_dir = temp.path().join("isolated-data");
    let resources_dir = temp.path().join("bundle").join("resources");
    fs::create_dir_all(&resources_dir).unwrap();

    #[cfg(target_os = "windows")]
    let resource_names = ["Country.mmdb", "geoip.dat", "geosite.dat", "wintun.dll"];
    #[cfg(not(target_os = "windows"))]
    let resource_names = ["Country.mmdb", "geoip.dat", "geosite.dat"];

    for name in resource_names {
        fs::write(resources_dir.join(name), format!("bundle:{name}")).unwrap();
    }

    init_resources(&data_dir, Some(&resources_dir)).unwrap();

    for name in resource_names {
        assert_eq!(
            fs::read(data_dir.join(name)).unwrap(),
            format!("bundle:{name}").into_bytes()
        );
    }
    assert!(!temp.path().join("default-data").exists());
}

#[test]
fn resource_initialization_without_a_bundle_source_does_not_create_data_root() {
    let temp = tempfile::tempdir().unwrap();
    let data_dir = temp.path().join("isolated-data");

    assert!(init_resources(&data_dir, None).is_err());
    assert!(!data_dir.exists());
}

#[cfg(desktop)]
#[test]
fn blocked_migration_log_stops_before_the_child_or_defaults() {
    use crate::startup_failure::{FailureKind, StartupStage};
    let temp = tempfile::tempdir().unwrap();
    let root = camino::Utf8Path::from_path(temp.path()).unwrap();
    let paths = chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"));
    paths.create_base_dirs().unwrap();
    let log = paths.migration_log_path();
    fs::create_dir(&log).unwrap();
    let capture = parking_lot::Mutex::new(None);
    run_pending_migrations(&paths, &capture).unwrap_err();
    let report = capture.into_inner().unwrap();
    assert_eq!(report.failure.kind, FailureKind::Logging);
    assert_eq!(report.failure.stage, StartupStage::MigrationPrepare);
    assert_eq!(report.failure.path.as_deref(), Some(log.as_std_path()));
    assert!(report.backups_dir.is_none());
    assert!(log.is_dir());
    assert!(!paths.app_config_dir().join("migration-state.yaml").exists());
    assert!(!paths.profiles_path().exists());
    assert!(!paths.chimera_config_path().exists());
}

#[cfg(all(desktop, unix))]
#[test]
fn opening_a_migration_log_never_truncates_another_file() {
    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("original.yaml");
    let log = temp.path().join("migration.log");
    fs::write(&original, b"keep me").unwrap();
    fs::hard_link(&original, &log).unwrap();
    drop(open_migration_log(&log).unwrap());
    assert!(fs::read(&log).unwrap().is_empty());
    assert_eq!(fs::read(&original).unwrap(), b"keep me");
    let link = temp.path().join("linked.log");
    std::os::unix::fs::symlink(&original, &link).unwrap();
    assert!(open_migration_log(&link).is_err());
    assert_eq!(fs::read_link(&link).unwrap(), original);
    assert_eq!(fs::read(&original).unwrap(), b"keep me");
}

#[test]
fn defaults_preserve_existing_nodes_including_a_late_writer() {
    let temp = tempfile::tempdir().unwrap();
    let root = camino::Utf8Path::from_path(temp.path()).unwrap();
    let paths = chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"));
    paths.create_base_dirs().unwrap();
    let profiles = paths.profiles_path();
    fs::write(&profiles, b"user data").unwrap();
    assert!(save_default(profiles.as_std_path(), b"replacement").is_err());
    init_config(&paths).unwrap();
    assert_eq!(fs::read(&profiles).unwrap(), b"user data");
}

#[cfg(unix)]
#[test]
fn a_dangling_profiles_link_blocks_default_creation() {
    let temp = tempfile::tempdir().unwrap();
    let root = camino::Utf8Path::from_path(temp.path()).unwrap();
    let paths = chimera_paths::PathResolver::with_base_dirs(root.join("config"), root.join("data"));
    paths.create_base_dirs().unwrap();
    let target = root.join("detached/profiles.yaml");
    std::os::unix::fs::symlink(&target, paths.profiles_path()).unwrap();
    assert!(init_config(&paths).is_err());
    assert_eq!(fs::read_link(paths.profiles_path()).unwrap(), target);
    assert!(!target.exists());
    assert!(!paths.chimera_config_path().exists());
    assert!(!paths.clash_guard_overrides_path().exists());

    fs::create_dir(target.parent().unwrap()).unwrap();
    fs::write(&target, b"existing document").unwrap();
    init_config(&paths).unwrap();
    assert_eq!(fs::read_link(paths.profiles_path()).unwrap(), target);
    assert_eq!(fs::read(target).unwrap(), b"existing document");
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod migration_output {
    use super::*;
    const FIXTURE_ENV: &str = "CHIMERA_MIGRATION_PROCESS_TEST";
    const FIXTURE_TEST: &str = "utils::init::tests::migration_output::migration_process_fixture";
    const STDOUT_TAIL: &str = "stdout tail 完整";
    const STDERR_TAIL: &str = "stderr tail 完整";
    const STDOUT_LINE: &str = "stdout block 完整\n";
    const STDERR_LINE: &str = "stderr block 完整\n";
    const OUTPUT_LINES: usize = 16_384;

    fn fixture_command(case: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", FIXTURE_TEST, "--nocapture", "--test-threads=1"])
            .env(FIXTURE_ENV, case);
        command
    }

    #[test]
    fn migration_drains_both_streams_beyond_pipe_capacity() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("migration.log");
        let status =
            run_migration_command(fixture_command("large"), open_migration_log(&path).unwrap())
                .unwrap();
        assert!(status.success());
        let log = fs::read_to_string(path).unwrap();
        assert_eq!(log.matches(STDOUT_LINE).count(), OUTPUT_LINES);
        assert_eq!(log.matches(STDERR_LINE).count(), OUTPUT_LINES);
        assert!(log.contains(STDOUT_TAIL));
        assert!(log.contains(STDERR_TAIL));
    }

    #[test]
    fn migration_process_fixture() {
        let Ok(case) = std::env::var(FIXTURE_ENV) else {
            return;
        };
        assert_eq!(case, "large");
        std::io::stdout()
            .write_all(STDOUT_LINE.repeat(OUTPUT_LINES).as_bytes())
            .unwrap();
        std::io::stderr()
            .write_all(STDERR_LINE.repeat(OUTPUT_LINES).as_bytes())
            .unwrap();
        std::io::stdout().write_all(STDOUT_TAIL.as_bytes()).unwrap();
        std::io::stderr().write_all(STDERR_TAIL.as_bytes()).unwrap();
        std::process::exit(0);
    }
}
