//! Desktop adapter of the shared ref configuration projection.
use super::ChimeraClient;
use chimera_core::client::{
    configuration::{ConfigurationStatus, SourceVersions},
    configuration_status::configuration_status,
};

impl ChimeraClient {
    pub(crate) fn configuration_status(&self) -> ConfigurationStatus {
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
            self.inner.effects.retry_now(kind)
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let _ = kind;
            anyhow::bail!("desktop effects are unavailable")
        }
    }

    pub(crate) fn start_configuration_status_observer(&self) -> bool {
        let Some(reconciler) = self.inner.reconciler().subscribe_reconciler() else {
            return true;
        };
        let Some(profiles) = self.inner.shared.typed_profiles().as_ref() else {
            return true;
        };
        let sources = profiles.subscribe_sources();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let effects = Some(self.inner.effects.subscribe());
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let effects: Option<tokio::sync::watch::Receiver<EffectsSnapshot>> = None;
        let shutdown = self.shutdown_child_token();
        let client = self.clone();
        // The source write may precede the applied runtime. Keep the desktop
        // refresh tied to completed rounds, including coalesced watch updates.
        let rounds = reconciler.clone();
        let mut last_round = rounds
            .borrow()
            .recent
            .back()
            .map(|round| round.operation_id);
        self.spawn_tracked(async move {
            chimera_core::client::configuration_status::observe_configuration_status(
                reconciler,
                sources,
                effects,
                client.inner.shared.subscribe_refused_changes(),
                client.inner.shared.subscribe_candidate_evictions(),
                shutdown,
                || {
                    let status = client.configuration_status();
                    client.inner.ui_sink.configuration_status_changed(&status);
                    status
                },
                |summary| {
                    let completed = rounds
                        .borrow()
                        .recent
                        .back()
                        .map(|round| round.operation_id);
                    if completed != last_round {
                        last_round = completed;
                        client.inner.shared.proxies().invalidate();
                        client.inner.ui_sink.refresh_clash();
                    }
                    client
                        .inner
                        .ui_sink
                        .configuration_status_summary_changed(summary)
                },
            )
            .await;
        })
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
use chimera_core::client::effects::actor::EffectsSnapshot;
