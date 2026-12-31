use std::{collections::HashMap, sync::Arc};

use crate::{
    client::ChimeraClient,
    config::chimera::ClashCore,
    utils::candy::{ReqwestSpeedTestExt, parse_gh_url},
};
use anyhow::{Result, anyhow};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use specta::Type;

mod instance;
mod shared;
mod transaction;

pub use instance::UpdaterSummary;

pub fn recover_interrupted_update() {
    match transaction::read() {
        Ok(Some(transaction)) => {
            tracing::warn!(
                phase = ?transaction.phase,
                core_type = %transaction.core_type,
                "found interrupted update transaction"
            );
        }
        Ok(None) => {}
        Err(error) => {
            tracing::warn!(%error, "failed to read update transaction");
        }
    }
}

pub struct UpdaterManager {
    manifest_version: ManifestVersion,
    client: reqwest::Client,
    mirror: Arc<parking_lot::RwLock<Option<(String, u64)>>>,
    instances: Arc<DashMap<usize, Arc<instance::Updater>>>,
}

impl Default for UpdaterManager {
    fn default() -> Self {
        Self {
            manifest_version: ManifestVersion::default(),
            client: crate::utils::candy::get_reqwest_client().unwrap(),
            mirror: Arc::new(parking_lot::RwLock::new(None)),
            instances: Arc::new(DashMap::new()),
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ManifestVersion {
    manifest_version: u64,
    latest: ManifestVersionLatest,
    arch_template: ArchTemplate,
    updated_at: String,
}

// TODO: manifest v2 should be kebad-case
#[derive(Deserialize, Serialize, Clone, Debug, Type)]
pub struct ManifestVersionLatest {
    mihomo: String,
    mihomo_alpha: String,
    clash_rs: String,
    chimera_client: String,
    #[serde(default)]
    chimera_client_alpha: String,
    clash_rs_alpha: String,
    clash_premium: String,
}

#[derive(Deserialize, Serialize, Default, Clone, Debug)]
pub struct ArchTemplate {
    mihomo: HashMap<String, String>,
    mihomo_alpha: HashMap<String, String>,
    clash_rs: HashMap<String, String>,
    clash_rs_alpha: HashMap<String, String>,
    clash_premium: HashMap<String, String>,
    chimera_client: HashMap<String, String>,
    #[serde(default)]
    chimera_client_alpha: HashMap<String, String>,
}

impl Default for ManifestVersion {
    fn default() -> Self {
        Self {
            manifest_version: 0,
            latest: ManifestVersionLatest::default(),
            arch_template: ArchTemplate::default(),
            updated_at: String::new(),
        }
    }
}

impl Default for ManifestVersionLatest {
    fn default() -> Self {
        Self {
            mihomo: String::new(),
            mihomo_alpha: String::new(),
            clash_rs: String::new(),
            chimera_client: String::new(),
            chimera_client_alpha: String::new(),
            clash_rs_alpha: String::new(),
            clash_premium: String::new(),
        }
    }
}

fn chimera_client_alpha_asset_version<'a>(
    alpha_version: &'a str,
    stable_version: &'a str,
) -> Option<&'a str> {
    if alpha_version.is_empty() {
        return Some(stable_version.trim_start_matches('v'));
    }

    let (asset_version, sha) = alpha_version.split_once("-alpha+sha.")?;
    if semver::Version::parse(asset_version).is_err()
        || !(7..=40).contains(&sha.len())
        || !sha.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }

    Some(asset_version)
}

impl ManifestVersion {
    fn get_matches(&self, core_type: &ClashCore) -> Option<(String, shared::CoreTypeMeta)> {
        let arch = shared::get_arch().ok()?;
        match core_type {
            ClashCore::ClashPremium => Some((
                self.arch_template
                    .clash_premium
                    .get(arch)?
                    .clone()
                    .replace("{}", &self.latest.clash_premium),
                shared::CoreTypeMeta::ClashPremium(self.latest.clash_premium.clone()),
            )),
            ClashCore::Mihomo => Some((
                self.arch_template
                    .mihomo
                    .get(arch)?
                    .clone()
                    .replace("{}", &self.latest.mihomo),
                shared::CoreTypeMeta::Mihomo(self.latest.mihomo.clone()),
            )),
            ClashCore::MihomoAlpha => Some((
                self.arch_template
                    .mihomo_alpha
                    .get(arch)?
                    .clone()
                    .replace("{}", &self.latest.mihomo_alpha),
                shared::CoreTypeMeta::MihomoAlpha,
            )),
            ClashCore::ClashRs => Some((
                self.arch_template
                    .clash_rs
                    .get(arch)?
                    .clone()
                    .replace("{}", &self.latest.clash_rs),
                shared::CoreTypeMeta::ClashRs(self.latest.clash_rs.clone()),
            )),
            ClashCore::ChimeraClient => Some((
                self.arch_template
                    .chimera_client
                    .get(arch)
                    .or_else(|| self.arch_template.clash_rs.get(arch))?
                    .clone()
                    .replace(
                        "{}",
                        if self.latest.chimera_client.is_empty() {
                            &self.latest.clash_rs
                        } else {
                            &self.latest.chimera_client
                        },
                    ),
                shared::CoreTypeMeta::ChimeraClient(if self.latest.chimera_client.is_empty() {
                    self.latest.clash_rs.clone()
                } else {
                    self.latest.chimera_client.clone()
                }),
            )),
            ClashCore::ChimeraClientAlpha => {
                let asset_version = chimera_client_alpha_asset_version(
                    &self.latest.chimera_client_alpha,
                    &self.latest.chimera_client,
                )?;
                Some((
                    self.arch_template
                        .chimera_client_alpha
                        .get(arch)?
                        .clone()
                        .replace("{}", asset_version),
                    shared::CoreTypeMeta::ChimeraClientAlpha,
                ))
            }
            ClashCore::ClashRsAlpha => Some((
                self.arch_template
                    .clash_rs_alpha
                    .get(arch)?
                    .clone()
                    .replace("{}", &self.latest.clash_rs_alpha),
                shared::CoreTypeMeta::ClashRsAlpha,
            )),
        }
    }
}

impl UpdaterManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn catalog_http(&self) -> reqwest::Client {
        self.client.clone()
    }
    pub fn get_latest_versions(
        &self,
        slots: Vec<chimera_core::client::core_catalog::CatalogSlot>,
    ) -> ManifestVersionLatest {
        let mut latest = self.manifest_version.latest.clone();
        latest.mihomo.clear();
        latest.mihomo_alpha.clear();
        latest.clash_rs.clear();
        latest.clash_rs_alpha.clear();
        for slot in slots {
            let summary = slot.summary;
            if summary.blocked.is_some() {
                continue;
            }
            let Some(version) = summary.version else {
                continue;
            };
            match summary.core {
                ClashCore::Mihomo => latest.mihomo = version,
                ClashCore::MihomoAlpha => latest.mihomo_alpha = version,
                ClashCore::ClashRs => latest.clash_rs = version,
                ClashCore::ClashRsAlpha => latest.clash_rs_alpha = version,
                _ => {}
            }
        }
        latest
    }

    pub fn get_mirror(&self) -> Option<String> {
        self.mirror.read().clone().map(|(mirror, _)| mirror)
    }

    async fn get_latest_version_manifest(&self, mirror: &str) -> Result<ManifestVersion> {
        let url = parse_gh_url(
            mirror,
            // "https://github.com/libnyanpasu/clash-nyanpasu/raw/main/manifest/version.json",
            "https://github.com/MFSGA/Chimera/raw/master/manifest/version.json",
        )?;
        let res = self.client.get(url).send().await?;
        let status_code = res.status();
        if !status_code.is_success() {
            anyhow::bail!(
                "failed to get latest version manifest: response status is {}, expected 200",
                status_code
            );
        }
        Ok(res.json::<ManifestVersion>().await?)
    }

    pub async fn fetch_latest(&mut self) -> Result<()> {
        self.mirror_speed_test().await?;
        let mirror = self.get_mirror().unwrap();
        self.manifest_version = self.get_latest_version_manifest(&mirror).await?;
        Ok(())
    }

    pub async fn mirror_speed_test(&self) -> Result<()> {
        {
            let mirror = self.mirror.read();
            if let Some((_, timestamp)) = mirror.as_ref()
                && chrono::Utc::now().timestamp() - (*timestamp as i64) < 3600
            {
                return Ok(());
            }
        }

        let path = "https://github.com/MFSGA/Chimera/raw/master/manifest/version.json";
        let client = crate::utils::candy::get_reqwest_client()?;
        let results = client
            .mirror_speed_test(crate::utils::candy::INTERNAL_MIRRORS, path)
            .await?;
        let (fastest_mirror, speed) = results.first().ok_or(anyhow!("no mirrors found"))?;
        if speed - 1.0 < 0.0001 {
            anyhow::bail!("all mirrors are too slow");
        }
        {
            let mut mirror = self.mirror.write();
            *mirror = Some((
                fastest_mirror.to_string(),
                chrono::Utc::now().timestamp() as u64,
            ));
        }
        Ok(())
    }

    pub async fn update_core(
        &mut self,
        runtime_client: &ChimeraClient,
        core_type: &ClashCore,
    ) -> Result<usize> {
        if core_type.has_compatibility_policy() {
            return runtime_client.download_core_update(*core_type).await;
        }
        if self.manifest_version.manifest_version == 0 {
            self.fetch_latest().await?;
        } else {
            self.mirror_speed_test().await?;
        }
        let (artifact, tag) = self
            .manifest_version
            .get_matches(core_type)
            .ok_or(anyhow!("no matches found for core type: {:?}", core_type))?;
        let mirror = self.get_mirror().unwrap();
        let updater = Arc::new(
            instance::UpdaterBuilder::new()
                .set_client(self.client.clone())
                .set_runtime_client(runtime_client.clone())
                .set_core_type(*core_type)
                .set_mirror(mirror)
                .set_artifact(artifact)
                .set_tag(tag)
                .build()
                .await?,
        );
        let updater_ref = updater.clone();
        let updater_id = updater.get_updater_id();
        self.instances.insert(updater_id, updater);
        tokio::spawn(async move {
            updater_ref.start().await;
        });
        Ok(updater_id)
    }

    pub fn inspect_updater(&self, updater_id: usize) -> Option<UpdaterSummary> {
        let updater = self.instances.get(&updater_id)?;
        let report = updater.get_report();
        if matches!(
            report.state,
            instance::UpdaterState::Done | instance::UpdaterState::Failed(_)
        ) {
            let map = self.instances.clone();
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                map.remove(&updater_id);
            });
        }
        Some(report)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{
        ArchTemplate, ManifestVersion, ManifestVersionLatest, chimera_client_alpha_asset_version,
        shared,
    };
    use crate::config::chimera::ClashCore;

    #[test]
    fn chimera_client_alpha_uses_its_alpha_release_asset_version() {
        let arch = shared::get_arch().unwrap().to_owned();
        let mut alpha_mapping = HashMap::new();
        alpha_mapping.insert(arch.clone(), format!("chimera-client-{{}}-{arch}"));
        let manifest = ManifestVersion {
            manifest_version: 1,
            latest: ManifestVersionLatest {
                mihomo: String::new(),
                mihomo_alpha: String::new(),
                clash_rs: String::new(),
                chimera_client: "v0.27.3".to_owned(),
                chimera_client_alpha: "0.28.0-alpha+sha.2c354de".to_owned(),
                clash_rs_alpha: String::new(),
                clash_premium: String::new(),
            },
            arch_template: ArchTemplate {
                chimera_client_alpha: alpha_mapping,
                ..Default::default()
            },
            updated_at: String::new(),
        };

        let (artifact, channel) = manifest
            .get_matches(&ClashCore::ChimeraClientAlpha)
            .expect("the current platform should have an alpha artifact");

        assert_eq!(artifact, format!("chimera-client-0.28.0-{arch}"));
        assert_eq!(
            shared::get_download_path(channel, &artifact),
            format!("MFSGA/Chimera_Client/releases/download/latest/{artifact}")
        );
    }

    #[test]
    fn chimera_client_alpha_uses_stable_asset_version_for_legacy_manifests() {
        let arch = shared::get_arch().unwrap().to_owned();
        let mut alpha_mapping = HashMap::new();
        alpha_mapping.insert(arch.clone(), format!("chimera-client-{{}}-{arch}"));
        let manifest = ManifestVersion {
            manifest_version: 1,
            latest: ManifestVersionLatest {
                chimera_client: "v0.27.3".to_owned(),
                ..Default::default()
            },
            arch_template: ArchTemplate {
                chimera_client_alpha: alpha_mapping,
                ..Default::default()
            },
            updated_at: String::new(),
        };

        let (artifact, _) = manifest
            .get_matches(&ClashCore::ChimeraClientAlpha)
            .expect("legacy manifests should retain the stable-version fallback");

        assert_eq!(artifact, format!("chimera-client-0.27.3-{arch}"));
    }

    #[test]
    fn chimera_client_alpha_rejects_malformed_alpha_versions() {
        assert_eq!(
            chimera_client_alpha_asset_version("0.28.0-alpha+sha.bad", "v0.27.3"),
            None,
        );
    }
}
