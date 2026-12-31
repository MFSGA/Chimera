//! Desktop adapter of the shared ref configuration projection.
use super::ChimeraClient;
use chimera_core::client::{
    configuration::{ConfigurationStatus, SourceVersions},
    configuration_status::configuration_status,
};

impl ChimeraClient {
    pub(crate) fn configuration_status(&self) -> ConfigurationStatus {
        if let Ok(snapshot) = self.inner.shared.configuration_status_snapshot() {
            return snapshot;
        }
        // Direct clients can be constructed before all shared owners are connected.
        let evictions = self.inner.shared.candidate_evictions();
        let status = self.inner.reconciler().reconciler_status();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let effects = self.inner.effects.snapshot();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let effects = EffectsSnapshot::default();
        let sources = self
            .inner
            .shared
            .typed_profiles()
            .as_ref()
            .map(|profiles| profiles.sources())
            .unwrap_or_default();
        let source_versions = SourceVersions {
            application: self.inner.shared.application().snapshot().version,
            clash: self.inner.clash_config.snapshot().version,
            session: self.inner.shared.session_state().snapshot().version,
            profiles: self
                .inner
                .shared
                .typed_profiles()
                .as_ref()
                .map(|profiles| profiles.snapshot().revision())
                .unwrap_or_default(),
        };
        let mut snapshot = configuration_status(&status, &effects, sources, source_versions);
        self.inner
            .shared
            .filter_configuration_candidates(&mut snapshot, evictions);
        snapshot
    }

    pub(crate) async fn retry_configuration_runtime(&self) -> anyhow::Result<()> {
        self.inner.shared.retry_configuration_runtime().await
    }

    pub(crate) fn retry_configuration_effect(
        &self,
        kind: chimera_core::client::configuration::EffectKind,
    ) -> anyhow::Result<()> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            self.inner.effects.retry_now(kind).map_err(Into::into)
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let _ = kind;
            anyhow::bail!("desktop effects are unavailable")
        }
    }

    pub(crate) fn start_configuration_status_observer(&self) -> bool {
        // Configuration events belong to RPC. Only refresh the legacy proxy view here.
        let Some(mut rounds) = self
            .inner
            .shared
            .runtime_reconciler()
            .subscribe_reconciler()
        else {
            return true;
        };
        let shutdown = self.shutdown_child_token();
        let client = self.clone();
        let mut last_round = rounds
            .borrow_and_update()
            .recent
            .back()
            .map(|round| round.operation_id);
        self.spawn_tracked(async move {
            loop {
                tokio::select! {
                    biased;
                    () = shutdown.cancelled() => break,
                    result = rounds.changed() => if result.is_err() { break; }
                }
                let completed = rounds
                    .borrow_and_update()
                    .recent
                    .back()
                    .map(|round| round.operation_id);
                if completed != last_round {
                    last_round = completed;
                    client.inner.shared.proxies().invalidate();
                    client.inner.ui_sink.refresh_clash();
                }
            }
        })
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
use chimera_core::client::effects::actor::EffectsSnapshot;
