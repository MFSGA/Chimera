//! Configuration-sync command adapters.
//!
//! The namespace exposes nothing beyond the desktop: a browser caller must not
//! be able to redirect a device's configuration to another endpoint or read
//! conflict contents. Exposure to WebUI or the local socket is a separate,
//! reviewed opt-in.

chimera_rpc::namespace!(expose = []);

use chimera_contracts::sync::{ProviderKind, ProviderSecrets, SyncSettings};
use chimera_core::{
    client::ChimeraClient,
    sync::{SettingsReply, SnapshotSummary},
};
use chimera_runtime_values::sync::{
    SyncConflict, SyncConnectionReport, SyncDevice, SyncResolution, SyncStatus,
};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{error::Result, registry::RpcState};

// The sync status carries blocked item paths, which are local names.
chimera_rpc::resource!(event "sync-status-changed-event", targets = [desktop], sensitive);

/// The sync status, without the credentials a provider may hold.
#[chimera_rpc::rpc(expose = [], query)]
#[specta::specta]
pub async fn get_sync_status(client: RpcState<'_, ChimeraClient>) -> Result<SyncStatus> {
    Ok(client.sync_status().await?)
}

/// Settings, whether credentials exist, and the provider kinds this build has.
#[chimera_rpc::rpc(expose = [], query, sensitive)]
#[specta::specta]
pub async fn get_sync_settings(client: RpcState<'_, ChimeraClient>) -> Result<SyncSettingsView> {
    let reply: SettingsReply = client.sync_settings().await?;
    Ok(SyncSettingsView::from(reply))
}

/// Provider kinds compiled into this build.
#[chimera_rpc::rpc(expose = [], query)]
#[specta::specta]
pub async fn get_sync_provider_kinds(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Vec<ProviderKind>> {
    let settings = client.sync_settings().await?;
    Ok(settings.provider_kinds)
}

/// Open conflicts with both values.
#[chimera_rpc::rpc(expose = [], query, sensitive)]
#[specta::specta]
pub async fn list_sync_conflicts(client: RpcState<'_, ChimeraClient>) -> Result<Vec<SyncConflict>> {
    Ok(client.list_sync_conflicts().await?)
}

/// Pre-image snapshots this device took.
#[chimera_rpc::rpc(expose = [], query)]
#[specta::specta]
pub async fn list_sync_snapshots(
    client: RpcState<'_, ChimeraClient>,
) -> Result<Vec<SnapshotSummary>> {
    Ok(client.list_sync_snapshots())
}

/// Devices that committed to the vault, newest first; names are user-chosen.
#[chimera_rpc::rpc(expose = [], query, sensitive)]
#[specta::specta]
pub async fn list_sync_devices(client: RpcState<'_, ChimeraClient>) -> Result<Vec<SyncDevice>> {
    Ok(client.list_sync_devices().await?)
}

/// Saves the provider, its secrets and the sync options.
#[chimera_rpc::rpc(expose = [])]
#[specta::specta]
pub async fn configure_sync(
    client: RpcState<'_, ChimeraClient>,
    settings: SyncSettings,
    secrets: Option<SyncSecrets>,
) -> Result<()> {
    Ok(client
        .configure_sync(settings, secrets.map(Into::into))
        .await?)
}

/// Checks reachability and credentials without saving anything, and reports
/// the vault the endpoint already holds.
#[chimera_rpc::rpc(expose = [])]
#[specta::specta]
pub async fn test_sync_connection(
    client: RpcState<'_, ChimeraClient>,
    settings: SyncSettings,
    secrets: Option<SyncSecrets>,
) -> Result<SyncConnectionReport> {
    Ok(client
        .test_sync_connection(settings, secrets.map(Into::into))
        .await?)
}

/// Runs the first cycle and keeps syncing.
#[chimera_rpc::rpc(expose = [])]
#[specta::specta]
pub async fn enable_sync(client: RpcState<'_, ChimeraClient>) -> Result<SyncRunView> {
    Ok(client.enable_sync().await?.into())
}

/// Stops syncing; local data and the remote vault stay.
#[chimera_rpc::rpc(expose = [])]
#[specta::specta]
pub async fn disable_sync(client: RpcState<'_, ChimeraClient>) -> Result<()> {
    Ok(client.disable_sync().await?)
}

/// Runs one cycle now.
#[chimera_rpc::rpc(expose = [])]
#[specta::specta]
pub async fn sync_now(client: RpcState<'_, ChimeraClient>) -> Result<SyncRunView> {
    Ok(client.sync_now().await?.into())
}

/// Records several conflict resolutions and runs one cycle; an unknown
/// conflict id records none of them.
#[chimera_rpc::rpc(expose = [])]
#[specta::specta]
pub async fn resolve_sync_conflicts(
    client: RpcState<'_, ChimeraClient>,
    resolutions: Vec<SyncResolution>,
) -> Result<SyncRunView> {
    Ok(client.resolve_sync_conflicts(resolutions).await?.into())
}

/// Re-applies a snapshot's pre-images; the next cycle pushes them.
#[chimera_rpc::rpc(expose = [])]
#[specta::specta]
pub async fn restore_sync_snapshot(
    client: RpcState<'_, ChimeraClient>,
    snapshot_id: String,
) -> Result<()> {
    Ok(client.restore_sync_snapshot(snapshot_id).await?)
}

/// The settings view: no secret value can appear in it.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct SyncSettingsView {
    pub settings: SyncSettings,
    pub credentials_present: bool,
    pub provider_kinds: Vec<ProviderKind>,
}

impl From<SettingsReply> for SyncSettingsView {
    fn from(reply: SettingsReply) -> Self {
        Self {
            settings: reply.settings,
            credentials_present: reply.credentials_present,
            provider_kinds: reply.provider_kinds,
        }
    }
}

/// Write-only credentials: accepted, never returned.
#[derive(Clone, Serialize, Deserialize, Type)]
pub struct SyncSecrets {
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub secret_access_key: Option<String>,
}

impl From<SyncSecrets> for ProviderSecrets {
    fn from(secrets: SyncSecrets) -> Self {
        let mut provider = ProviderSecrets::default();
        if let Some(password) = secrets.password {
            provider = provider.with(
                "password",
                chimera_contracts::auth::SecretString::new(password),
            );
        }
        if let Some(key) = secrets.secret_access_key {
            provider = provider.with(
                "secret_access_key",
                chimera_contracts::auth::SecretString::new(key),
            );
        }
        provider
    }
}

/// One cycle's outcome, without conflict contents.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct SyncRunView {
    pub outcome: Option<chimera_runtime_values::sync::SyncOutcome>,
    pub pushed: u32,
    pub pulled: u32,
    pub merged: u32,
    pub blocked: Vec<chimera_runtime_values::sync::BlockedItem>,
    pub conflicts: u32,
}

impl From<chimera_core::sync::CycleReport> for SyncRunView {
    fn from(report: chimera_core::sync::CycleReport) -> Self {
        Self {
            outcome: report.outcome,
            pushed: report.pushed,
            pulled: report.pulled,
            merged: report.merged,
            blocked: report.blocked,
            conflicts: report.conflicts.len() as u32,
        }
    }
}
