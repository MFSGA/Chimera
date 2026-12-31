//! The application lifecycle owned by the composed client.
//!
//! Follows ref/backend/nyanpasu-core/src/client/app_lifecycle.rs: the
//! successful client becomes the shutdown owner; partial startup remains
//! owned by the Tauri composition root.

use super::ChimeraClient;

impl ChimeraClient {
    /// Publish the additional desktop projections after the shared startup report.
    pub(crate) async fn publish_startup_effects(&self) {
        // The ref actors, not desktop CoreFacade, own the current host and
        // Service phase. Surface those typed projections while the
        // application-level startup report retains Chimera's extra details.
        if let Some(status) = self.routed_core_status() {
            tracing::debug!(
                host = ?status.host,
                generation = status.generation,
                connectivity = ?status.connectivity,
                "ref Core Actor startup projection"
            );
        }
        {
            let status = self.inner.shared.service_status();
            tracing::debug!(phase = ?status.phase, "ref Service Actor startup projection");
        }

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.publish_full_effects().await;
    }

    /// Stops admission to all client-owned tasks. Repeated requests are safe.
    pub(crate) fn request_shutdown(&self) {
        self.inner.shared.close_candidate_inspection();
        chimera_core::client::app_lifecycle::request_shutdown(
            self.inner.shared.shutdown(),
            self.inner.shared.tasks(),
        );
    }

    /// Drains every client owner before stopping the core control plane.
    /// Unlike ref, retain the fallible shutdown result: Chimera's updater must
    /// not install a new binary if core shutdown is unconfirmed.
    pub(crate) async fn wait_shutdown(&self) -> anyhow::Result<()> {
        let result = chimera_core::client::app_lifecycle::wait_shutdown(
            self.inner.shared.tasks(),
            self.inner.shared.core().as_ref(),
            self.shutdown_core(),
            || self.routed_core_status(),
        )
        .await;
        self.inner.shared.release_candidate_inspection();
        result
    }
}
