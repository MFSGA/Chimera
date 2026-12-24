//! OS mechanisms implementing shared application contracts.

pub mod autostart;
mod blocking;
pub mod core_install;
pub mod core_version;
pub mod elevation;
#[cfg(feature = "network-environment")]
pub mod network_environment;
pub mod pac;
pub mod service;
pub mod system_dns;
pub mod system_proxy;
pub mod system_proxy_source;
#[cfg(windows)]
pub mod user_path;

pub mod remote_auth;

pub mod local_networks;
