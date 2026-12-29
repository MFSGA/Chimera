//! Desktop interaction owners and presentation mechanisms, assembled by setup.

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub mod deep_link;
pub mod first_run;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub mod instance;
