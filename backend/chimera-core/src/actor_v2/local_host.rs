//! The in-process core host, adapted from ref `core/actor_v2/local_host.rs`.
//!
//! Chimera keeps its application paths and core selector, while the shared
//! lifecycle transaction is owned by `chimera-core-manager`.

use std::sync::Arc;

use camino::Utf8PathBuf;
use chimera_core_manager::{
    ControlOptions, CoreControl, CoreKind, CoreManager, LocalIpcPolicy, ManagerOptions,
    native_store::{FsNativeStore, StoreOwner, legacy_kind},
};
use chimera_utils::process::AtomicStopStrategy;
use snafu::{ResultExt, Snafu};

/// Explicit host paths; do not discover global application directories here.
pub struct LocalHostPaths {
    pub config_dir: std::path::PathBuf,
    pub data_dir: std::path::PathBuf,
    pub application_config: std::path::PathBuf,
    pub legacy_config: std::path::PathBuf,
}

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
    #[snafu(display("path is not valid UTF-8: {}", path.display()))]
    InvalidPath { path: std::path::PathBuf },
}

/// Builds the local core host with the stop strategy shared by its process supervisors.
///
/// # Errors
/// Returns an error if configuration inspection or core manager construction fails.
pub async fn build(
    paths: &LocalHostPaths,
    shutdown_helper: &std::path::Path,
    stop_strategy: Arc<AtomicStopStrategy>,
) -> Result<CoreControl, Error> {
    let runtime_root = paths.config_dir.join("runtime");
    let options = ManagerOptions {
        runtime_dir: Some(
            to_utf8(runtime_root.join("control")).map_err(|path| Error::InvalidPath { path })?,
        ),
        local_ipc_policy: LocalIpcPolicy::Disable,
        windows_shutdown_helper: Some(shutdown_helper.to_owned()),
        // Local macOS mode may require the user to authorize DNS changes.
        #[cfg(target_os = "macos")]
        dns_timeout: std::time::Duration::from_secs(60),
        ..ManagerOptions::default()
    };
    let working_dir =
        to_utf8(paths.data_dir.clone()).map_err(|path| Error::InvalidPath { path })?;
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
    let source_dir =
        to_utf8(runtime_root.join("staging")).map_err(|path| Error::InvalidPath { path })?;

    Ok(CoreControl::spawn(
        manager,
        ControlOptions::new(source_dir, working_dir),
    ))
}

pub fn configured_core_kind(paths: &LocalHostPaths) -> Result<Option<CoreKind>, Error> {
    let typed_config = paths.application_config.clone();
    let config_path = if typed_config.try_exists().context(InspectConfigSnafu {
        path: typed_config.as_path(),
    })? {
        typed_config
    } else {
        paths.legacy_config.clone()
    };
    legacy_kind(config_path.as_path()).context(ReadCoreKindSnafu {
        path: config_path.as_path(),
    })
}

fn to_utf8(path: std::path::PathBuf) -> Result<Utf8PathBuf, std::path::PathBuf> {
    Utf8PathBuf::from_path_buf(path)
}
