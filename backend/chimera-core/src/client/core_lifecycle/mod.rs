//! Shared lower lifecycle policy; it never owns an actor or Core receipt.
pub mod workflow;
pub use workflow::Ownership;
pub(crate) use workflow::effective_host;
pub const RECOVERY_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

pub mod ports;

pub mod apply;

pub mod status;

pub mod ownership;
pub mod service;

pub mod binary;
pub mod command;
pub mod executor;

pub use workflow::CoreLifecycleWorkflow;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod stale_proxy;

mod operations;

#[derive(Clone, Copy)]
pub enum ServiceOperation {
    Install,
    Start(std::time::Duration),
    Stop,
    Restart(std::time::Duration),
    Update,
    Uninstall,
}
