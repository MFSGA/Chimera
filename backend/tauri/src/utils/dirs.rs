use anyhow::Result;
use fs_err as fs;
use once_cell::sync::Lazy;
use tauri::{Env, utils::platform::resource_dir};

use std::{borrow::Cow, path::PathBuf};

#[cfg(not(test))]
use crate::log_err;
use crate::{core::handle, host_paths::APP_NAME};

pub static APP_VERSION: &str = env!("CHIMERA_VERSION");

pub use chimera_paths::{CHIMERA_CONFIG, CLASH_CFG_GUARD_OVERRIDES, PROFILE_YAML, STORAGE_DB};

/// App Dir placeholder
/// It is used to create the config and data dir in the filesystem
/// For windows, the style should be similar to `C:/Users/nyanapasu/AppData/Roaming/Clash Chimera`
/// For macos, it should be similar to `/Users/chimera/Library/Application Support/Clash Chimera`
/// For other platforms, it should be similar to `/home/chimera/.config/clash-chimera`
pub static APP_DIR_PLACEHOLDER: Lazy<Cow<'static, str>> = Lazy::new(|| {
    use convert_case::{Case, Casing};
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        Cow::Owned(APP_NAME.to_case(Case::Title))
    } else {
        Cow::Borrowed(APP_NAME)
    }
});

#[cfg(target_os = "windows")]
pub fn get_portable_flag() -> bool {
    *crate::consts::IS_PORTABLE
}

/// Discover the config root without creating directories. The startup owner
/// explicitly creates base directories after resolving both roots.
pub fn discover_config_dir() -> Result<PathBuf> {
    Ok(crate::host_paths::current()?
        .app_config_dir()
        .as_std_path()
        .to_path_buf())
}

/// Existing file/path consumers retain their original create-on-access behavior.
pub fn app_config_dir() -> Result<PathBuf> {
    let path = discover_config_dir()?;
    create_dir_all(&path)?;
    Ok(path)
}

/// profiles dir
pub fn app_profiles_dir() -> Result<PathBuf> {
    let path = app_config_dir()?.join("profiles");
    #[cfg(not(test))]
    {
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| {
            log_err!(create_dir_all(&path));
        });
    }
    #[cfg(test)]
    create_dir_all(&path)?;
    Ok(path)
}

/// App install dir, sidecars should placed here
pub fn app_install_dir() -> Result<PathBuf> {
    let exe = tauri::utils::platform::current_exe()?;
    let exe = dunce::canonicalize(exe)?;
    let dir = exe
        .parent()
        .ok_or(anyhow::anyhow!("failed to get the app install dir"))?;
    Ok(PathBuf::from(dir))
}

pub fn profiles_path() -> Result<PathBuf> {
    Ok(app_config_dir()?.join(PROFILE_YAML))
}

pub(crate) fn create_dir_all(dir: &std::path::Path) -> Result<(), std::io::Error> {
    // A blocking file or link is user data, even at an expected directory.
    fs::create_dir_all(dir)
}

/// Discover the data root without creating directories.
pub fn discover_data_dir() -> Result<PathBuf> {
    Ok(crate::host_paths::current()?
        .app_data_dir()
        .as_std_path()
        .to_path_buf())
}

/// Existing file/path consumers retain their original create-on-access behavior.
pub fn app_data_dir() -> Result<PathBuf> {
    let path = discover_data_dir()?;
    create_dir_all(&path)?;
    Ok(path)
}

/// logs dir
pub fn app_logs_dir() -> Result<PathBuf> {
    let path = app_data_dir()?.join("logs");
    #[cfg(not(test))]
    {
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| {
            log_err!(create_dir_all(&path));
        });
    }
    #[cfg(test)]
    create_dir_all(&path)?;
    Ok(path)
}

pub fn chimera_config_path() -> Result<PathBuf> {
    Ok(app_config_dir()?.join(CHIMERA_CONFIG))
}

pub fn clash_guard_overrides_path() -> Result<PathBuf> {
    Ok(app_config_dir()?.join(CLASH_CFG_GUARD_OVERRIDES))
}

pub fn clash_pid_path() -> Result<PathBuf> {
    Ok(app_data_dir()?.join("clash.pid"))
}

pub fn storage_path() -> Result<PathBuf> {
    Ok(app_data_dir()?.join(STORAGE_DB))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn check_core_permission(core: &chimera_utils::core::CoreType) -> anyhow::Result<bool> {
    #[cfg(target_os = "macos")]
    const ROOT_GROUP: &str = "admin";
    #[cfg(target_os = "linux")]
    const ROOT_GROUP: &str = "root";

    use anyhow::Context;
    use nix::unistd::{Gid, Group as NixGroup, Uid, User};
    use std::os::unix::fs::MetadataExt;

    let core_path =
        crate::core::clash::core::find_binary_path(core).context("clash core not found")?;
    let metadata = std::fs::metadata(&core_path).context("failed to get core metadata")?;
    let uid = metadata.uid();
    let gid = metadata.gid();
    let user = User::from_uid(Uid::from_raw(uid)).ok().flatten();
    let group = NixGroup::from_gid(Gid::from_raw(gid)).ok().flatten();
    if let (Some(user), Some(group)) = (user, group) {
        if user.name == "root" && group.name == ROOT_GROUP {
            return Ok(true);
        }
    }
    Ok(false)
}

/// get the resources dir
pub fn app_resources_dir() -> Result<PathBuf> {
    let handle = handle::Handle::global();
    let app_handle = handle.app_handle.lock();
    if let Some(app_handle) = app_handle.as_ref() {
        let res_dir = resource_dir(app_handle.package_info(), &Env::default())
            .map_err(|_| anyhow::anyhow!("failed to get the resource dir 1"))?
            .join("resources");
        return Ok(res_dir);
    };
    Err(anyhow::anyhow!("failed to get the resource dir 2"))
}
