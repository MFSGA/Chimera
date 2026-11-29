//! Shared production application workflow, with the isolated TCC test fixture.
#[cfg(not(test))]
pub(in crate::client) use chimera_core::client::reconciler::application_workflow::NativeApplicationWorkflow as ApplicationWorkflow;
pub use chimera_core::client::reconciler::application_workflow::{ProfileRuntime, RecoveryContext};
#[cfg(test)]
#[path = "workflow_fixture.rs"]
mod fixture;
#[cfg(test)]
pub(in crate::client) use fixture::ApplicationWorkflow;
