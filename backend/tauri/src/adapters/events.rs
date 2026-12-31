use chimera_core::client::app_update::AppUpdateSnapshot;
use chimera_rpc_protocol::EventName;
use chimera_runtime_values::observation::ServiceStatusSummary;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use tauri_specta::Event;

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct AppUpdateStateChanged(pub AppUpdateSnapshot);

#[derive(Debug, Clone, Serialize, Type, Event)]
pub struct ServiceStatusSummaryChangedEvent(pub ServiceStatusSummary);

/// Keep full configuration and Service diagnostics off the window broadcast.
/// Desktop log listeners consume the safe status directly under their original name.
pub(super) fn desktop_event<'a>(
    name: &'a str,
    payload: &'a Value,
) -> anyhow::Result<Option<(&'a str, &'a Value)>> {
    Ok(match EventName::from_name(name) {
        Some(EventName::ConfigurationStatusChanged | EventName::ServiceStatusChanged) => None,
        Some(EventName::CoreLogsChanged) => Some((
            crate::core::clash::CoreLogsChangedEvent::NAME,
            payload
                .get("status")
                .ok_or_else(|| anyhow::anyhow!("missing core log status"))?,
        )),
        _ => Some((name, payload)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_keeps_diagnostics_private_and_preserves_its_log_event() {
        let payload = serde_json::json!({"status":{"has_error": false}});
        for event in [
            EventName::ConfigurationStatusChanged,
            EventName::ServiceStatusChanged,
        ] {
            assert!(desktop_event(event.as_str(), &payload).unwrap().is_none());
        }
        assert_eq!(
            desktop_event(EventName::ServiceStatusSummaryChanged.as_str(), &payload).unwrap(),
            Some(("service-status-summary-changed-event", &payload)),
        );
        assert_eq!(
            desktop_event(EventName::CoreLogsChanged.as_str(), &payload).unwrap(),
            Some(("core-logs-changed-event", &payload["status"])),
        );
    }
}

/// Full sync status, revisioned so a delayed read cannot replace a newer value.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "sync-status-changed-event")]
pub struct SyncStatusChanged(pub chimera_runtime_values::sync::SyncStatus);

/// Desktop-only changes, including private view state.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "activity-changed")]
pub struct ActivityChanged(pub chimera_runtime_values::activity::ActivityDelta);

/// Independent, system-only activity changes.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(transparent)]
#[tauri_specta(event_name = "activity-summary-changed")]
pub struct ActivitySummaryChanged(pub chimera_runtime_values::activity::ActivitySummaryDelta);
