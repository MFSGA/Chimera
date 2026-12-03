//! Runtime application and lifecycle operations share one actor mailbox.
//! Lower host commands remain delegated to the CoreLifecycle ports.

mod actor;
pub(in crate::client) use actor::CompletedLifecycleOperation;
pub(in crate::client) use actor::spawn_with_profiles_and_content;
pub(crate) use actor::{
    CoreLifecycleOperationResult, CoreLifecycleStatus, RuntimeReconcilerClient,
};

pub(crate) mod apply;
pub(crate) use chimera_core::client::reconciler::attempt;
pub(in crate::client) use chimera_core::client::reconciler::authority;
pub(in crate::client) use chimera_core::client::reconciler::check;
pub(in crate::client) use chimera_core::client::reconciler::checked;
pub(crate) use chimera_core::client::reconciler::committed;
pub(crate) mod composition;
pub(crate) use chimera_core::client::reconciler::decision;
pub(in crate::client) use chimera_core::client::reconciler::inputs;
// Only isolated test fixtures still need the old CoreLifecycle validator.
#[cfg(test)]
pub(crate) mod legacy_check;
pub(in crate::client) mod legacy_source;
pub(crate) use chimera_core::client::reconciler::mutation;
pub(in crate::client) use chimera_core::client::reconciler::ports;
pub(in crate::client) use chimera_core::client::reconciler::preparation;
pub(crate) use chimera_core::client::reconciler::release;

pub(crate) use chimera_core::client::reconciler::startup;
pub(crate) use chimera_core::client::reconciler::state;
pub(crate) use chimera_core::client::reconciler::status;

// Pure upstream planner is already the single shared implementation in chimera-core.
pub(crate) use chimera_core::client::reconciler::plan::Conclusion;

pub(crate) mod workflow;
