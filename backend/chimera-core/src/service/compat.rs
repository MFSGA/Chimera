//! Admit only services that enforce the same executable policy as the application.

use chimera_core_metadata::Sha256Hex;
use chimera_ipc::types::{ServiceStatus, StatusInfo};
pub use chimera_runtime_values::core_status::ServiceCompat;
use sha2::{Digest as _, Sha256};

/// Protocol generation with an independently verified core store.
pub const REQUIRED_SERVICE_MAJOR: u64 = 1;
/// First version implementing transactional ingestion and hash-bound execution.
pub const REQUIRED_SERVICE_MIN: &str = "1.14.0";

/// Compare the bytes compiled into each host, independent of local configuration.
#[must_use]
pub fn policy_digest() -> Sha256Hex {
    Sha256Hex(Sha256::digest(chimera_contracts::core_compat::POLICY_BYTES).into())
}

/// 纯函数：无 I/O、无全局状态、无 `Config::*()`。
pub fn classify(info: &StatusInfo<'_>) -> ServiceCompat {
    if info.status != ServiceStatus::Running {
        return ServiceCompat::Unknown;
    }

    let Some(server) = info.server.as_ref() else {
        return ServiceCompat::Unknown;
    };
    let server_version = server.version.to_string();
    let Some(_) = parse_service_version(&server_version) else {
        return ServiceCompat::Unparsable { server_version };
    };

    if !supports_store(server) {
        return ServiceCompat::Incompatible {
            server_version,
            required_major: REQUIRED_SERVICE_MAJOR,
            required_min: REQUIRED_SERVICE_MIN.to_owned(),
        };
    }

    ServiceCompat::Compatible { server_version }
}

pub(crate) fn supports_store(server: &chimera_ipc::api::status::StatusResBody<'_>) -> bool {
    server.core_compat_sha256 == Some(policy_digest())
        && parse_service_version(&server.version).is_some_and(|version| {
            version.major == REQUIRED_SERVICE_MAJOR && version >= required_service_min()
        })
}

/// 唯一的放行判据。
pub fn allows_service_backend(compat: &ServiceCompat) -> bool {
    matches!(compat, ServiceCompat::Compatible { .. })
}

/// The running daemon's version and the bundled one, if the daemon is older.
/// Separate from [`classify`]: a compatible daemon can be outdated too. A
/// version that is missing or does not parse is not taken for an older one.
pub fn outdated(info: &StatusInfo<'_>) -> Option<(semver::Version, semver::Version)> {
    if info.status != ServiceStatus::Running {
        return None;
    }
    let running = parse_service_version(&info.server.as_ref()?.version)?;
    let bundled = parse_service_version(&info.version)?;
    (running < bundled).then_some((running, bundled))
}

/// Whether the daemon was installed for this instance. Every instance of the
/// app reaches the same daemon, but each installs it with its own config dir,
/// which the daemon reports back; a dev build next to a release is another
/// instance. The Unix install passes the dir wrapped in quotes, so those are
/// not part of the identity.
pub(crate) fn serves_instance(
    server: &chimera_ipc::api::status::StatusResBody<'_>,
    instance_config_dir: &std::path::Path,
) -> bool {
    let reported = server.runtime_infos.nyanpasu_config_dir.as_os_str();
    reported.to_str().map_or(reported, |reported| {
        std::ffi::OsStr::new(reported.trim_matches('"'))
    }) == instance_config_dir.as_os_str()
}

/// 供 `ServiceCompat` 与启动时自动升级检查复用的唯一版本解析入口。
pub fn parse_service_version(raw: &str) -> Option<semver::Version> {
    semver::Version::parse(raw).ok()
}

/// [`REQUIRED_SERVICE_MIN`] 的解析结果。常量是编译期写死的字面量，解析不到
/// 说明常量本身写错了，属于构建时就该发现的错误而非运行时输入问题。
fn required_service_min() -> semver::Version {
    semver::Version::parse(REQUIRED_SERVICE_MIN)
        .expect("REQUIRED_SERVICE_MIN must be a valid semver version")
}

#[cfg(test)]
mod tests {
    use std::{borrow::Cow, path::PathBuf};

    use chimera_ipc::{
        api::status::{CoreInfos, CoreState, RuntimeInfos, StatusResBody},
        types::{ServiceStatus, StatusInfo},
    };

    use super::{
        REQUIRED_SERVICE_MAJOR, REQUIRED_SERVICE_MIN, ServiceCompat, allows_service_backend,
        classify, parse_service_version, required_service_min,
    };

    fn status(status: ServiceStatus, server_version: Option<&str>) -> StatusInfo<'static> {
        let server = server_version.map(|version| StatusResBody {
            core_compat_sha256: Some(crate::service::compat::policy_digest()),
            logs: None,
            log_query_version: None,
            version: Cow::Owned(version.to_owned()),
            core_infos: CoreInfos {
                instance_id: None,
                r#type: None,
                state: CoreState::Stopped(None),
                state_changed_at: 0,
                config_path: None,
                controller: None,
                health: None,
                revision: None,
                detail: None,
            },
            runtime_infos: RuntimeInfos {
                service_data_dir: Cow::Owned(PathBuf::new()),
                service_config_dir: Cow::Owned(PathBuf::new()),
                nyanpasu_config_dir: Cow::Owned(PathBuf::new()),
                nyanpasu_data_dir: Cow::Owned(PathBuf::new()),
            },
        });

        StatusInfo {
            name: Cow::Borrowed("chimera-service"),
            version: Cow::Borrowed("1.9.0"),
            status,
            server,
        }
    }

    #[test]
    fn daemon_at_minimum_is_compatible() {
        let compat = classify(&status(ServiceStatus::Running, Some(REQUIRED_SERVICE_MIN)));
        assert_eq!(
            compat,
            ServiceCompat::Compatible {
                server_version: REQUIRED_SERVICE_MIN.to_owned(),
            }
        );
        assert!(allows_service_backend(&compat));
    }

    #[test]
    fn the_minimum_still_requires_a_matching_policy() {
        let mut info = status(ServiceStatus::Running, Some(REQUIRED_SERVICE_MIN));
        for digest in [None, Some(chimera_core_metadata::Sha256Hex([0; 32]))] {
            info.server.as_mut().unwrap().core_compat_sha256 = digest;
            assert!(matches!(
                classify(&info),
                ServiceCompat::Incompatible { .. }
            ));
        }
    }

    #[test]
    fn service_1100_is_incompatible_with_the_current_endpoint_contract() {
        let compat = classify(&status(ServiceStatus::Running, Some("1.10.0")));
        assert_eq!(
            compat,
            ServiceCompat::Incompatible {
                server_version: "1.10.0".to_owned(),
                required_major: REQUIRED_SERVICE_MAJOR,
                required_min: REQUIRED_SERVICE_MIN.to_owned(),
            }
        );
        assert!(!allows_service_backend(&compat));
    }

    #[test]
    fn future_major_is_fail_closed() {
        let compat = classify(&status(ServiceStatus::Running, Some("2.0.0")));
        assert_eq!(
            compat,
            ServiceCompat::Incompatible {
                server_version: "2.0.0".to_owned(),
                required_major: REQUIRED_SERVICE_MAJOR,
                required_min: REQUIRED_SERVICE_MIN.to_owned(),
            }
        );
        assert!(!allows_service_backend(&compat));
    }

    #[test]
    fn unparsable_version_is_fail_closed() {
        let compat = classify(&status(ServiceStatus::Running, Some("nightly")));
        assert_eq!(
            compat,
            ServiceCompat::Unparsable {
                server_version: "nightly".to_owned(),
            }
        );
        assert!(!allows_service_backend(&compat));
    }

    #[test]
    fn stopped_or_missing_server_is_unknown() {
        assert_eq!(
            classify(&status(ServiceStatus::Stopped, Some("1.9.0"))),
            ServiceCompat::Unknown
        );
        assert_eq!(
            classify(&status(ServiceStatus::Running, None)),
            ServiceCompat::Unknown
        );
    }

    #[test]
    fn semver_parser_accepts_prereleases() {
        let prerelease = parse_service_version("1.10.0-rc.1").expect("prerelease must parse");
        let stable = parse_service_version("1.9.0").expect("stable must parse");
        assert!(prerelease > stable);
    }

    fn parse_package_version(manifest: &str) -> semver::Version {
        let raw = manifest
            .lines()
            .skip_while(|line| line.trim() != "[package]")
            .skip(1)
            .take_while(|line| !line.trim_start().starts_with('['))
            .find_map(|line| {
                let rest = line.trim().strip_prefix("version")?;
                let rest = rest.trim_start().strip_prefix('=')?.trim();
                let rest = rest.strip_prefix('"')?;
                Some(rest[..rest.find('"')?].to_owned())
            })
            .expect("service manifest must declare a package version");
        semver::Version::parse(&raw).expect("service package version must be valid semver")
    }

    #[test]
    fn required_min_never_exceeds_the_bundled_service_version() {
        const MANIFEST: &str = include_str!("../../../chimera-runtime/chimera_service/Cargo.toml");
        let bundled = parse_package_version(MANIFEST);

        assert!(required_service_min() <= bundled);
        assert_eq!(bundled.major, REQUIRED_SERVICE_MAJOR);
    }
}
