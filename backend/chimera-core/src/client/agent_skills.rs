use chimera_config::application::ClashCore;
use chimera_paths::PathResolver;
use serde::{Deserialize, Serialize};

/// An agent skill a core's release archive ships. The core updater keeps it in the
/// core's data directory, beside the executable it drives.
#[derive(Debug, Serialize, Deserialize, specta::Type)]
pub struct CoreAgentSkill {
    /// The skill's name, which is also the name of its folder and of its executable.
    pub name: String,
    /// The skill's folder, which agents link so that core updates refresh it in place.
    pub dir: String,
    /// Whether a core update has installed the skill.
    pub installed: bool,
}

/// Safe agent skill availability summary without host filesystem paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CoreAgentSkillSummary {
    pub name: String,
    pub installed: bool,
}

impl From<&CoreAgentSkill> for CoreAgentSkillSummary {
    fn from(skill: &CoreAgentSkill) -> Self {
        let CoreAgentSkill {
            name,
            dir: _,
            installed,
        } = skill;
        Self {
            name: name.clone(),
            installed: *installed,
        }
    }
}

/// The agent skills `core` ships, and whether a core update has installed each one.
pub(super) async fn core_agent_skills(
    paths: &PathResolver,
    core: ClashCore,
) -> Vec<CoreAgentSkill> {
    let mut skills = Vec::new();
    for name in core.agent_skills() {
        let dir = paths
            .core_data_dir(core.binary_name())
            .join("skills")
            .join(name);
        let installed = tokio::fs::try_exists(dir.join("SKILL.md"))
            .await
            .unwrap_or(false);
        skills.push(CoreAgentSkill {
            name: (*name).to_owned(),
            dir: dir.into_string(),
            installed,
        });
    }
    skills
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(data_dir: &std::path::Path) -> PathResolver {
        let data_dir = camino::Utf8PathBuf::from_path_buf(data_dir.to_path_buf()).unwrap();
        PathResolver::with_base_dirs(data_dir.join("config"), data_dir)
    }

    #[tokio::test]
    async fn no_supported_core_advertises_unshipped_skills() {
        let dir = tempfile::TempDir::new().unwrap();
        let paths = paths(dir.path());
        for core in [
            ClashCore::ClashPremium,
            ClashCore::Mihomo,
            ClashCore::MihomoAlpha,
            ClashCore::ClashRs,
            ClashCore::ClashRsAlpha,
            ClashCore::ChimeraClient,
            ClashCore::ChimeraClientAlpha,
        ] {
            let extra = paths
                .core_data_dir(core.binary_name())
                .join("skills")
                .join("unknown");
            std::fs::create_dir_all(&extra).unwrap();
            std::fs::write(extra.join("SKILL.md"), "unrelated").unwrap();
            assert!(core_agent_skills(&paths, core).await.is_empty(), "{core}");
        }
    }

    #[test]
    fn summary_omits_host_directories() {
        let skill = CoreAgentSkill {
            name: "fixture".to_owned(),
            dir: "/private/path".to_owned(),
            installed: true,
        };
        assert_eq!(
            serde_json::to_value(CoreAgentSkillSummary::from(&skill)).unwrap(),
            serde_json::json!({ "name": "fixture", "installed": true })
        );
    }
}
