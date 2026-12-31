use std::path::PathBuf;

use anyhow::Context;
use chimera_core::actor_v2::{
    endpoint::ExecutionHost,
    router::{CoreStatusProjection, EndpointConnectivity},
};
use chimera_ipc::api::status::CoreStateDetail;
use chimera_ipc::types::StatusInfo;
use once_cell::sync::Lazy;

use crate::utils::dirs::{app_config_dir, app_data_dir, app_install_dir};

pub mod control;
pub mod ipc;

#[cfg(test)]
#[path = "service_host_tests.rs"]
mod host_tests;

const SERVICE_NAME: &str = "chimera-service";

static SERVICE_PATH: Lazy<PathBuf> = Lazy::new(|| {
    let app_path = app_install_dir().unwrap();
    app_path.join(format!("{}{}", SERVICE_NAME, std::env::consts::EXE_SUFFIX))
});

/// Serialize explicit Local <-> Service core handoffs with health-check driven
/// reconciliation. This is intentionally narrower than upstream's ServiceActor:
/// Chimera only needs one transition owner here to keep the privileged Windows
/// TUN host stable while the legacy service backend remains in place.
pub(crate) static HOST_TRANSITION_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn normalize_path(path: &std::path::Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

pub fn is_service_runtime_owned(status: &StatusInfo<'_>) -> bool {
    let expected_config_dir = match app_config_dir() {
        Ok(path) => normalize_path(&path),
        Err(err) => {
            tracing::warn!(
                "failed to resolve app config dir for service compatibility check: {err:?}"
            );
            return false;
        }
    };
    let expected_data_dir = match app_data_dir() {
        Ok(path) => normalize_path(&path),
        Err(err) => {
            tracing::warn!(
                "failed to resolve app data dir for service compatibility check: {err:?}"
            );
            return false;
        }
    };

    let Some(server) = status.server.as_ref() else {
        return false;
    };

    let service_config_dir = normalize_path(server.runtime_infos.nyanpasu_config_dir.as_ref());
    let service_data_dir = normalize_path(server.runtime_infos.nyanpasu_data_dir.as_ref());

    expected_config_dir == service_config_dir && expected_data_dir == service_data_dir
}

/// Windows TUN preflight is a privileged host proof, not a request to
/// prefer the Service run type. The ref router must report a connected and
/// running endpoint with a stable process identity.
fn actor_core_running(status: &CoreStatusProjection) -> bool {
    matches!(status.connectivity, EndpointConnectivity::Connected)
        && status.snapshot.as_ref().is_some_and(|snapshot| {
            matches!(snapshot.state, Some(CoreStateDetail::Running { .. }))
                && snapshot.healthy != Some(false)
                && snapshot
                    .instance_id
                    .as_deref()
                    .is_some_and(|id| !id.is_empty())
        })
}

fn actor_service_core_running(status: &CoreStatusProjection) -> bool {
    status.host == ExecutionHost::Service && actor_core_running(status)
}

async fn converge_core_to_service_host_locked(
    client: &crate::client::ChimeraClient,
    ready_timeout: std::time::Duration,
    require_running_before: bool,
) -> anyhow::Result<()> {
    ipc::wait_until_ready(ready_timeout)
        .await
        .context("Chimera Service backend did not become ready")?;

    let before = client
        .refreshed_routed_core_status()
        .await
        .context("failed to inspect the ref CoreActor before Service host convergence")?;
    if require_running_before && !actor_core_running(&before) {
        anyhow::bail!("TUN on Windows requires a confirmed running CoreActor instance");
    }
    anyhow::ensure!(
        !matches!(
            before.connectivity,
            EndpointConnectivity::HandingOff { .. } | EndpointConnectivity::ShutDown
        ),
        "CoreActor is changing ownership; cannot admit another Service handoff"
    );

    if !actor_service_core_running(&before)
        && let Err(error) = client.reconcile_core().await
    {
        // Do not turn a refused handoff into a retry against a different owner.
        let shutdown = client.shutdown_child_token();
        let ready = client.service_status();
        if ready.is_ready()
            && !shutdown.is_cancelled()
            && let Ok(Ok(status)) = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                client.refreshed_routed_core_status(),
            )
            .await
            && status.host == ExecutionHost::Local
            && !matches!(
                status.connectivity,
                EndpointConnectivity::HandingOff { .. } | EndpointConnectivity::ShutDown
            )
            && client
                .get_app_config()
                .await
                .is_ok_and(|app| app.enable_service_mode)
            && !shutdown.is_cancelled()
            && {
                let current = client.service_status();
                current.is_ready() && current.ready_generation == ready.ready_generation
            }
        {
            client.request_runtime_rebuild();
        }
        return Err(error).context("failed to hand off the core to Chimera Service");
    }

    // Re-probe after the handoff. A daemon that disappears during rebuild must
    // never be treated as a valid privileged host merely because the core start
    // call itself returned successfully.
    ipc::wait_until_ready(std::time::Duration::from_secs(5))
        .await
        .context("Chimera Service became unavailable during core handoff")?;
    let after = client
        .refreshed_routed_core_status()
        .await
        .context("failed to verify the ref CoreActor after Service host convergence")?;
    if !actor_service_core_running(&after) {
        anyhow::bail!("CoreActor did not confirm a running Chimera Service host");
    }

    Ok(())
}

/// On Windows, TUN must run from the privileged Service host. This performs a
/// synchronous, fail-closed preflight before the TUN desired state is committed:
/// the daemon must be compatible and owned by this runtime, and the currently
/// running core must actually be handed off to `RunType::Service`.
pub(crate) async fn ensure_tun_host_ready(
    client: &crate::client::ChimeraClient,
) -> anyhow::Result<()> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = client;
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        let service_mode = client
            .get_app_config()
            .await
            .context("failed to read Service Mode before Windows TUN preflight")?
            .enable_service_mode;
        if !service_mode {
            anyhow::bail!("TUN on Windows requires Service Mode to be enabled");
        }

        let _transition = HOST_TRANSITION_LOCK.lock().await;
        let observation = ipc::refresh_state_now()
            .await
            .context("failed to probe Chimera Service for TUN")?;
        if !observation.is_ready()
            && observation.status != chimera_ipc::types::ServiceStatus::Running
        {
            anyhow::bail!(
                "Chimera Service must already be running before Windows TUN can be enabled"
            );
        }

        converge_core_to_service_host_locked(client, std::time::Duration::from_secs(3), true)
            .await
            .context("Windows TUN Service host preflight failed")
    }
}
