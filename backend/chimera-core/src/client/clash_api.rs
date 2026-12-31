//! Running-core Clash operations and protocol-to-application DTO projections.

use super::ChimeraClient;
pub use super::error::ClashReadError;
use crate::{
    actor_v2::api::ApiClient,
    clash::{
        api::{
            ClashApiConfig, ClashRule, ClashVersion, ProvidersRulesRes, RuleProviderItem, RulesRes,
        },
        proxies::{Proxies, ProxyProviderSummary},
    },
};
use anyhow::Result;
use clash_api::{
    DelayQuery, DnsQuery, DnsRecordType, DnsResponse, ExpectedStatus, ProviderName, ProxyName,
};
use indexmap::IndexMap;
use std::time::Duration;

use crate::actor_v2::api::ApiError;
use chimera_config::application::ChimeraAppConfig;

fn app_latency_test_url(app: &ChimeraAppConfig) -> &str {
    match app.default_latency_test.as_str() {
        "" => FALLBACK_LATENCY_TEST_URL,
        url => url,
    }
}

// Never format the source chain here: it can include the controller URL, a
// response body, or a field value rejected by the decoder.
fn read_failure(
    endpoint: &'static str,
    public: ClashReadError,
    error: anyhow::Error,
) -> ClashReadError {
    let (operation, status, reason) = match error.downcast_ref::<ApiError>() {
        Some(ApiError::Protocol(clash_api::Error::HttpStatus {
            operation, status, ..
        })) => (Some(*operation), Some(status.as_u16()), "HTTP error"),
        Some(ApiError::Protocol(clash_api::Error::Decode { operation, .. })) => {
            (Some(*operation), None, "response decode failed")
        }
        Some(ApiError::Protocol(clash_api::Error::Request { operation, .. })) => {
            (Some(*operation), None, "request failed")
        }
        Some(ApiError::Timeout) => (None, None, "request timed out"),
        Some(ApiError::Stale) => (None, None, "retired instance"),
        Some(ApiError::Unavailable(_)) => (None, None, "controller unavailable"),
        Some(ApiError::Protocol(_)) => (None, None, "protocol error"),
        None => (None, None, "snapshot unavailable"),
    };
    tracing::warn!(endpoint, operation, status, reason, "Clash API read failed");
    public
}

/// Used only if neither the caller nor the app supplies a test URL.
pub const FALLBACK_LATENCY_TEST_URL: &str = "http://www.gstatic.com/generate_204";

/// Build one typed test query for direct, group and provider delay endpoints.
///
/// A caller-specified nonempty URL wins over the app default. The test timeout
/// is always supplied explicitly by the caller; an invalid expected-status
/// expression fails before any request is issued.
pub fn delay_query(
    url: Option<&str>,
    expected: Option<&str>,
    app_default_url: &str,
    timeout: Duration,
) -> Result<DelayQuery> {
    let url = url
        .filter(|value| !value.is_empty())
        .or_else(|| (!app_default_url.is_empty()).then_some(app_default_url))
        .unwrap_or(FALLBACK_LATENCY_TEST_URL);
    let query = DelayQuery::new(url.parse()?, timeout)?;
    Ok(match expected.filter(|value| !value.is_empty()) {
        Some(value) => query.with_expected(ExpectedStatus::new(value)?),
        None => query,
    })
}

/// Convert the native protocol DTO at the facade boundary rather than inside
/// the instance-bound API capability. Check every port narrowing explicitly.
pub fn config_item(config: clash_api::RuntimeConfig) -> Result<ClashApiConfig> {
    Ok(ClashApiConfig {
        port: config.port.map(u16::try_from).transpose()?,
        socket_port: config.socket_port.map(u16::try_from).transpose()?,
        socks_port: config.socks_port.map(u16::try_from).transpose()?,
        mixed_port: config.mixed_port.map(u16::try_from).transpose()?,
        redir_port: config.redir_port.map(u16::try_from).transpose()?,
        tproxy_port: config.tproxy_port.map(u16::try_from).transpose()?,
        mode: config.mode.map(|value| value.as_str().to_owned()),
        log_level: config.log_level.map(|value| value.as_str().to_owned()),
        allow_lan: config.allow_lan,
        ipv6: config.ipv6,
        external_controller: config.external_controller,
        secret: config.secret,
    })
}

pub fn rule_provider_item(provider: clash_api::RuleProvider) -> Result<RuleProviderItem> {
    Ok(RuleProviderItem {
        name: provider.name.as_str().to_owned(),
        behavior: provider.behavior.map(|value| value.as_str().to_owned()),
        format: provider.format.map(|value| value.as_str().to_owned()),
        rule_count: provider.rule_count.map(u32::try_from).transpose()?,
        r#type: provider
            .provider_type
            .map(|value| value.as_str().to_owned()),
        vehicle_type: provider.vehicle_type.map(|value| value.as_str().to_owned()),
        updated_at: provider.updated_at.map(|value| value.to_rfc3339()),
    })
}

impl ChimeraClient {
    pub async fn clash_api_client(&self) -> Result<ApiClient> {
        // Desktop callers explicitly requesting a running controller need a
        // fresh stop check. Ordinary operations use the actor lease directly.
        self.inner
            .core_api
            .api_client_if_running()
            .await?
            .ok_or_else(|| anyhow::anyhow!("the Core actor confirmed the core is stopped"))
    }

    pub async fn clash_configs(&self) -> Result<ClashApiConfig> {
        config_item(self.inner.core_api.api_client().await?.configs().await?)
    }

    pub async fn clash_version(&self) -> Result<ClashVersion, ClashReadError> {
        let version = self
            .inner
            .core_api
            .api_client()
            .await
            .map_err(|_| ClashReadError::VersionUnavailable)?
            .version()
            .await
            .map_err(|_| ClashReadError::VersionUnavailable)?;
        Ok(ClashVersion {
            version: version.version,
            premium: version.premium,
            meta: Some(version.meta),
        })
    }

    pub async fn query_core_dns(&self, name: String, record_type: String) -> Result<DnsResponse> {
        let query = DnsQuery::new(name, DnsRecordType::new(record_type)?)?;
        Ok(self
            .inner
            .core_api
            .api_client()
            .await?
            .dns_query(&query)
            .await?)
    }

    pub async fn flush_core_fake_ip_cache(&self) -> Result<()> {
        self.inner
            .core_api
            .api_client()
            .await?
            .flush_fake_ip_cache()
            .await?;
        Ok(())
    }

    pub async fn flush_core_dns_cache(&self) -> Result<()> {
        self.inner
            .core_api
            .api_client()
            .await?
            .flush_dns_cache()
            .await?;
        Ok(())
    }

    pub async fn clash_rules(&self) -> Result<RulesRes, ClashReadError> {
        let unavailable = |error: ApiError| {
            read_failure("/rules", ClashReadError::RulesUnavailable, error.into())
        };
        let rules = self
            .inner
            .core_api
            .api_client()
            .await
            .map_err(unavailable)?
            .rules()
            .await
            .map_err(unavailable)?;
        Ok(RulesRes {
            rules: rules
                .into_iter()
                .map(|rule| ClashRule {
                    r#type: rule.rule_type,
                    payload: rule.payload,
                    proxy: rule.proxy,
                })
                .collect(),
        })
    }

    pub async fn clash_rule_providers(&self) -> Result<ProvidersRulesRes, ClashReadError> {
        let unavailable = |error| {
            read_failure(
                "/providers/rules",
                ClashReadError::RuleProvidersUnavailable,
                error,
            )
        };
        self.inner
            .core_api
            .api_client()
            .await
            .map_err(|error| unavailable(error.into()))?
            .rule_providers()
            .await
            .map_err(|error| unavailable(error.into()))
            .and_then(|providers| {
                providers
                    .into_iter()
                    .map(|(name, provider)| {
                        rule_provider_item(provider)
                            .map(|item| (name.as_str().to_owned(), item))
                            .map_err(unavailable)
                    })
                    .collect()
            })
            .map(|providers| ProvidersRulesRes { providers })
    }

    pub async fn update_clash_rule_provider(&self, name: String) -> Result<()> {
        self.inner
            .core_api
            .api_client()
            .await?
            .update_rule_provider(&clash_api::RuleProviderName::new(name))
            .await?;
        Ok(())
    }

    pub async fn clash_native_proxies(&self) -> Result<crate::clash::proxies::Proxies> {
        let default_url = self.get_app_config().await?.default_latency_test;
        Ok(self
            .proxies()
            .get(false)
            .await?
            .trim_for_frontend(&default_url))
    }

    /// Separate icon URLs from ordinary native proxy graph reads. This app's
    /// existing desktop IPC currently has no ref-style per-scope permissions;
    /// adding an icon command does not itself establish an authorization gate.
    pub async fn proxy_group_icons(&self) -> Result<IndexMap<ProxyName, String>> {
        Ok(self.inner.proxies.get(false).await?.group_icons())
    }

    pub async fn proxy_providers(
        &self,
    ) -> Result<IndexMap<ProviderName, ProxyProviderSummary>, ClashReadError> {
        self.inner.proxies.providers().await.map_err(|error| {
            read_failure(
                "/providers/proxies",
                ClashReadError::ProxyProvidersUnavailable,
                error,
            )
        })
    }

    pub async fn select_proxy(
        &self,
        group: String,
        name: String,
    ) -> Result<chimera_contracts::runtime::MutationOutcome<()>> {
        let strategy = self
            .get_clash_config()
            .await?
            .break_connection
            .on_proxy_change;
        self.inner.proxies.select(group, name, strategy).await
    }
    pub async fn clear_proxy_fixed(
        &self,
        group: String,
    ) -> Result<chimera_contracts::runtime::MutationOutcome<()>> {
        let strategy = self
            .get_clash_config()
            .await?
            .break_connection
            .on_proxy_change;
        self.inner.proxies.clear_fixed(group, strategy).await
    }
    pub async fn update_proxy_provider(&self, name: String) -> Result<()> {
        self.inner.proxies.update_provider(name).await
    }

    pub async fn healthcheck_proxy_provider(&self, name: String) -> Result<()> {
        self.inner.proxies.healthcheck_provider(name).await
    }
    pub fn request_proxy_refresh(&self) {
        self.inner.proxies.request_refresh();
    }
    pub fn proxies_snapshot(&self) -> crate::clash::proxies::Proxies {
        self.inner.proxies.snapshot()
    }
    pub fn subscribe_proxy_changes(&self) -> tokio::sync::watch::Receiver<()> {
        self.inner.proxies.subscribe()
    }

    pub fn notify_proxy_rearranged(&self) {
        self.inner.proxies.notify_rearranged();
    }

    pub async fn proxy_delay(
        &self,
        name: String,
        provider: Option<String>,
        url: Option<String>,
        expected: Option<String>,
    ) -> Result<clash_api::Delay> {
        let query = delay_query(
            url.as_deref(),
            expected.as_deref(),
            &self.get_app_config().await?.default_latency_test,
            Duration::from_secs(10),
        )?;
        let provider = provider
            .filter(|value| !value.is_empty())
            .map(clash_api::ProviderName::new);
        Ok(self
            .inner
            .core_api
            .api_client()
            .await?
            .proxy_delay(&clash_api::ProxyName::new(name), provider.as_ref(), &query)
            .await?)
    }

    pub async fn group_delay(
        &self,
        group: String,
        url: Option<String>,
        expected: Option<String>,
    ) -> Result<indexmap::IndexMap<clash_api::ProxyName, u16>> {
        let query = delay_query(
            url.as_deref(),
            expected.as_deref(),
            &self.get_app_config().await?.default_latency_test,
            Duration::from_secs(10),
        )?;
        Ok(self
            .inner
            .core_api
            .api_client()
            .await?
            .group_delay(&clash_api::ProxyName::new(group), &query)
            .await?)
    }

    /// Native UI names a member, not its potentially private test URL.
    pub async fn test_native_proxy_node_delay(&self, group: String, name: String) -> Result<u16> {
        let default_url = self.get_app_config().await?.default_latency_test;
        let api = self.inner.core_api.api_client().await?;
        let result = crate::proxies::test_group_node_delay(
            &api,
            &group,
            &name,
            &default_url,
            Duration::from_secs(10),
        )
        .await;
        self.request_proxy_refresh();
        result
    }

    pub async fn test_native_proxy_group_delay(
        &self,
        group: String,
    ) -> Result<indexmap::IndexMap<clash_api::ProxyName, u16>> {
        let default_url = self.get_app_config().await?.default_latency_test;
        let api = self.inner.core_api.api_client().await?;
        crate::proxies::test_group_delay(
            &api,
            &clash_api::ProxyName::new(group),
            &default_url,
            Duration::from_secs(10),
        )
        .await
    }

    pub async fn close_clash_connections(&self, id: Option<String>) -> Result<()> {
        Ok(self
            .inner
            .core_api
            .api_client()
            .await?
            .delete_connections(id.as_deref())
            .await?)
    }
}

impl ChimeraClient {
    /// Redacted settings and fixed errors, suitable for future admitted read callers.
    pub async fn clash_api_settings(
        &self,
    ) -> Result<crate::clash::api::ClashApiSettings, ClashReadError> {
        public_settings(self.clash_configs().await)
    }

    pub async fn get_proxies(&self) -> Result<Proxies, ClashReadError> {
        self.read_proxies(false).await
    }

    pub async fn refresh_proxies(&self) -> Result<Proxies, ClashReadError> {
        self.read_proxies(true).await
    }

    async fn default_latency_test_url(&self) -> Result<String> {
        Ok(app_latency_test_url(&self.get_app_config().await?).to_owned())
    }

    async fn read_proxies(&self, force: bool) -> Result<Proxies, ClashReadError> {
        let unavailable =
            |error| read_failure("/proxies", ClashReadError::ProxiesUnavailable, error);
        let proxies = self.inner.proxies.get(force).await.map_err(unavailable)?;
        let default_url = self.default_latency_test_url().await.map_err(unavailable)?;
        Ok(proxies.trim_for_frontend(&default_url))
    }
}

fn public_settings(
    configs: Result<ClashApiConfig>,
) -> Result<crate::clash::api::ClashApiSettings, ClashReadError> {
    configs
        .map(Into::into)
        .map_err(|_| ClashReadError::SettingsUnavailable)
}

#[cfg(test)]
mod tests {
    use super::{ApiError, ClashReadError, config_item, rule_provider_item};

    #[test]
    fn read_warnings_record_http_status_and_decode_failure_without_private_values() {
        use std::io::{Read as _, Seek as _};

        let mut log = tempfile::tempfile().unwrap();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(std::sync::Mutex::new(log.try_clone().unwrap()))
            .finish();
        let errors = [
            clash_api::Error::HttpStatus {
                operation: "rules",
                status: axum::http::StatusCode::NOT_FOUND,
                body: None,
            },
            clash_api::Error::Decode {
                operation: "rules",
                source: serde_json::from_str::<u32>(r#""private-value""#).unwrap_err(),
            },
        ];
        tracing::subscriber::with_default(subscriber, || {
            for error in errors {
                let failure =
                    anyhow::Error::new(ApiError::Protocol(error)).context("private-context");
                let mapped =
                    super::read_failure("/rules", ClashReadError::RulesUnavailable, failure);
                assert_eq!(mapped, ClashReadError::RulesUnavailable);
            }
        });

        log.rewind().unwrap();
        let mut output = String::new();
        log.read_to_string(&mut output).unwrap();
        assert!(!output.contains("private-"));
        let events: Vec<serde_json::Value> = output
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(events.len(), 2);
        for event in &events {
            assert_eq!(event["level"], "WARN");
            assert_eq!(event["fields"]["endpoint"], "/rules");
        }
        assert_eq!(events[0]["fields"]["status"], 404);
        assert_eq!(events[1]["fields"]["reason"], "response decode failed");
    }

    #[test]
    fn a_failed_live_settings_read_carries_neither_the_source_nor_its_context() {
        let failure = anyhow::anyhow!("GET https://user:error-sentinel@127.0.0.1:9090/configs")
            .context("body: {\"secret\":\"error-sentinel\"}");

        let error = super::public_settings(Err(failure)).unwrap_err();

        assert_eq!(error, ClashReadError::SettingsUnavailable);
        for rendered in [error.to_string(), format!("{error:?}")] {
            assert!(!rendered.contains("sentinel"), "{rendered}");
        }
        assert!(std::error::Error::source(&error).is_none());
    }

    #[test]
    fn delay_query_prefers_caller_then_app_default_then_fallback() {
        use std::time::Duration;
        let timeout = Duration::from_millis(4200);
        let direct = super::delay_query(
            Some("https://example.test/check"),
            None,
            "https://app.example.test/generate_204",
            timeout,
        )
        .unwrap();
        assert_eq!(direct.url.as_str(), "https://example.test/check");
        assert_eq!(direct.timeout, timeout);
        assert!(direct.expected.is_none());

        let app_default = super::delay_query(
            Some(""),
            None,
            "https://app.example.test/generate_204",
            timeout,
        )
        .unwrap();
        assert_eq!(
            app_default.url.as_str(),
            "https://app.example.test/generate_204"
        );

        let fallback = super::delay_query(None, None, "", timeout).unwrap();
        assert_eq!(fallback.url.as_str(), super::FALLBACK_LATENCY_TEST_URL);
    }

    #[test]
    fn delay_query_validates_expected_status_and_timeout_before_transport() {
        use std::time::Duration;
        let query = super::delay_query(
            None,
            Some("200/204/401-429"),
            "",
            Duration::from_millis(3000),
        )
        .unwrap();
        assert_eq!(query.expected.unwrap().as_str(), "200/204/401-429");

        assert!(
            super::delay_query(None, Some(""), "", Duration::from_secs(3))
                .unwrap()
                .expected
                .is_none()
        );
        assert!(
            super::delay_query(None, Some("not a status"), "", Duration::from_secs(3)).is_err()
        );
        assert!(super::delay_query(None, None, "", Duration::ZERO).is_err());
        assert!(super::delay_query(None, None, "", Duration::from_secs(10_000_000)).is_err());
    }

    #[test]
    fn config_projection_matches_ref_optional_fields_and_unknown_modes() {
        let native = serde_json::from_value(serde_json::json!({
            "mode": "future-mode",
            "log-level": "trace",
            "mixed-port": 0,
            "port": 65535,
            "socket-port": 100,
            "ipv6": false,
            "external-controller": "127.0.0.1:9090",
            "secret": "fixture-secret"
        }))
        .unwrap();
        let config = config_item(native).unwrap();
        assert_eq!(config.mode.as_deref(), Some("future-mode"));
        assert_eq!(config.log_level.as_deref(), Some("trace"));
        assert_eq!(config.mixed_port, Some(0));
        assert_eq!(config.port, Some(65535));
        assert_eq!(config.socket_port, Some(100));
        assert_eq!(config.ipv6, Some(false));
        assert_eq!(config.secret.as_deref(), Some("fixture-secret"));
        assert_eq!(config.socks_port, None);
        assert_eq!(config.allow_lan, None);
        let encoded = serde_json::to_value(config).unwrap();
        assert_eq!(encoded["mixed-port"], 0);
        assert_eq!(encoded["log-level"], "trace");
        assert!(encoded.get("geodata-mode").is_none());
        assert!(encoded.get("tun").is_none());
    }

    #[test]
    fn config_projection_rejects_out_of_range_ports_in_native_protocol_values() {
        for field in [
            "port",
            "socket-port",
            "socks-port",
            "mixed-port",
            "redir-port",
            "tproxy-port",
        ] {
            for port in [-1, 65536] {
                let mut value = serde_json::json!({});
                value[field] = port.into();
                let native = serde_json::from_value(value).unwrap();
                assert!(config_item(native).is_err(), "{field}={port} must fail");
            }
        }
    }
    #[test]
    fn provider_dto_preserves_unknown_values_and_absence() {
        let provider = serde_json::from_value(serde_json::json!({
            "name":"provider", "behavior":"future", "format":"format-v2",
            "type":"remote-v2", "vehicleType":"transport-v2",
            "updatedAt":"2026-09-07T10:00:00+08:00"
        }))
        .unwrap();
        let item = serde_json::to_value(rule_provider_item(provider).unwrap()).unwrap();
        assert_eq!(
            item,
            serde_json::json!({
                "name":"provider", "behavior":"future", "format":"format-v2",
                "type":"remote-v2", "vehicleType":"transport-v2", "ruleCount":null,
                "updatedAt":"2026-09-07T10:00:00+08:00"
            })
        );
    }

    #[test]
    fn provider_dto_rejects_counts_outside_the_ui_contract() {
        for count in [-1, i64::from(u32::MAX) + 1] {
            let provider =
                serde_json::from_value(serde_json::json!({"name":"p","ruleCount":count})).unwrap();
            assert!(rule_provider_item(provider).is_err());
        }
    }
    #[test]
    fn settings_projection_omits_secret_and_rejects_non_socket_controller() {
        let config = super::ClashApiConfig {
            secret: Some("secret-sentinel".into()),
            external_controller: Some("https://user:private-sentinel@example.test".into()),
            ..Default::default()
        };
        let settings = super::public_settings(Ok(config)).unwrap();
        let json = serde_json::to_value(settings).unwrap();
        assert!(json.get("secret").is_none());
        assert!(json["external-controller"].is_null());
        assert!(!json.to_string().contains("sentinel"));
    }
}
