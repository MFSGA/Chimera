//! Compose the pinned ref CandidateCheck from the existing source owners and
//! Core-owned runtime session. Construction itself is read-only.
//!
//! Profiles production installs this gate through MutationCoordinator and
//! sends checked commits to the single RuntimeReconciler mailbox. Application and
//! Clash mutations still use their separate legacy runtime paths.

use std::sync::Arc;

use chimera_config::runtime::executor::ProfileContentSource;
use chimera_core::client::{
    reconciler::composition::{CandidateGateSources, production_candidate_gate},
    runtime_build::CoreSpecResolver,
};

use super::{check::CandidateCheck, ports::ScriptRunnerFactory};
use crate::{client::runtime::RuntimePaths, state::mutation::ProfileContentReader};

/// Assemble the Profiles production gate from the live source owners and the
/// canonical Core host. Only checked-source notifications consume its products;
/// no legacy SourceCommitted rebuild is sent for the same Profiles commit.
/// No fallback session or speculative source snapshot is ever constructed.
pub(in crate::client) fn prepare_production_gate(
    application: &crate::client::application::ApplicationClient,
    clash: &crate::client::clash_config::ClashConfigClient,
    profiles: ProfileContentReader,
    content: Arc<dyn ProfileContentSource + Send + Sync>,
    paths: RuntimePaths,
    core: &chimera_core::actor_v2::CoreClient,
    owner: &crate::client::reconciler::RuntimeReconcilerClient,
    core_specs: Arc<CoreSpecResolver>,
    scripts: Arc<ScriptRunnerFactory>,
) -> anyhow::Result<CandidateCheck> {
    let session = owner.runtime_preparation_session().ok_or_else(|| {
        anyhow::anyhow!("ref CandidateCheck requires the active Core-owned runtime session")
    })?;
    let sources = CandidateGateSources {
        application: application.committed_snapshot_handle()?,
        clash: clash.committed_snapshot_handle()?,
        profile_content: profiles,
        content,
        session,
        paths,
    };
    Ok(production_candidate_gate(
        sources,
        core,
        core_specs,
        scripts,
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

pub(crate) fn host_script_runner_factory() -> Arc<ScriptRunnerFactory> {
    Arc::new(|| Ok(Box::new(crate::enhance::EnhanceScriptRunner::new()?)))
}
