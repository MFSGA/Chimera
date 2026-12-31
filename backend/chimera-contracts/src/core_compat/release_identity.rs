//! Upstream runtime identity parser until the pinned Chimera runtime exports it.
use chimera_core_metadata::ClashCoreKind;
use semver::Version;
use serde::Serialize;
/// Normalized catalog identity. Meow reports the base version in its banner
/// but its rolling release tag contains only the complete commit field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct CoreIdentity(String);

impl CoreIdentity {
    pub fn from_banner(kind: ClashCoreKind, alpha: bool, banner: &str) -> Option<Self> {
        let expected = match kind {
            ClashCoreKind::Mihomo => "Mihomo Meta",
            ClashCoreKind::ClashRust => "clash-rs",
            ClashCoreKind::Meow => "Meow Meta",
            _ => return None,
        };
        let mut words = banner.lines().next()?.split_whitespace();
        for word in expected.split_whitespace() {
            if words.next()? != word {
                return None;
            }
        }
        let token = words.next()?;
        if alpha && kind == ClashCoreKind::Meow {
            let version = Version::parse(token).ok()?;
            if version.pre.as_str() != "alpha" {
                return None;
            }
            return Self::from_tag(kind, true, &format!("alpha-{}", version.build));
        }
        Self::from_tag(kind, alpha, token)
    }

    pub fn from_tag(kind: ClashCoreKind, alpha: bool, tag: &str) -> Option<Self> {
        if !alpha {
            let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
            if !version.pre.is_empty() {
                return None;
            }
            return Some(Self(version.to_string()));
        }
        let version;
        let commit = if kind == ClashCoreKind::ClashRust {
            version = Version::parse(tag).ok()?;
            if version.pre.as_str() != "alpha" {
                return None;
            }
            version.build.as_str().strip_prefix("sha.")?
        } else {
            tag.strip_prefix("alpha-")?
        };
        ((7..=40).contains(&commit.len()) && commit.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| Self(tag.to_ascii_lowercase()))
    }

    pub fn version(&self) -> &str {
        &self.0
    }
}
