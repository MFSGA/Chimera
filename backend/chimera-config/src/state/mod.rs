//! Persistent state recovered at startup and persisted independently from application config.

pub mod window;

use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;
use struct_patch::Patch;

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type, Patch)]
#[patch(attribute(serde_with::skip_serializing_none))]
#[patch(attribute(derive(Debug, Default, Serialize, Deserialize, specta::Type)))]
pub struct PersistentState {
    #[serde(default)]
    pub detached_sections: std::collections::BTreeSet<crate::application::NavigationSection>,
    pub window_state: BTreeMap<window::WindowLabel, window::WindowState>,
}
