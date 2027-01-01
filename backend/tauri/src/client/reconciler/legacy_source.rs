//! Isolated legacy select-core fixture. Production source operations are shared.
#[cfg(test)]
use crate::{client::core_lifecycle::CoreLifecycleWorkflow, config::chimera::ClashCore};
#[cfg(test)]
pub use chimera_core::client::core_lifecycle::command::ApplicationPatchResult;
#[cfg(test)]
use std::sync::Arc;
#[cfg(test)]
impl CoreLifecycleWorkflow {
    #[cfg(test)]
    pub(in crate::client) async fn select_core(&self, core: ClashCore) -> anyhow::Result<()> {
        let Some(profiles) = &self.profiles else {
            return self.core.change_core(core).await;
        };

        let previous_app = self.application.snapshot().state;
        let mut candidate_app = previous_app.clone();
        candidate_app.core = core;
        let profile_snapshot = Arc::new(profiles.load().state.clone());
        let clash = self.clash.snapshot().state;
        let (candidate_target, candidate_app, candidate_clash, candidate_profiles, staged_content) =
            self.capture_reconcile_target(
                candidate_app,
                clash.clone(),
                profile_snapshot.clone(),
                Default::default(),
            )
            .await?;
        let run_type = crate::core::RunType::classify(
            candidate_app.enable_service_mode,
            crate::core::service::ipc::get_ipc_state().is_connected(),
        );

        self.core
            .reconcile_with_profile_source(
                candidate_clash,
                core,
                run_type,
                Some((candidate_profiles, candidate_app.clone(), staged_content)),
                Some(candidate_target),
                false,
            )
            .await?;

        if let Err(error) = async {
            self.application
                .patch(chimera_config::application::ChimeraAppConfigPatch {
                    core: Some(candidate_app.core),
                    ..Default::default()
                })
                .await?;
            crate::config::core::Config::verge().data().save_file()?;
            crate::core::handle::Handle::refresh_verge();
            Ok::<(), anyhow::Error>(())
        }
        .await
        {
            let previous_core = previous_app.core;
            let (previous_target, previous_app, previous_clash, previous_profiles, staged_content) =
                self.capture_reconcile_target(
                    previous_app,
                    clash,
                    profile_snapshot,
                    Default::default(),
                )
                .await?;
            let rollback = self
                .core
                .reconcile_with_profile_source(
                    previous_clash,
                    previous_core,
                    run_type,
                    Some((previous_profiles, previous_app, staged_content)),
                    Some(previous_target),
                    false,
                )
                .await;
            return match rollback {
                Ok(()) => Err(error),
                Err(rollback_error) => Err(anyhow::anyhow!(
                    "failed to persist selected core: {error}; failed to restore the previous Profile runtime: {rollback_error}"
                )),
            };
        }
        Ok(())
    }
}
