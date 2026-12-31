//! Slot and catalog queries do not schedule downloads or publish a new cache.

use std::collections::BTreeSet;

use chimera_config::application::ClashCore;
use chimera_contracts::core_compat::{BlockReason, CorePolicy, CoreProvenance, POLICY_BYTES};

use chimera_updater::catalog::{CoreCatalog, CoreVariantInfo};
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

#[derive(Debug, Clone, Serialize, Type)]
pub struct CatalogSlotSummary {
    pub core: ClashCore,
    pub version: Option<String>,
    pub blocked: Option<BlockReason>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct CatalogSlot {
    pub updated_at: String,
    pub summary: CatalogSlotSummary,
    pub selected_tags: BTreeSet<String>,
    pub variants: Vec<CoreVariantInfo>,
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
    async fn cached_catalog(&self) -> Result<Option<CoreCatalog>> {
        let cache = self.inner.paths.cache_dir().join("manifest/catalog.json");
        Ok(
            tokio::task::spawn_blocking(move || CoreCatalog::inspect_current(cache.as_std_path()))
                .await
                .map_err(chimera_owner_support::blocking::resume_panic)
                .map_err(anyhow::Error::from)??,
        )
    }

    pub async fn inspect_core_catalog(&self) -> Result<Vec<CatalogSlot>> {
        self.catalog_slots(None).await
    }
    pub async fn catalog_slots(&self, http: Option<&reqwest::Client>) -> Result<Vec<CatalogSlot>> {
        let Some(catalog) = self.cached_catalog().await? else {
            return Ok(Vec::new());
        };
        let current: CorePolicy = serde_json::from_slice(POLICY_BYTES)?;
        let target = self.app_updater()?.target_policy().await?;
        let mut choices = self.inner.application.snapshot().state.core_variants;

        let mut slots = Vec::with_capacity(ClashCore::VARIANTS.len());
        for &core in ClashCore::VARIANTS {
            if !core.has_compatibility_policy() {
                continue;
            }
            let installed = self.inner.core_versions.resolve(core).await.ok();
            let selected_tags = choices
                .remove(&core)
                .unwrap_or_else(|| catalog.default_tags(core));
            let variants = catalog
                .variants(core)
                .unwrap_or_default()
                .into_iter()
                .map(|variant| {
                    catalog.describe_variant(
                        core,
                        variant,
                        &current,
                        target.as_ref(),
                        installed.as_ref().map(|program| &program.identity),
                    )
                })
                .collect::<Vec<_>>();
            let chosen = variants.iter().find(|variant| {
                variant.tags.len() == selected_tags.len()
                    && variant
                        .tags
                        .iter()
                        .all(|tag| selected_tags.contains(&tag.id))
            });
            let mut summary = CatalogSlotSummary {
                core,
                version: chosen.and_then(|v| v.version.clone()),
                blocked: chosen.map_or(Some(BlockReason::UnsupportedSlot), |v| v.blocked),
            };
            // The legacy version-only interface cannot represent a deferred build.
            if let Some(http) = http
                && summary.version.is_none()
                && summary.blocked.is_none()
                && core.is_alpha()
            {
                match catalog
                    .plan_core(
                        http,
                        core,
                        Some(&selected_tags),
                        &current,
                        target.as_ref(),
                        installed.as_ref().map(|p| &p.identity),
                    )
                    .await
                {
                    Ok(plan) => summary.version = Some(plan.version().to_owned()),
                    Err(error) => {
                        tracing::warn!(%core,%error,"could not resolve signed rolling build")
                    }
                }
            }
            slots.push(CatalogSlot {
                updated_at: catalog.updated_at().to_rfc3339(),
                summary,
                selected_tags,
                variants,
            });
        }
        Ok(slots)
    }
    pub async fn set_core_variant(&self, core: ClashCore, tags: BTreeSet<String>) -> Result<()> {
        // Serialize read-modify-write of the single device preference across slots.
        anyhow::ensure!(core.has_compatibility_policy(), "unsupported slot");
        let _guard = self.inner.variant_write.lock().await;
        let catalog = self
            .cached_catalog()
            .await?
            .ok_or_else(|| anyhow::anyhow!("no verified core catalog"))?;
        catalog
            .resolve(core, Some(&tags))
            .map_err(anyhow::Error::from)?;
        let mut choices = self.inner.application.snapshot().state.core_variants;
        choices.insert(core, tags);
        self.inner
            .application
            .patch_typed(chimera_config::application::ChimeraAppConfigPatch {
                core_variants: Some(choices),
                ..Default::default()
            })
            .await?;
        Ok(())
    }
}
