//! Desktop interaction owners and presentation mechanisms, assembled by setup.

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub mod deep_link;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod effects;
pub mod first_run;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod hotkey;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub mod instance;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod main_thread;
pub mod section_windows;
#[cfg(all(desktop, test))]
pub(crate) mod test_process;
