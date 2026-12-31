//! Slot and catalog queries do not schedule downloads or publish a new cache.

use std::collections::BTreeSet;

use chimera_config::application::ClashCore;
use chimera_contracts::core_compat::{BlockReason, CorePolicy, CoreProvenance, POLICY_BYTES};

use serde::Serialize;
use specta::Type;
use strum::VariantArray;

use super::{ChimeraClient, Result};

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum CoreSource {
    Bundled,
    External,
    Managed,
    Missing,
    Invalid,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct CoreSlotSummary {
    pub core: ClashCore,
    pub selected: bool,
    pub version: Option<String>,
    pub source: CoreSource,
    pub blocked: Option<BlockReason>,
    pub unanchored: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct CoreSlot {
    pub summary: CoreSlotSummary,
    pub installed_tags: BTreeSet<String>,
}

impl ChimeraClient {
    /// Read only the selected slot for startup guidance, without changing run intent.
    pub async fn selected_core_block(&self) -> Option<BlockReason> {
        let core = self.application().snapshot().state.core;
        if !core.has_compatibility_policy() {
            return self
                .inner
                .core_versions
                .read(core)
                .await
                .err()
                .map(|_| BlockReason::InvalidRecord);
        }
        let policy: CorePolicy = match serde_json::from_slice(POLICY_BYTES) {
            Ok(policy) => policy,
            Err(_) => return Some(BlockReason::InvalidPolicy),
        };
        self.inner
            .core_versions
            .resolve(core)
            .await
            .and_then(|program| policy.check(&program.identity))
            .err()
    }

    pub async fn list_core_slots(&self) -> Result<Vec<CoreSlot>> {
        let policy: CorePolicy = serde_json::from_slice(POLICY_BYTES)?;
        let selected = self.application().snapshot().state.core;
        let mut out = Vec::new();
        for &core in ClashCore::VARIANTS {
            let mut installed_tags = BTreeSet::new();
            let mut unanchored = false;
            let (source, version, blocked) = if !core.has_compatibility_policy() {
                match self.inner.core_versions.read(core).await {
                    Ok(version) => (CoreSource::Bundled, Some(version), None),
                    Err(_) => (CoreSource::Invalid, None, Some(BlockReason::InvalidRecord)),
                }
            } else {
                match self.inner.core_versions.resolve(core).await {
                    Ok(program) => {
                        let source = match program.provenance {
                            None if program.bundled => CoreSource::Bundled,
                            None => CoreSource::External,
                            Some(CoreProvenance::Manifest { tags, anchored }) => {
                                installed_tags = tags;
                                unanchored = !anchored;
                                CoreSource::Managed
                            }
                        };
                        (
                            source,
                            Some(program.identity.version().to_owned()),
                            policy.check(&program.identity).err(),
                        )
                    }
                    Err(reason) => {
                        let source = if reason == BlockReason::Missing {
                            CoreSource::Missing
                        } else {
                            CoreSource::Invalid
                        };
                        (source, None, Some(reason))
                    }
                }
            };
            out.push(CoreSlot {
                summary: CoreSlotSummary {
                    core,
                    selected: core == selected,
                    source,
                    version,
                    blocked,
                    unanchored,
                },
                installed_tags,
            });
        }
        Ok(out)
    }
}
