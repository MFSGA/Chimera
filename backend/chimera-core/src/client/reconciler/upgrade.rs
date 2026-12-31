//! Serialize the final update decision with core replacement without owning the installer.

use std::sync::Arc;

use crate::actor_v2::endpoint::ExecutionHost;
use chimera_config::application::ClashCore;
use chimera_contracts::{
    core_compat::{BlockReason, CorePolicy, POLICY_BYTES},
    core_version::CoreVersionReader,
};

use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard};

use crate::client::app_update::UpgradeGate;

pub(crate) struct CoreUpgradeGate {
    pub(crate) handoff: Arc<tokio::sync::RwLock<()>>,
    pub(crate) application: crate::client::application::ApplicationClient,
    pub(crate) core: Arc<dyn crate::client::core_lifecycle::ports::CoreLifecyclePort>,
    pub(crate) reader: Arc<dyn CoreVersionReader>,
}

impl CoreUpgradeGate {
    pub(super) async fn check_upgrade(
        &self,
        reader: &dyn CoreVersionReader,
        target: &CorePolicy,
    ) -> Result<OwnedRwLockWriteGuard<()>, BlockReason> {
        let lease = self
            .handoff
            .clone()
            .try_write_owned()
            .map_err(|_| BlockReason::Busy)?;
        let app = self.application.snapshot().state;
        let core = app.core;
        let resolved = reader.resolve(core).await?;
        // Only the default core is guaranteed to be included in every future bundle.
        if resolved.provenance.is_none() && core != ClashCore::Mihomo {
            return Err(BlockReason::Missing);
        }
        let installed: CorePolicy =
            serde_json::from_slice(POLICY_BYTES).map_err(|_| BlockReason::InvalidPolicy)?;
        installed.check(&resolved.identity)?;
        target.check(&resolved.identity)?;
        let endpoint = self
            .core
            .install_endpoint(app.enable_service_mode)
            .await
            .map_err(|_| BlockReason::ServiceNotReady)?;
        if endpoint.host() == ExecutionHost::Service {
            endpoint
                .verify_enrollment(&resolved.identity)
                .await
                .map_err(|error| match error.kind {
                    Some(chimera_core_manager::CoreErrorKind::Busy) => BlockReason::Busy,
                    Some(chimera_core_manager::CoreErrorKind::UnsupportedSlot) => {
                        BlockReason::UnsupportedSlot
                    }
                    _ => BlockReason::ServiceNotReady,
                })?;
        }
        Ok(lease)
    }
}

#[async_trait::async_trait]
impl UpgradeGate for CoreUpgradeGate {
    async fn admit(&self, policy: &CorePolicy) -> Result<OwnedRwLockWriteGuard<()>, BlockReason> {
        self.check_upgrade(self.reader.as_ref(), policy).await
    }
}

impl super::RuntimeReconcilerClient {
    pub(crate) fn reserve_change(&self) -> Result<OwnedRwLockReadGuard<()>, BlockReason> {
        self.0
            .handoff
            .clone()
            .try_read_owned()
            .map_err(|_| BlockReason::Busy)
    }
}
