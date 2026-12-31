pub(crate) mod app_update;
pub(crate) mod cli_install;
pub(crate) mod connection_details;
#[cfg(test)]
mod connection_details_tests;
pub(crate) mod core_version;
pub(crate) mod elevation;
pub(crate) mod event_delivery;
pub(crate) mod events;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) mod hotkey;
#[cfg(desktop)]
pub(crate) mod legacy_config_dir;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) mod main_thread;
pub(crate) mod os_notification;
pub(crate) mod rpc_host;
#[cfg(feature = "script-javascript")]
pub(crate) mod script_extensions;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) mod ui_effects;
