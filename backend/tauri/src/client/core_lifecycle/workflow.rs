pub(in crate::client) use crate::client::reconciler::legacy_source::ApplicationPatchResult;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(in crate::client) type Command = chimera_core::client::core_lifecycle::command::Command<
    crate::client::system_proxy::SystemProxyClient,
>;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(in crate::client) type Command = chimera_core::client::core_lifecycle::command::Command<()>;

// ref apply_prepared owns post-Core one-shot effects. The sole lifecycle
// Actor still decides when its final source/version fence permits completion.
pub(in crate::client) use crate::client::reconciler::apply::CheckedConnectionEffect;

#[cfg(not(test))]
pub(in crate::client) use chimera_core::client::core_lifecycle::state::CoreLifecycleState as CoreLifecycleWorkflow;
#[cfg(test)]
pub(in crate::client) use fixture::CoreLifecycleWorkflow;
#[cfg(test)]
#[path = "workflow_fixture.rs"]
mod fixture;
