//! Shared values and ports for consumers and implementations outside the application core.

pub mod auth;
pub mod bundle_metadata;
pub mod candidate;
pub mod core_compat;
pub mod core_install;
pub mod core_spec;
pub mod core_version;
pub mod elevation;
pub mod execution_host;
pub mod mutation;
pub mod net;
pub mod network_automation;
pub mod network_environment;
pub mod ports;
pub mod profiles;
pub mod publish;
pub mod rule_providers;
pub mod runtime;
pub mod runtime_error;
pub mod service;
pub mod sync;
pub mod system_dns;
pub mod system_proxy;

#[cfg(test)]
mod os_port_contract_tests;

/// Preserve the original library failure cause in typed network errors.
pub type BoxedCause = Box<dyn std::error::Error + Send + Sync + 'static>;
pub mod storage;

pub mod logs;

pub mod local_networks;

pub mod node_probe;
