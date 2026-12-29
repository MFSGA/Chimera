use chimera_core::client::app_update::AppUpdateSnapshot;
use chimera_runtime_values::observation::ServiceStatusSummary;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct AppUpdateStateChanged(pub AppUpdateSnapshot);

#[derive(Debug, Clone, Serialize, Type, Event)]
pub struct ServiceStatusSummaryChangedEvent(pub ServiceStatusSummary);
