//! The in-process core host, adapted from ref `core/actor_v2/local_host.rs`.
//!
//! Chimera keeps its application paths and core selector, while the shared
//! lifecycle transaction is owned by `chimera-core-manager`.

use std::sync::Arc;

use chimera_core_manager::{
    ControlOptions, CoreControl, CoreKind, CoreManager, LocalIpcPolicy, ManagerOptions,
    native_store::{FsNativeStore, StoreOwner, legacy_kind},
};
use chimera_paths::PathResolver;
use chimera_utils::process::AtomicStopStrategy;
use snafu::{ResultExt, Snafu};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("failed to inspect {}", path.display()))]
    InspectConfig {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("failed to read core kind from {}", path.display()))]
    ReadCoreKind {
        path: std::path::PathBuf,
        source: chimera_core_manager::native_store::StoreError,
    },
    #[snafu(display("failed to build core manager"))]
    BuildManager { source: chimera_core_manager::Error },
}

/// Builds the local core host with the stop strategy shared by its process supervisors.
///
/// # Errors
/// Returns an error if configuration inspection or core manager construction fails.
pub async fn build(
    paths: &PathResolver,
    shutdown_helper: &std::path::Path,
    stop_strategy: Arc<AtomicStopStrategy>,
) -> Result<CoreControl, Error> {
    let runtime_root = paths.runtime_dir();
    let options = ManagerOptions {
        runtime_dir: Some(runtime_root.join("control")),
        local_ipc_policy: LocalIpcPolicy::Disable,
        windows_shutdown_helper: Some(shutdown_helper.to_owned()),
        // Local macOS mode may require the user to authorize DNS changes.
        #[cfg(target_os = "macos")]
        dns_timeout: std::time::Duration::from_secs(60),
        ..ManagerOptions::default()
    };
    let working_dir = paths.core_working_dir();
    let _ = chimera_paths::create_dir_all(&working_dir);
    let native_store = Arc::new(FsNativeStore::new(
        working_dir.clone(),
        StoreOwner::current(),
        configured_core_kind(paths)?,
    ));
    let manager = CoreManager::builder(options)
        .native_store(native_store)
        .stop_strategy(stop_strategy);

    #[cfg(target_os = "macos")]
    let manager = manager.dns_controller(Arc::new(
        chimera_core_manager::dns::macos::MacosDnsController::new(
            "State:/Network/Service/chimera-dns/DNS".into(),
        ),
    ));

    let manager = manager.build().await.context(BuildManagerSnafu)?;
    let source_dir = runtime_root.join("staging");

    Ok(CoreControl::spawn(
        manager,
        ControlOptions::new(source_dir, working_dir),
    ))
}

pub fn configured_core_kind(paths: &PathResolver) -> Result<Option<CoreKind>, Error> {
    let typed_config = paths.application_config_path().into_std_path_buf();
    let config_path = if typed_config.try_exists().context(InspectConfigSnafu {
        path: typed_config.as_path(),
    })? {
        typed_config
    } else {
        paths.chimera_config_path().into_std_path_buf()
    };
    legacy_kind(config_path.as_path()).context(ReadCoreKindSnafu {
        path: config_path.as_path(),
    })
}
