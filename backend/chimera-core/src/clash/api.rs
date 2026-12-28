//! Running-core controller payloads and application IPC DTO projections.
//! The instance-bound protocol capability lives in actor_v2::api.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use specta::Type;
use tracing::instrument;

/// TUN runtime projection returned by the running core's `GET /configs` endpoint.
/// Legacy runtime patches, traffic and agent probing still use this expanded
/// projection; keep it separate from the public API DTO.
#[derive(Debug, Clone, Default, Deserialize, Serialize, Type)]
#[serde(default, rename_all = "kebab-case")]
pub struct RuntimeTun {
    pub enable: bool,
    pub device: String,
    pub auto_route: bool,
    pub auto_detect_interface: bool,
    pub strict_route: bool,
    pub route_address: Vec<String>,
    pub route_exclude_address: Vec<String>,
    pub inet4_route_address: Vec<String>,
    pub inet6_route_address: Vec<String>,
}

/// Expanded running-core config projection for Chimera's legacy runtime
/// patch/rollback, geodata and agent paths. Not the frontend API contract.
#[derive(Debug, Clone, Default, Deserialize, Serialize, Type)]
pub struct ClashRuntimeConfig {
    pub port: Option<u16>,
    pub mode: Option<String>,
    #[serde(rename = "geodata-mode")]
    pub geodata_mode: Option<bool>,
    pub ipv6: Option<bool>,
    #[serde(rename = "socket-port")]
    pub socket_port: Option<u16>,
    #[serde(rename = "allow-lan")]
    pub allow_lan: Option<bool>,
    #[serde(rename = "log-level")]
    pub log_level: Option<String>,
    #[serde(rename = "mixed-port")]
    pub mixed_port: Option<u16>,
    #[serde(rename = "redir-port")]
    pub redir_port: Option<u16>,
    #[serde(rename = "socks-port")]
    pub socks_port: Option<u16>,
    #[serde(rename = "tproxy-port")]
    pub tproxy_port: Option<u16>,
    #[serde(rename = "external-controller")]
    pub external_controller: Option<String>,
    pub secret: Option<String>,
    #[specta(skip)]
    pub tun: Option<RuntimeTun>,
}

/// Public controller config DTO. Fields and JSON names mirror ref's
/// `nyanpasu-core::clash::api::ClashConfig` (exported as ClashApiConfig).
/// The Rust name differs to avoid confusion with Chimera's persisted ClashConfig.
#[derive(Debug, Clone, Default, Deserialize, Serialize, Type)]
pub struct ClashApiConfig {
    pub port: Option<u16>,
    pub mode: Option<String>,
    pub ipv6: Option<bool>,
    #[serde(rename = "socket-port")]
    pub socket_port: Option<u16>,
    #[serde(rename = "allow-lan")]
    pub allow_lan: Option<bool>,
    #[serde(rename = "log-level")]
    pub log_level: Option<String>,
    #[serde(rename = "mixed-port")]
    pub mixed_port: Option<u16>,
    #[serde(rename = "redir-port")]
    pub redir_port: Option<u16>,
    #[serde(rename = "socks-port")]
    pub socks_port: Option<u16>,
    #[serde(rename = "tproxy-port")]
    pub tproxy_port: Option<u16>,
    #[serde(rename = "external-controller")]
    pub external_controller: Option<String>,
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Type)]
pub struct ClashApiSettings {
    pub port: Option<u16>,
    pub mode: Option<String>,
    pub ipv6: Option<bool>,
    #[serde(rename = "socket-port")]
    pub socket_port: Option<u16>,
    #[serde(rename = "allow-lan")]
    pub allow_lan: Option<bool>,
    #[serde(rename = "log-level")]
    pub log_level: Option<String>,
    #[serde(rename = "mixed-port")]
    pub mixed_port: Option<u16>,
    #[serde(rename = "redir-port")]
    pub redir_port: Option<u16>,
    #[serde(rename = "socks-port")]
    pub socks_port: Option<u16>,
    #[serde(rename = "tproxy-port")]
    pub tproxy_port: Option<u16>,
    #[serde(rename = "external-controller")]
    #[specta(type = Option<String>)]
    pub external_controller: Option<std::net::SocketAddr>,
}

impl From<ClashApiConfig> for ClashApiSettings {
    fn from(config: ClashApiConfig) -> Self {
        let ClashApiConfig {
            port,
            mode,
            ipv6,
            socket_port,
            allow_lan,
            log_level,
            mixed_port,
            redir_port,
            socks_port,
            tproxy_port,
            external_controller,
            // The controller secret is only in the full config.
            secret: _,
        } = config;
        Self {
            port,
            mode,
            ipv6,
            socket_port,
            allow_lan,
            log_level,
            mixed_port,
            redir_port,
            socks_port,
            tproxy_port,
            external_controller: external_controller
                .and_then(|address| address.parse::<std::net::SocketAddr>().ok()),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Type)]
pub struct ClashVersion {
    pub version: String,
    pub premium: Option<bool>,
    pub meta: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Type)]
pub struct ClashRule {
    pub r#type: String,
    pub payload: String,
    pub proxy: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Type)]
pub struct RulesRes {
    pub rules: Vec<ClashRule>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Type)]
pub struct RuleProviderItem {
    pub behavior: Option<String>,
    pub format: Option<String>,
    pub name: String,
    #[serde(rename = "ruleCount")]
    pub rule_count: Option<u32>,
    pub r#type: Option<String>,
    #[serde(rename = "updatedAt")]
    pub updated_at: Option<String>,
    #[serde(rename = "vehicleType")]
    pub vehicle_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Type)]
pub struct ProvidersRulesRes {
    pub providers: IndexMap<String, RuleProviderItem>,
}

/// Request parameters for reading a paginated slice of a rule provider's contents.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuleProviderContentQuery {
    /// Registered rule-provider key.
    pub name: String,
    /// Zero-based offset into the matched rules list.
    #[serde(default)]
    pub offset: Option<u32>,
    /// Maximum number of rules to return in this page (clamped to `1..=500`).
    #[serde(default)]
    pub limit: Option<u32>,
    /// Case-insensitive substring filter applied across rule type, payload, and parameters.
    #[serde(default)]
    pub search: Option<String>,
}

/// Resolution outcome of loading a rule provider's underlying rule set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RuleProviderContentStatus {
    /// Rules were loaded and parsed successfully.
    Ready,
    /// No rule provider with `name` exists in the active core configuration.
    NotFound,
    /// The provider's local or cached remote file has not been fetched yet.
    MissingFile,
    /// The rule format or binary version is not supported for inspection.
    UnsupportedFormat,
    /// The rule file exists but failed UTF-8, YAML, text, or MRS decoding.
    InvalidFormat,
    /// The rule file or decompressed binary payload exceeds safety size bounds.
    FileTooLarge,
}

/// Where a rule provider's entries came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RuleProviderContentSource {
    /// Read from a contained rule-provider file on disk.
    File,
    /// Read from inline `payload` / `inline-rules` in the runtime configuration.
    Inline,
}

/// One parsed rule inside a rule provider.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuleProviderRuleEntry {
    /// One-based index of this rule in the full (unfiltered) rule set.
    pub index: u32,
    /// Classical rule type (e.g. `DOMAIN-SUFFIX`, `IP-CIDR`, `AND`), when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_type: Option<String>,
    /// Rule target payload (domain pattern, CIDR, port, or compound expression).
    pub payload: String,
    /// Optional trailing rule modifiers (e.g. `no-resolve`, `src`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<String>,
    /// Whether any field in this entry was truncated at the 4 KiB UTF-8 safety bound.
    #[serde(default)]
    pub truncated: bool,
}

/// Paginated slice of a rule provider's parsed contents.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RuleProviderContentPage {
    /// Outcome status of loading the rule set.
    pub status: RuleProviderContentStatus,
    /// Whether rules came from a file or an inline configuration payload.
    pub source: RuleProviderContentSource,
    /// Canonical rule behavior (`Domain`, `IPCIDR`, `Classical`, or raw value).
    pub behavior: String,
    /// Canonical rule format (`YamlRule`, `TextRule`, `MrsRule`, `Inline`, or raw value).
    pub format: String,
    /// Total number of rules in the provider before search filtering.
    pub total_rules: u32,
    /// Number of rules matching `search` (equals `total_rules` when `search` is empty).
    pub matched_rules: u32,
    /// Echoed zero-based offset applied to this page.
    pub offset: u32,
    /// Effective page size limit (`1..=500`).
    pub limit: u32,
    /// Matched rule entries in `[offset .. offset + limit)`.
    pub entries: Vec<RuleProviderRuleEntry>,
}

/// 缩短clash的日志
#[instrument]
pub fn parse_log(log: String) -> String {
    if log.starts_with("time=") && log.len() > 33 {
        return log[33..].to_owned();
    }
    if log.len() > 9 {
        return log[9..].to_owned();
    }
    log
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProxyItemHistory {
    pub time: String,
    pub delay: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProxyItem {
    pub name: String,
    pub history: Vec<ProxyItemHistory>,
    pub all: Option<Vec<String>>,
    #[serde(default)]
    pub hidden: bool, // Mihomo Only
    pub now: Option<String>, // 当前选中的代理
    pub r#type: String,      // TODO: 考虑改成枚举
    pub udp: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>, // Mihomo Only
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionItem {
    pub id: String,
    #[serde(default)]
    pub chains: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionsRes {
    #[serde(default)]
    pub connections: Vec<ConnectionItem>,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize, Type)]
pub struct DelayRes {
    pub delay: u64,
}
