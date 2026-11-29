//! Desktop path and executable discovery for the shared local CoreControl.
use crate::{config::chimera::ClashCore, utils::path::PathResolver};
use anyhow::Result as AnyResult;
pub use chimera_core::actor_v2::local_host::Error;
use chimera_core::actor_v2::local_host::LocalHostPaths;
use chimera_core_manager::{CoreControl, CoreKind, CoreSpec};
use chimera_utils::process::AtomicStopStrategy;
use std::sync::Arc;

fn host_paths(paths: &PathResolver) -> LocalHostPaths {
    LocalHostPaths {
        config_dir: paths.app_config_dir().to_owned(),
        data_dir: paths.app_data_dir().to_owned(),
        application_config: paths.application_config_path(),
        legacy_config: paths.chimera_config_path(),
    }
}

pub async fn build(
    paths: &PathResolver,
    shutdown_helper: &std::path::Path,
    stop_strategy: Arc<AtomicStopStrategy>,
) -> Result<CoreControl, Error> {
    chimera_core::actor_v2::local_host::build(&host_paths(paths), shutdown_helper, stop_strategy)
        .await
}

#[cfg(test)]
fn configured_core_kind(paths: &PathResolver) -> Result<Option<CoreKind>, Error> {
    chimera_core::actor_v2::local_host::configured_core_kind(&host_paths(paths))
}

/// Resolve an application core choice to the executable identity understood
/// by the shared process manager. `ChimeraClient` deliberately keeps its own
/// kind even though it accepts the clash-rs command line.
pub(crate) fn core_spec(core: &ClashCore) -> AnyResult<CoreSpec> {
    core_spec_with(core, |core, core_type| {
        if *core == ClashCore::ChimeraClientAlpha {
            let binary_name = format!("chimera-client-alpha{}", std::env::consts::EXE_SUFFIX);
            crate::core::clash::core::find_binary_path_by_name(&binary_name)
        } else {
            crate::core::clash::core::find_binary_path(core_type)
        }
    })
}

fn core_spec_with(
    core: &ClashCore,
    find_binary: impl FnOnce(
        &ClashCore,
        &chimera_utils::core::CoreType,
    ) -> std::io::Result<std::path::PathBuf>,
) -> AnyResult<CoreSpec> {
    chimera_core::client::core_spec::resolve_with(core, find_binary).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_control_uses_isolated_runtime_paths() {
        let root = tempfile::TempDir::new().unwrap();
        let paths =
            PathResolver::with_base_dirs(root.path().join("config"), root.path().join("data"));

        let control = build(
            &paths,
            &root.path().join("helper.exe"),
            Arc::new(AtomicStopStrategy::new(
                chimera_utils::process::StopStrategy::default(),
            )),
        )
        .await
        .unwrap();

        assert!(matches!(
            control.status().state,
            chimera_core_manager::CoreState::Stopped { .. }
        ));
        assert!(!control.executor_is_closed());
        control.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn typed_config_takes_precedence_and_legacy_parse_errors_are_preserved() {
        let root = tempfile::TempDir::new().unwrap();
        let paths =
            PathResolver::with_base_dirs(root.path().join("config"), root.path().join("data"));
        std::fs::create_dir_all(paths.app_config_dir()).unwrap();
        std::fs::create_dir_all(paths.app_data_dir()).unwrap();
        std::fs::write(paths.application_config_path(), "core: chimera-client\n").unwrap();
        std::fs::write(paths.chimera_config_path(), "core: mihomo\n").unwrap();
        assert_eq!(
            configured_core_kind(&paths).unwrap(),
            Some(CoreKind::ChimeraClient),
            "typed config must take precedence over the legacy core choice"
        );
        let stop_strategy = Arc::new(AtomicStopStrategy::new(
            chimera_utils::process::StopStrategy::default(),
        ));

        let control = build(
            &paths,
            &root.path().join("helper.exe"),
            Arc::clone(&stop_strategy),
        )
        .await
        .expect("the typed config must be selected before the legacy core choice");
        control.shutdown().await.unwrap();

        std::fs::remove_file(paths.application_config_path()).unwrap();
        assert_eq!(
            configured_core_kind(&paths).unwrap(),
            Some(CoreKind::Mihomo),
            "legacy config must be used when the typed config is absent"
        );
        std::fs::write(paths.chimera_config_path(), "invalid: [\n").unwrap();
        let result = build(&paths, &root.path().join("helper.exe"), stop_strategy).await;
        let Err(error) = result else {
            panic!("the malformed legacy config must be rejected");
        };
        let legacy_path = paths.chimera_config_path();
        assert!(matches!(
            error,
            Error::ReadCoreKind { ref path, .. } if path == &legacy_path
        ));
    }

    #[test]
    fn core_spec_preserves_each_supported_brand_and_executable_mapping() {
        let root = tempfile::TempDir::new().unwrap();
        let variants = [
            (ClashCore::ClashPremium, CoreKind::ClashPremium),
            (ClashCore::ClashRs, CoreKind::ClashRust),
            (ClashCore::ClashRsAlpha, CoreKind::ClashRust),
            (ClashCore::Mihomo, CoreKind::Mihomo),
            (ClashCore::MihomoAlpha, CoreKind::Mihomo),
            (ClashCore::ChimeraClient, CoreKind::ChimeraClient),
            (ClashCore::ChimeraClientAlpha, CoreKind::ChimeraClient),
        ];

        for (core, expected_kind) in variants {
            let spec = core_spec_with(&core, |core, core_type| {
                let name = if *core == ClashCore::ChimeraClientAlpha {
                    format!("chimera-client-alpha{}", std::env::consts::EXE_SUFFIX)
                } else {
                    core_type.get_executable_name().to_owned()
                };
                Ok(root.path().join(name))
            })
            .unwrap();

            assert_eq!(spec.kind, expected_kind, "wrong runtime kind for {core}");
            let expected_binary_name =
                format!("{}{}", core_type_name(&core), std::env::consts::EXE_SUFFIX);
            assert_eq!(
                spec.binary_path.file_name(),
                Some(expected_binary_name.as_str())
            );
            assert!(spec.version.is_none());
            assert!(spec.features.is_empty());
        }
    }

    #[test]
    fn chimera_client_keeps_its_manager_identity() {
        let root = tempfile::TempDir::new().unwrap();
        let spec = core_spec_with(&ClashCore::ChimeraClient, |_, core_type| {
            Ok(root.path().join(core_type.get_executable_name()))
        })
        .unwrap();

        assert_eq!(spec.kind.as_ref(), "chimera-client");
        assert_ne!(spec.kind, CoreKind::ClashRust);
        assert!(spec.binary_path.as_str().contains("chimera-client"));
    }

    #[test]
    fn non_utf8_executable_path_is_rejected_at_the_host_boundary() {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let error = core_spec_with(&ClashCore::Mihomo, |_, _| {
                Ok(std::path::PathBuf::from(std::ffi::OsString::from_vec(
                    vec![0xff],
                )))
            })
            .unwrap_err();
            assert!(error.to_string().contains("path is not valid UTF-8"));
        }
    }

    fn core_type_name(core: &ClashCore) -> &'static str {
        match core {
            ClashCore::ClashPremium => "clash",
            ClashCore::ClashRs => "clash-rs",
            ClashCore::ClashRsAlpha => "clash-rs-alpha",
            ClashCore::Mihomo => "mihomo",
            ClashCore::MihomoAlpha => "mihomo-alpha",
            ClashCore::ChimeraClient => "chimera-client",
            ClashCore::ChimeraClientAlpha => "chimera-client-alpha",
        }
    }
}
