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

use chimera_config::application::ClashCore;
use chimera_contracts::core_spec::CoreSpecError;
use chimera_core_manager::CoreSpec;
/// Resolves the process specification for the selected core using shell-provided paths.
pub type CoreSpecResolver = dyn Fn(
        &chimera_config::application::ClashCore,
    ) -> futures_util::future::BoxFuture<
        'static,
        Result<chimera_core_manager::CoreSpec, CoreSpecError>,
    > + Send
    + Sync;

/// Resolve the effective program each time a candidate is checked or submitted.
pub fn resolver(
    sidecar: Arc<crate::client::core_spec::CoreSpecResolver>,
    reader: Arc<dyn chimera_contracts::core_version::CoreVersionReader>,
) -> Arc<CoreSpecResolver> {
    Arc::new(move |&core| {
        let sidecar = Arc::clone(&sidecar);
        let reader = Arc::clone(&reader);
        Box::pin(async move {
            if !core.has_compatibility_policy() {
                return sidecar(&core);
            }
            let program = reader
                .resolve(core)
                .await
                .map_err(|reason| CoreSpecError::CoreBlock { core, reason })?;
            admitted_spec(core, program.path, &program.identity)
        })
    })
}

pub(crate) fn admitted_spec(
    core: ClashCore,
    path: std::path::PathBuf,
    identity: &chimera_contracts::core_compat::CoreIdentity,
) -> Result<CoreSpec, CoreSpecError> {
    let blocked = |reason| CoreSpecError::CoreBlock { core, reason };
    use chimera_contracts::core_compat::{BlockReason, CorePolicy, POLICY_BYTES};
    let policy: CorePolicy =
        serde_json::from_slice(POLICY_BYTES).map_err(|_| blocked(BlockReason::InvalidPolicy))?;
    if identity.slot() != core {
        return Err(blocked(BlockReason::InvalidRecord));
    }
    policy.check(identity).map_err(blocked)?;
    let mut spec = crate::client::core_spec::resolve_with(&core, |_, _| Ok(path))?;
    spec.version = Some(identity.version().to_owned());
    spec.execution_guard = Some(Arc::new(ProgramGuard(identity.binary_sha256())));
    Ok(spec)
}

/// Supervisor restarts reuse the admitted spec, so re-read its bytes on each execution.
#[derive(Debug)]
struct ProgramGuard(chimera_contracts::core_compat::BinarySha256);

impl chimera_core_manager::spec::ExecutionGuard for ProgramGuard {
    fn expected_digest(&self) -> Option<chimera_core_metadata::Sha256Hex> {
        Some(self.0.digest())
    }
    fn acquire(&self, path: &camino::Utf8Path) -> std::io::Result<Box<dyn Send + Sync>> {
        let file = std::fs::File::open(path)?;
        if chimera_contracts::core_compat::BinarySha256::read(&file)? != self.0 {
            return Err(std::io::Error::other(
                "core executable changed since admission",
            ));
        }
        Ok(Box::new(file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supervisor_refuses_a_program_changed_since_admission() {
        use chimera_contracts::core_compat::{BinarySha256, CoreIdentity};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("core");
        std::fs::write(&path, b"verified").unwrap();
        let digest = BinarySha256::read(&b"verified"[..]).unwrap();
        let core = ClashCore::Mihomo;
        let id = CoreIdentity::from_banner(core, digest, "Mihomo Meta v1.19.33", None).unwrap();
        let spec = admitted_spec(core, path.clone(), &id).unwrap();
        let guard = spec.execution_guard.unwrap();
        assert!(guard.acquire(&spec.binary_path).is_ok());
        std::fs::write(&path, b"replaced").unwrap();
        assert!(guard.acquire(&spec.binary_path).is_err());
        assert!(admitted_spec(ClashCore::ClashRs, path, &id).is_err());
    }
}
