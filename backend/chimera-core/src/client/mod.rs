pub mod activity;
pub mod agent_skills;
pub mod clash_api;
pub mod clash_info;
mod clash_streams;
mod error;
use anyhow::Result;
pub use error::{ClashReadError, CoreLogReadError, ProfileSyncReadError};
pub mod convergence;
pub mod rule_provider_content;

pub mod app_update;

pub mod traffic_frames;

pub mod runtime_inspection;

pub mod artifact_snapshot;

pub mod runtime_build;

pub mod reconciler;

mod core_run_intent;
pub mod core_spec;

pub mod core_lifecycle;

pub mod ports;
pub mod runtime;
mod runtime_error;
pub mod runtime_recovery;

pub mod logs;

pub mod frontend_events;
pub mod session_state;

pub mod core_events;
pub mod event_sink;
pub use event_sink::{StateChanged, UiEventSink};

pub mod application;
pub mod clash_config;

pub mod mutation_outcome;

pub mod profiles;

pub mod effects;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod system_proxy;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod hotkey;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod network_automation;

pub mod configuration;

pub mod configuration_observation;
pub mod configuration_status;

pub mod app_lifecycle;
pub mod composition;

pub mod direct_egress;
pub mod geo_mode;
pub mod traffic;

pub mod host_adapters;

mod facade;
pub use facade::{
    ChimeraClient, ClientParts, WeakChimeraClient, auto_activation_failure_degradation,
};

pub mod application_operations;

pub mod clash_operations;

pub mod jobs;

// Compatibility for consumers of the earlier read-only module path.
pub mod profile_sync_summary {
    pub use super::jobs::{
        ProfileSyncSummary, SyncOutcomeKind, SyncRunPageSummary, SyncRunStateSummary,
        SyncRunSummary,
    };
}

pub mod configuration_mutations;

pub mod local_socket;

pub mod http_server;
pub mod remote_access;
