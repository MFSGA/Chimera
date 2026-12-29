//! Compatibility fixtures delegate validation to the shared read-only gate.
#[cfg(test)]
use crate::{client::core_lifecycle::ports::CoreLifecyclePort, state::mutation::DomainChange};
#[cfg(test)]
use anyhow::Result;
#[cfg(test)]
use chimera_config::profile::Profiles;
#[cfg(test)]
use chimera_contracts::{mutation::ConfigDomain, runtime_error::RuntimeError};
#[cfg(test)]
use chimera_core::client::reconciler::legacy_check::domain_name;
#[allow(unused_imports)]
pub use chimera_core::client::reconciler::legacy_check::{
    check_candidate, check_domain_candidate, require_passed, typed_gate_error,
};
#[cfg(test)]
use chimera_core::state::{StateSnapshot, Version};

/// Ref CandidateCheck boundary adapted to Chimera's typed source clients.
#[cfg(test)]
pub(crate) struct CandidateCheck {
    core: std::sync::Arc<dyn CoreLifecyclePort>,
    application: super::super::application::ApplicationClient,
    clash: super::super::clash_config::ClashConfigClient,
    profile_content: crate::state::mutation::ProfileContentReader,
    profiles: StateSnapshot<Profiles>,
    profiles_dir: tempfile::TempDir,
    lifecycle: std::sync::Arc<dyn chimera_core::client::reconciler::facade::RuntimeReconciler>,
}

#[cfg(test)]
impl CandidateCheck {
    pub(crate) fn new(
        core: std::sync::Arc<dyn CoreLifecyclePort>,
        application: super::super::application::ApplicationClient,
        clash: super::super::clash_config::ClashConfigClient,
        profile_content: crate::state::mutation::ProfileContentReader,
        profiles: StateSnapshot<Profiles>,
        lifecycle: std::sync::Arc<dyn chimera_core::client::reconciler::facade::RuntimeReconciler>,
    ) -> Self {
        Self {
            core,
            application,
            clash,
            profile_content,
            profiles,
            profiles_dir: tempfile::tempdir().expect("isolated candidate profiles"),
            lifecycle,
        }
    }
}

#[cfg(test)]
#[async_trait::async_trait]
impl crate::state::mutation::RuntimeGate for CandidateCheck {
    async fn check(
        &self,
        candidate: crate::state::mutation::RuntimeCandidate,
    ) -> Result<(), std::sync::Arc<RuntimeError>> {
        let domain = domain_name(&candidate.change);
        let clash = match &candidate.change {
            DomainChange::Clash { candidate } => candidate.as_ref().clone(),
            _ => self
                .clash
                .get()
                .map_err(|error| typed_gate_error(domain, error))?,
        };
        check_domain_candidate(
            self.core.as_ref(),
            self.application.get_typed(),
            clash,
            &self.profiles,
            Some(&self.profile_content),
            candidate,
            crate::core::service::ipc::get_ipc_state().is_connected(),
            || Ok(self.profiles_dir.path().to_owned()),
        )
        .await
    }

    fn committed(&self, domain: ConfigDomain, version: Version) {
        use crate::client::reconciler::committed::SourceDomain;
        let source = match domain {
            ConfigDomain::Application => SourceDomain::Application,
            ConfigDomain::Clash => SourceDomain::Clash,
            ConfigDomain::Profiles => SourceDomain::Profiles,
        };
        // Only a durable, published source commit reaches this path. The
        // existing lifecycle mailbox still owns runtime application/retry.
        self.lifecycle
            .source_committed(source, *version.as_ref(), true);
    }
}
