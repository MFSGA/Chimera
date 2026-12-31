use enumflags2::bitflags;
use serde::{Deserialize, Serialize};
use specta::Type;
use strum::{AsRefStr, Display, EnumString, IntoStaticStr};

#[bitflags]
#[repr(u8)]
#[derive(
    Debug,
    Clone,
    Copy,
    Deserialize,
    Serialize,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    strum::VariantArray,
    Type,
    Display,
    AsRefStr,
    EnumString,
    IntoStaticStr,
)]
#[strum(serialize_all = "kebab-case")]
pub enum ClashCore {
    #[serde(rename = "clash-rs")]
    ClashRs = 0b0010,
    #[serde(
        rename = "mihomo",
        alias = "clash-meta",
        alias = "clash",
        alias = "clash-premium"
    )]
    Mihomo,
    #[serde(rename = "chimera-client", alias = "chimera", alias = "chimera_client")]
    ChimeraClient,
    #[serde(rename = "mihomo-alpha")]
    MihomoAlpha,
    #[serde(rename = "clash-rs-alpha")]
    ClashRsAlpha,
    #[serde(rename = "chimera-client-alpha")]
    ChimeraClientAlpha,
}

impl ClashCore {
    /// Only these products share ref's signed release domains.
    pub const fn has_compatibility_policy(self) -> bool {
        matches!(
            self,
            Self::ClashRs | Self::ClashRsAlpha | Self::Mihomo | Self::MihomoAlpha
        )
    }
    pub fn is_alpha(self) -> bool {
        self.binary_name().ends_with("-alpha")
    }

    /// Manifest resource ID shared by both release channels.
    #[must_use]
    pub fn resource_id(self) -> String {
        self.binary_name()
            .trim_end_matches("-alpha")
            .replace('-', "_")
    }

    /// Mandatory tag for both base and specialized variants.
    #[must_use]
    pub fn channel_tag(self) -> &'static str {
        if self.is_alpha() {
            "channel:alpha"
        } else {
            "channel:stable"
        }
    }

    /// The name of the installed core binary, without the platform suffix.
    /// Kept distinct from Display as in ref; Chimera adds two Client variants.
    pub fn binary_name(&self) -> &'static str {
        match self {
            Self::ClashRs => "clash-rs",
            Self::ClashRsAlpha => "clash-rs-alpha",
            Self::Mihomo => "mihomo",
            Self::MihomoAlpha => "mihomo-alpha",
            Self::ChimeraClient => "chimera-client",
            Self::ChimeraClientAlpha => "chimera-client-alpha",
        }
    }

    /// Only advertise skills included in a supported core's release archive.
    /// The desktop's chimera-cli skill is bundled separately.
    pub fn agent_skills(&self) -> &'static [&'static str] {
        match self {
            Self::ClashRs
            | Self::ClashRsAlpha
            | Self::Mihomo
            | Self::MihomoAlpha
            | Self::ChimeraClient
            | Self::ChimeraClientAlpha => &[],
        }
    }
}

impl Default for ClashCore {
    fn default() -> Self {
        Self::Mihomo
    }
}

impl From<&ClashCore> for chimera_utils::core::CoreType {
    fn from(core: &ClashCore) -> Self {
        use chimera_utils::core::{ClashCoreType, CoreType};
        CoreType::Clash(match core {
            ClashCore::ClashRs => ClashCoreType::ClashRust,
            ClashCore::Mihomo => ClashCoreType::Mihomo,
            ClashCore::ChimeraClient => ClashCoreType::ChimeraClient,
            // Alpha keeps the same manager kind, but its wire identity selects
            // the separately distributed executable on service hosts.
            ClashCore::ChimeraClientAlpha => ClashCoreType::ChimeraClientAlpha,
            ClashCore::MihomoAlpha => ClashCoreType::MihomoAlpha,
            ClashCore::ClashRsAlpha => ClashCoreType::ClashRustAlpha,
        })
    }
}

#[derive(Debug, thiserror::Error)]
#[error("unsupported core type: {0}")]
pub struct UnsupportedCoreTypeError(pub chimera_utils::core::CoreType);

impl TryFrom<&chimera_utils::core::CoreType> for ClashCore {
    type Error = UnsupportedCoreTypeError;

    fn try_from(core: &chimera_utils::core::CoreType) -> Result<Self, Self::Error> {
        use chimera_utils::core::{ClashCoreType, CoreType};
        match core {
            CoreType::Clash(clash) => match clash {
                ClashCoreType::ClashPremium => Err(UnsupportedCoreTypeError(core.clone())),
                ClashCoreType::ClashRust => Ok(Self::ClashRs),
                ClashCoreType::ClashRustAlpha => Ok(Self::ClashRsAlpha),
                ClashCoreType::Mihomo => Ok(Self::Mihomo),
                ClashCoreType::MihomoAlpha => Ok(Self::MihomoAlpha),
                ClashCoreType::ChimeraClient => Ok(Self::ChimeraClient),
                ClashCoreType::ChimeraClientAlpha => Ok(Self::ChimeraClientAlpha),
            },
            _ => Err(UnsupportedCoreTypeError(core.clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ClashCore;
    use chimera_utils::core::{ClashCoreType, CoreType};

    #[test]
    fn retired_premium_selections_round_trip_as_mihomo() {
        for old in ["clash", "clash-premium"] {
            let core: ClashCore = serde_json::from_value(serde_json::json!(old)).unwrap();
            assert_eq!(core, ClashCore::Mihomo);
            assert_eq!(serde_json::to_value(core).unwrap(), "mihomo");
        }
    }
    #[test]
    fn binary_name_follows_the_upstream_sidecar_contract_with_chimera_extensions() {
        for (core, binary) in [
            (ClashCore::ClashRs, "clash-rs"),
            (ClashCore::ClashRsAlpha, "clash-rs-alpha"),
            (ClashCore::Mihomo, "mihomo"),
            (ClashCore::MihomoAlpha, "mihomo-alpha"),
            (ClashCore::ChimeraClient, "chimera-client"),
            (ClashCore::ChimeraClientAlpha, "chimera-client-alpha"),
        ] {
            assert_eq!(core.binary_name(), binary);
        }
    }

    #[test]
    fn chimera_client_alpha_keeps_its_channel_in_the_application_contract() {
        let core = ClashCore::ChimeraClientAlpha;

        assert_eq!(
            serde_json::to_string(&core).unwrap(),
            "\"chimera-client-alpha\""
        );
        assert_eq!(
            serde_json::from_str::<ClashCore>("\"chimera-client-alpha\"").unwrap(),
            core
        );
        assert_eq!(
            CoreType::from(&core),
            CoreType::Clash(ClashCoreType::ChimeraClientAlpha)
        );
        assert_eq!(
            ClashCore::try_from(&CoreType::Clash(ClashCoreType::ChimeraClientAlpha)).unwrap(),
            core
        );
    }
}
