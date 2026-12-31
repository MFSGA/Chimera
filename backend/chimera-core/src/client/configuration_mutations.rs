//! Configuration mutation port for the composed host. The host retains its
//! existing transaction, mirror persistence and effect synchronization.
use chimera_config::{
    application::ChimeraAppConfigPatch,
    clash::config::{
        ClashConfigPatch,
        overrides::{ClashGuardOverridesPatch, Mode},
    },
};
use chimera_contracts::runtime::{
    CommitReceipt, Degradation, DegradationReason, MutationOutcome, RuntimeCommitStatus,
};

#[async_trait::async_trait]
pub trait ConfigurationMutations: Send + Sync {
    async fn patch_application(
        &self,
        patch: ChimeraAppConfigPatch,
    ) -> anyhow::Result<MutationOutcome<()>>;
    async fn patch_clash(&self, patch: ClashConfigPatch) -> anyhow::Result<MutationOutcome<()>>;
    async fn patch_overrides(
        &self,
        patch: chimera_config::clash::config::overrides::ClashGuardOverridesPatch,
    ) -> anyhow::Result<MutationOutcome<()>>;
}

pub(super) fn legacy_configuration_degradations(
    items: Vec<super::mutation_outcome::Degradation>,
) -> Vec<Degradation> {
    items
        .into_iter()
        .map(|item| Degradation {
            phase: item.phase,
            reason: DegradationReason::LegacyConfigurationFailure {
                legacy_code: item.code,
            },
            message: item.message,
            retryable: item.retryable,
        })
        .collect()
}

impl super::ChimeraClient {
    /// Ref's postcommit projection reads the completed runtime round, not
    /// the source-notification watermark. Transitional host paths without
    /// terminal evidence retain Pending; waiting never replays a mutation.
    pub(super) async fn configuration_outcome(
        &self,
        domain: super::reconciler::committed::SourceDomain,
        receipt: CommitReceipt,
        await_runtime: bool,
        degradations: Vec<super::mutation_outcome::Degradation>,
    ) -> MutationOutcome<()> {
        let extra = legacy_configuration_degradations(degradations);
        if await_runtime
            && receipt.runtime == RuntimeCommitStatus::Pending
            && let Some(watch) = self
                .reconciler()
                .and_then(|owner| owner.subscribe_reconciler())
            && let Ok(Some(settled)) = tokio::time::timeout(
                std::time::Duration::from_secs(10),
                super::reconciler::status::runtime_settled(watch, domain, receipt.source_version),
            )
            .await
        {
            return super::reconciler::status::outcome(receipt, Some(settled))
                .extend_degradations(extra);
        }
        MutationOutcome::from_parts((), extra).with_commit(receipt)
    }

    /// Ordinary preferences and system settings share the committed owner.
    pub async fn patch_app_config(
        &self,
        patch: ChimeraAppConfigPatch,
    ) -> anyhow::Result<MutationOutcome<()>> {
        if self.inner.network_automation.get().is_none()
            && patch
                .network_automation
                .as_ref()
                .is_some_and(|policy| policy.enabled)
        {
            anyhow::bail!("this host cannot observe its network");
        }
        anyhow::ensure!(
            patch.first_run.is_none(),
            "usage notice edits require the dedicated acceptance command"
        );
        anyhow::ensure!(
            patch.core_run_intent.is_none(),
            "core run intent requires the dedicated lifecycle command"
        );
        anyhow::ensure!(
            patch.remote_access.is_none(),
            "remote access edits require the dedicated command"
        );
        self.configuration_mutations()?
            .patch_application(patch)
            .await
    }

    /// Retain host authorization and transactional runtime validation.
    pub async fn patch_clash_config(
        &self,
        patch: ClashConfigPatch,
    ) -> anyhow::Result<MutationOutcome<()>> {
        self.configuration_mutations()?.patch_clash(patch).await
    }

    /// Update typed overrides, then refresh their dependent observations.
    pub async fn patch_runtime_overrides(
        &self,
        patch: ClashGuardOverridesPatch,
    ) -> anyhow::Result<MutationOutcome<()>> {
        anyhow::ensure!(!self.shutdown().is_cancelled(), "client is shutting down");
        let current = self.get_clash_config()?;
        let outcome = if patch
            .mode
            .is_some_and(|mode| mode == current.overrides.mode())
            && {
                use struct_patch::Status as _;
                let mut remaining = patch.clone();
                remaining.mode = None;
                remaining.is_empty()
            } {
            let failure = self.runtime_reconciler()?.interrupt_connections().await?;
            MutationOutcome::from_parts((), failure.into_iter().collect())
        } else {
            self.configuration_mutations()?
                .patch_overrides(patch)
                .await?
        };
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.refresh_stream_log_level().await;
        self.request_proxy_refresh();
        Ok(outcome)
    }

    /// A proxy-mode permission cannot write unrelated overrides.
    pub async fn set_proxy_mode(&self, mode: Mode) -> anyhow::Result<MutationOutcome<()>> {
        self.patch_runtime_overrides(mode.into()).await
    }

    // Mobile has no desktop effects actor to observe a Clash commit.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub async fn refresh_stream_log_level(&self) {
        match self.get_clash_config() {
            Ok(config) => {
                if let Err(error) = self
                    .streams()
                    .set_log_level(config.overrides.log_level())
                    .await
                {
                    tracing::warn!(%error, "failed to update the Clash logs WebSocket level");
                }
            }
            Err(error) => {
                tracing::warn!(%error, "failed to read Clash log level after config update");
            }
        }
    }
}
