use chimera_ipc::api::status::CoreState;
use serde::{Deserialize, Serialize};
use specta::Type;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RunType {
    /// Run as child process directly
    Normal,
    /// Run by Nyanpasu Service via a ipc call
    Service,
    // TODO: Not implemented yet
    /// Run as elevated process, if profile advice to run as elevated
    Elevated,
}

impl RunType {
    pub fn classify(enable_service: bool, connected: bool) -> Self {
        if enable_service && connected {
            Self::Service
        } else {
            Self::Normal
        }
    }
}
#[derive(Debug, Clone)]
pub struct CoreStatusSnapshot {
    pub state: CoreState,
    pub state_changed_at: i64,
    pub run_type: RunType,
    pub instance_id: Option<String>,
}

impl CoreStatusSnapshot {
    pub fn from_projection(status: crate::actor_v2::CoreStatusProjection) -> anyhow::Result<Self> {
        use crate::actor_v2::{endpoint::ExecutionHost, host_operations::project_service_status};
        use chimera_ipc::api::status::CoreStateDetail;
        let run_type = match status.host {
            ExecutionHost::Local => RunType::Normal,
            ExecutionHost::Service => RunType::Service,
        };
        let snapshot = status
            .snapshot
            .ok_or_else(|| anyhow::anyhow!("Core has not published a status"))?;
        if !matches!(
            snapshot.state,
            Some(CoreStateDetail::Running { .. } | CoreStateDetail::Stopped { .. })
        ) {
            return Err(
                crate::client::reconciler::attempt::OwnershipTransitionPending::waiting(
                    "Core status has not settled",
                )
                .into(),
            );
        }
        Ok(project_service_status(snapshot, run_type))
    }
}
