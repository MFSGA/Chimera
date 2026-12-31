//! Compose the pinned ref CandidateCheck from the existing source owners and
//! Core-owned runtime session. Construction itself is read-only.
//!
//! The desktop facade and profile gate use one RuntimeBuildService.

use std::sync::Arc;

use chimera_core::client::{
    reconciler::composition::{CandidateGateSources, production_candidate_gate},
    runtime_build::CoreSpecResolver,
};

use super::check::CandidateCheck;
#[cfg(not(feature = "script-javascript"))]
use super::ports::ScriptRunnerFactory;
use crate::state::mutation::ProfileContentReader;

/// Assemble the Profiles production gate from the live source owners and the
/// canonical Core host. Only checked-source notifications consume its products;
/// no legacy SourceCommitted rebuild is sent for the same Profiles commit.
/// No fallback session or speculative source snapshot is ever constructed.
pub(in crate::client) fn prepare_production_gate(
    application: &crate::client::application::ApplicationClient,
    clash: &crate::client::clash_config::ClashConfigClient,
    profiles: ProfileContentReader,
    builder: Arc<chimera_core::client::runtime_build::RuntimeBuildService>,
    core: &chimera_core::actor_v2::CoreClient,
    service: chimera_core::actor_v2::service_actor::ServiceClient,
    reader: Arc<dyn chimera_contracts::core_version::CoreVersionReader>,
    owner: &crate::client::reconciler::RuntimeReconcilerClient,
) -> anyhow::Result<CandidateCheck> {
    let session = owner.runtime_preparation_session().ok_or_else(|| {
        anyhow::anyhow!("ref CandidateCheck requires the active Core-owned runtime session")
    })?;
    let sources = CandidateGateSources {
        application: application.committed_snapshot_handle()?,
        clash: clash.committed_snapshot_handle()?,
        profile_content: profiles,
        builder,
        session,
    };
    Ok(production_candidate_gate(
        sources,
        core,
        service,
        reader,
        owner.checked_inbox()?,
    ))
}

pub(crate) fn host_core_spec_resolver() -> Arc<CoreSpecResolver> {
    Arc::new(|core| {
        chimera_core::client::core_spec::resolve_with(core, |choice, core_type| {
            if *choice == chimera_config::application::ClashCore::ChimeraClientAlpha {
                let name = format!("chimera-client-alpha{}", std::env::consts::EXE_SUFFIX);
                crate::core::clash::core::find_binary_path_by_name(&name)
            } else {
                crate::core::clash::core::find_binary_path(core_type)
            }
        })
    })
}

#[cfg(not(feature = "script-javascript"))]
pub(crate) fn host_script_runner_factory() -> Arc<ScriptRunnerFactory> {
    Arc::new(|| Ok(Box::new(crate::enhance::EnhanceScriptRunner::new()?)))
}
