//! Sidecar version probes using a shell-provided executable source.

use chimera_contracts::{
    core_compat::{BinarySha256, BlockReason, CoreIdentity},
    core_version::ResolvedCore,
};
use std::{fs::File, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use chimera_config::application::ClashCore;
use snafu::{ResultExt, ensure};

use chimera_contracts::core_version::{
    self, CoreVersionError, CoreVersionExecutableSource, CoreVersionExitSnafu, CoreVersionReader,
    RunCoreVersionSnafu,
};

use chimera_contracts::core_install::managed::ManagedCoreStore;
use chimera_paths::PathResolver;
/// Version queries, lifecycle admission and diagnostics use the same slot resolver.
pub struct CorePrograms {
    paths: PathResolver,
    sidecar: SidecarCoreVersionReader,
    managed: Arc<dyn ManagedCoreStore>,
}

impl CorePrograms {
    pub fn new(
        sidecar: SidecarCoreVersionReader,
        paths: PathResolver,
        managed: Arc<dyn ManagedCoreStore>,
    ) -> Self {
        Self {
            paths,
            managed,
            sidecar,
        }
    }

    pub fn filesystem(sidecar: SidecarCoreVersionReader, paths: PathResolver) -> Self {
        let managed = Arc::new(crate::core_install::managed::FsBinaryInstaller::new(
            paths.clone(),
        ));
        Self::new(sidecar, paths, managed)
    }

    async fn probe(core: ClashCore, path: PathBuf) -> Result<ResolvedCore, BlockReason> {
        let binary = path.clone();
        let digest = tokio::task::spawn_blocking(move || {
            let meta = std::fs::symlink_metadata(&binary)?;
            if !meta.is_file() {
                return Err(std::io::Error::other("expected an ordinary executable"));
            }
            BinarySha256::read(File::open(binary)?)
        })
        .await
        .map_err(|error| match error.try_into_panic() {
            Ok(payload) => std::panic::resume_unwind(payload),
            Err(cancelled) => cancelled,
        })
        .map_err(|_| BlockReason::InvalidRecord)?
        .map_err(|_| BlockReason::InvalidRecord)?;
        let mut command = tokio::process::Command::new(&path);
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        let argument = chimera_contracts::core_compat::version_flag(core);
        let output = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            command.arg(argument).kill_on_drop(true).output(),
        )
        .await
        .map_err(|_| BlockReason::InvalidRecord)?
        .map_err(|_| BlockReason::InvalidRecord)?;
        if !output.status.success() {
            return Err(BlockReason::InvalidRecord);
        }
        let banner = std::str::from_utf8(&output.stdout).map_err(|_| BlockReason::InvalidRecord)?;
        let identity = CoreIdentity::from_banner(core, digest, banner, None)
            .map_err(|_| BlockReason::InvalidRecord)?;
        Ok(ResolvedCore {
            path,
            identity,
            provenance: None,
            bundled: false,
        })
    }
}

#[async_trait]
impl CoreVersionReader for CorePrograms {
    async fn resolve(&self, core: ClashCore) -> Result<ResolvedCore, BlockReason> {
        if !core.has_compatibility_policy() {
            return self.sidecar.resolve(core).await;
        }
        if let Some(record) = self
            .managed
            .current(core)
            .await
            .map_err(|_| BlockReason::InvalidRecord)?
        {
            let path = self
                .paths
                .managed_core_path(
                    core.binary_name(),
                    &record.identity.binary_sha256().to_string(),
                )
                .into_std_path_buf();
            return Ok(ResolvedCore {
                path,
                identity: record.identity,
                provenance: Some(record.provenance),
                bundled: false,
            });
        }
        let executable = format!("{}{}", core.binary_name(), std::env::consts::EXE_SUFFIX);
        let path = self
            .paths
            .find_binary_path(&executable)
            .map_err(|_| BlockReason::Missing)?;
        let bundled = self
            .paths
            .app_install_dir()
            .is_ok_and(|dir| dir.join(&executable) == path);
        let mut program = Self::probe(core, path.into_std_path_buf()).await?;
        program.bundled = bundled;
        Ok(program)
    }

    async fn read(&self, core: ClashCore) -> Result<String, CoreVersionError> {
        if !core.has_compatibility_policy() {
            return self.sidecar.read(core).await;
        }
        self.resolve(core)
            .await
            .map(|program| program.identity.version().to_owned())
            .map_err(|source| CoreVersionError::RunCoreVersion {
                core,
                source: source.into(),
            })
    }
}

pub struct SidecarCoreVersionReader {
    executable_source: Arc<dyn CoreVersionExecutableSource>,
}

impl SidecarCoreVersionReader {
    fn binary_path(&self, core: ClashCore) -> Result<PathBuf, CoreVersionError> {
        let executable = self.executable_source.current_exe(core)?;
        let directory = executable.parent().expect("the executable has a parent");
        let directory = if directory.ends_with("deps") {
            directory.parent().unwrap_or(directory)
        } else {
            directory
        };
        let mut binary = directory.join(core.binary_name());
        #[cfg(windows)]
        if binary.extension().is_none_or(|ext| ext != "exe") {
            binary.as_mut_os_string().push(".exe");
        }
        #[cfg(not(windows))]
        if binary.extension().is_some_and(|ext| ext == "exe") {
            binary.set_extension("");
        }
        Ok(binary)
    }
    pub fn new(executable_source: Arc<dyn CoreVersionExecutableSource>) -> Self {
        Self { executable_source }
    }
}

#[async_trait]
impl CoreVersionReader for SidecarCoreVersionReader {
    async fn resolve(&self, core: ClashCore) -> Result<ResolvedCore, BlockReason> {
        let path = self
            .binary_path(core)
            .map_err(|_| BlockReason::InvalidRecord)?;
        match path.try_exists() {
            Ok(true) => CorePrograms::probe(core, path).await,
            Ok(false) => Err(BlockReason::Missing),
            Err(_) => Err(BlockReason::InvalidRecord),
        }
    }
    async fn read(&self, core: ClashCore) -> Result<String, CoreVersionError> {
        let argument = chimera_contracts::core_compat::version_flag(core);
        let binary = self.binary_path(core)?;
        let mut command = tokio::process::Command::new(binary);
        #[cfg(windows)]
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW, as tauri-plugin-shell does.
        let output = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            command.arg(argument).kill_on_drop(true).output(),
        )
        .await
        .map_err(anyhow::Error::from)
        .context(RunCoreVersionSnafu { core })?
        .map_err(anyhow::Error::from)
        .context(RunCoreVersionSnafu { core })?;
        ensure!(output.status.success(), CoreVersionExitSnafu { core });
        core_version::parse_version(core, &String::from_utf8_lossy(&output.stdout))
    }
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, sync::Arc};

    use chimera_contracts::core_version::MockCoreVersionExecutableSource;

    use super::*;

    /// Both Chimera Client channels use the existing Clap `-V` banner.
    #[cfg(unix)]
    #[tokio::test]
    async fn chimera_client_binaries_are_read_using_the_supported_version_flag() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let launch_path = dir.path().join("chimera-desktop");
        for core in [ClashCore::ChimeraClient, ClashCore::ChimeraClientAlpha] {
            let binary = dir.path().join(core.binary_name());
            std::fs::write(
                &binary,
                format!(
                    "#!/bin/sh\n[ \"$1\" = \"-V\" ] || exit 9\nprintf '{} 0.26.3-alpha+sha.0cf7ed5\\n'\n",
                    core.binary_name(),
                ),
            )
            .unwrap();
            std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut source = MockCoreVersionExecutableSource::new();
        source
            .expect_current_exe()
            .times(2)
            .returning(move |_| Ok(launch_path.clone()));
        let reader = SidecarCoreVersionReader::new(Arc::new(source));
        for core in [ClashCore::ChimeraClient, ClashCore::ChimeraClientAlpha] {
            assert_eq!(reader.read(core).await.unwrap(), "0.26.3-alpha+sha.0cf7ed5");
        }
    }

    #[tokio::test]
    async fn version_probe_resolves_executable_on_each_read() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("first/app.exe");
        let second = dir.path().join("second/deps/app.exe");
        let mut sequence = mockall::Sequence::new();
        let mut source = MockCoreVersionExecutableSource::new();
        source
            .expect_current_exe()
            .with(mockall::predicate::eq(ClashCore::Mihomo))
            .times(1)
            .in_sequence(&mut sequence)
            .return_once(move |_| Ok(first));
        source
            .expect_current_exe()
            .with(mockall::predicate::eq(ClashCore::Mihomo))
            .times(1)
            .in_sequence(&mut sequence)
            .return_once(move |_| Ok(second));
        let reader = SidecarCoreVersionReader::new(Arc::new(source));
        // The same core twice: a reader that cached the path per core would
        // make only the first call.
        for core in [ClashCore::Mihomo; 2] {
            let error = reader.read(core).await.unwrap_err();
            assert!(
                matches!(error, CoreVersionError::RunCoreVersion { core: actual, .. } if actual == core)
            );
        }
    }

    #[tokio::test]
    async fn version_probe_resolution_failure_stays_a_read_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing: PathBuf = dir.path().join("missing");
        let cause = std::fs::read(missing).unwrap_err();
        let expected = cause.to_string();
        let mut source = MockCoreVersionExecutableSource::new();
        source
            .expect_current_exe()
            .times(1)
            .return_once(move |core| {
                Err(anyhow::Error::from(cause)).context(RunCoreVersionSnafu { core })
            });
        let reader = SidecarCoreVersionReader::new(Arc::new(source));
        let error = reader.read(ClashCore::Mihomo).await.unwrap_err();
        match error {
            CoreVersionError::RunCoreVersion { core, source } => {
                assert_eq!(core, ClashCore::Mihomo);
                assert_eq!(source.to_string(), expected);
                assert!(source.downcast_ref::<std::io::Error>().is_some());
            }
            other => panic!("resolution failure changed: {other:?}"),
        }
    }
}
