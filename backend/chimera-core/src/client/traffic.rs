//! Committed state readers for the shared traffic observer.
use super::{application::ApplicationClient, clash_config::ClashConfigClient};
use crate::traffic::{
    Clock, LocalSourceIps, LocalSourceLocation, ProfileSelection, RetentionPolicy,
};
use chimera_config::{application::ChimeraAppConfig, clash::config::ClashConfig};
use chimera_contracts::net::DirectEgress;
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub struct SelectedProfile(crate::state::StateSnapshot<chimera_config::profile::Profiles>);

impl SelectedProfile {
    pub fn new(profiles: crate::state::StateSnapshot<chimera_config::profile::Profiles>) -> Self {
        Self(profiles)
    }
}

impl ProfileSelection for SelectedProfile {
    fn current(&self) -> Option<String> {
        self.0
            .load()
            .state
            .current
            .as_ref()
            .map(ToString::to_string)
    }
}

pub struct SettingsRetention(ApplicationClient);

impl SettingsRetention {
    pub fn new(application: ApplicationClient) -> Self {
        Self(application)
    }
}

impl RetentionPolicy for SettingsRetention {
    fn retention(&self) -> Option<Duration> {
        self.0.snapshot().state.traffic_retention.duration()
    }
}

/// Ref's traffic source cache: only an explicitly requested direct-egress
/// probe can supply a public local address. A failed or disallowed probe
/// supplies none; the traffic recorder never performs network probing itself.
///
/// Keep the committed application and Clash owners, not ChimeraClient, so the
/// cache cannot introduce a ClientInner reference cycle.
pub struct LocalSourceCache {
    application: ApplicationClient,
    clash: ClashConfigClient,
    observed: parking_lot::RwLock<Option<LocalSourceObservation>>,
}

/// Bind a completed probe to its committed opt-in/capture settings. This
/// Chimera-specific fence avoids reviving an old proxy egress after a user
/// disables and later re-enables direct IP probing.
#[derive(Clone, Copy)]
struct LocalSourceObservation {
    addresses: LocalSourceIps,
    source_versions: (u64, u64),
}

impl LocalSourceCache {
    pub fn new(application: ApplicationClient, clash: ClashConfigClient) -> Self {
        Self {
            application,
            clash,
            observed: parking_lot::RwLock::new(None),
        }
    }

    pub fn source_versions(&self) -> (u64, u64) {
        (
            self.application.snapshot().version,
            self.clash.snapshot().version,
        )
    }

    /// Store only a user's explicit, completed probe, if the opt-in and
    /// capture settings have not advanced while its network IO was pending.
    /// Parse by family rather than trusting remote echo text.
    pub fn set(&self, result: &DirectEgress, started_at: (u64, u64)) {
        let app = self.application.snapshot();
        let app_version = app.version;
        let app = app.state;
        let clash = self.clash.snapshot();
        let clash_version = clash.version;
        let clash = clash.state;
        let observed =
            if (app_version, clash_version) == started_at && blocked(&app, &clash).is_none() {
                match result {
                    DirectEgress::Probed { ipv4, ipv6 } => Some(LocalSourceObservation {
                        addresses: LocalSourceIps {
                            ipv4: ipv4.as_ref().and_then(|egress| egress.address.parse().ok()),
                            ipv6: ipv6.as_ref().and_then(|egress| egress.address.parse().ok()),
                        },
                        source_versions: started_at,
                    }),
                    _ => None,
                }
            } else {
                None
            };
        *self.observed.write() = observed;
    }
}

impl LocalSourceLocation for LocalSourceCache {
    fn addresses(&self) -> LocalSourceIps {
        // A source ceases to be authoritative when consent, TUN, transparent
        // capture or *any* committed setting has changed since the probe.
        // Fail closed until another explicitly requested direct-egress probe.
        let app = self.application.snapshot();
        let app_version = app.version;
        let app = app.state;
        let clash = self.clash.snapshot();
        let clash_version = clash.version;
        let clash = clash.state;
        if blocked(&app, &clash).is_some() {
            return LocalSourceIps::default();
        }
        self.observed
            .read()
            .as_ref()
            .filter(|source| source.source_versions == (app_version, clash_version))
            .map_or(LocalSourceIps::default(), |source| source.addresses)
    }
}

impl chimera_contracts::net::ProbePermission for LocalSourceCache {
    fn allows_stun(&self, server: &chimera_config::application::StunServer) -> bool {
        let app = self.application.snapshot().state;
        let clash = self.clash.snapshot().state;
        blocked(&app, &clash).is_none() && server.enabled && app.stun_servers.contains(server)
    }
    fn allows_lookup(&self, provider: chimera_config::application::IpLookupProvider) -> bool {
        let app = self.application.snapshot().state;
        let clash = self.clash.snapshot().state;
        blocked(&app, &clash).is_none() && app.ip_lookup_providers.contains(&provider)
    }
}
impl LocalSourceCache {
    pub fn blocked(&self) -> Option<DirectEgress> {
        blocked(
            &self.application.snapshot().state,
            &self.clash.snapshot().state,
        )
    }
    pub fn probe_sources(self: &Arc<Self>) -> chimera_contracts::net::ProbeSources {
        chimera_contracts::net::ProbeSources::from_config(
            &self.application.snapshot().state,
            self.clone(),
        )
    }
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
            })
    }
}

fn captures_local_traffic(config: &chimera_config::clash::config::ClashConfig) -> bool {
    config.transparent_proxy.local
        && config.transparent_proxy.mode
            != chimera_config::clash::config::TransparentProxyMode::Disabled
}

pub fn blocked(app: &ChimeraAppConfig, clash: &ClashConfig) -> Option<DirectEgress> {
    if !app.enable_local_ip_probe {
        Some(DirectEgress::Disabled)
    } else if clash.enable_tun_mode {
        Some(DirectEgress::TunEnabled)
    } else if captures_local_traffic(clash) {
        Some(DirectEgress::TransparentProxyEnabled)
    } else {
        None
    }
}

use super::ChimeraClient;
use crate::traffic::TrafficClient;
use anyhow::Result;
use chimera_traffic::{
    ClosedCursor, ClosedPage, Dimension, Metric, ReportRequest, TrafficFilter, TrafficQuery,
    TrafficRange, TrafficReport, TrafficSummary, UsageCursor, UsageGroup, UsagePage,
};

impl ChimeraClient {
    fn traffic(&self) -> Result<&TrafficClient> {
        self.inner
            .traffic
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("traffic recording is unavailable"))
    }
    pub async fn traffic_summary(&self) -> Result<TrafficSummary> {
        Ok(self.traffic()?.summary().await?)
    }
    pub async fn query_traffic_report(&self, request: ReportRequest) -> Result<TrafficReport> {
        Ok(self.traffic()?.report(request).await?)
    }
    pub async fn query_traffic_usage(
        &self,
        query: TrafficQuery,
        group_by: Dimension,
        metric: Metric,
        after: Option<UsageCursor>,
        limit: usize,
    ) -> Result<UsagePage> {
        Ok(self
            .traffic()?
            .usage(query, group_by, metric, after, limit)
            .await?)
    }
    pub async fn query_traffic_usage_by_keys(
        &self,
        query: TrafficQuery,
        group_by: Dimension,
        keys: Vec<String>,
    ) -> Result<Vec<UsageGroup>> {
        Ok(self.traffic()?.usage_by_keys(query, group_by, keys).await?)
    }
    pub async fn query_traffic_closed_connections(
        &self,
        range: TrafficRange,
        filters: Vec<TrafficFilter>,
        before: Option<ClosedCursor>,
        limit: usize,
    ) -> Result<ClosedPage> {
        Ok(self
            .traffic()?
            .closed_connections(range, filters, before, limit)
            .await?)
    }
    pub async fn query_traffic_active_connection_ids(
        &self,
        filters: Vec<TrafficFilter>,
    ) -> Result<Vec<String>> {
        Ok(self.traffic()?.active_connection_ids(filters).await?)
    }
}
