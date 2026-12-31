//! Runtime-owned session port resolver and exact candidate bindings.
use chimera_config::{
    clash::config::{
        ClashConfig,
        clash_strategy::{ExternalControllerStrategy, PortStrategy, PortStrategyKind},
    },
    runtime::executor::ResolvedPortBindings,
};
use chimera_contracts::{
    net::SelfProxyPortSource,
    ports::{PortField, PortResolveError, ResolvePortSnafu},
};
use snafu::ResultExt;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortsFingerprint {
    mixed: PortStrategy,
    socks: Option<PortStrategy>,
    http: Option<PortStrategy>,
    redir: Option<PortStrategy>,
    tproxy: Option<PortStrategy>,
    external: ExternalControllerStrategy,
}

/// The port strategies of `clash`, which are all a resolution depends on.
fn ports_fingerprint(clash: &ClashConfig) -> PortsFingerprint {
    PortsFingerprint {
        mixed: clash.mixed_port.clone(),
        socks: clash.socks_port.clone(),
        http: clash.http_port.clone(),
        redir: clash.redir_port.clone(),
        tproxy: clash.tproxy_port.clone(),
        external: clash.external_controller.clone(),
    }
}

/// One candidate resolution. It is inert until the core confirms its apply.
#[derive(Debug, Clone, PartialEq)]
pub struct CandidatePortBindings {
    fingerprint: PortsFingerprint,
    bindings: ResolvedPortBindings,
}

impl CandidatePortBindings {
    pub fn bindings(&self) -> &ResolvedPortBindings {
        &self.bindings
    }
}

impl Default for CandidatePortBindings {
    fn default() -> Self {
        let config = ClashConfig::default();
        Self {
            fingerprint: ports_fingerprint(&config),
            bindings: ResolvedPortBindings::default(),
        }
    }
}

/// Resolves port strategies from the last confirmed apply and keeps unchanged
/// picks stable. Candidate picks do not change that baseline.
///
/// The executor receives concrete bindings and never performs port probing. A
/// later config change only re-probes the strategy fields that changed, so a
/// running core's existing listeners are not mistaken for collisions.
/// Borrowed session handles from the *existing* Core host. A checked
/// RuntimePreparation does not create a second runtime port/ revision owner.
#[derive(Debug, Clone)]
pub struct RuntimePreparationSession {
    pub revisions: super::runtime::RuntimeRevisionAllocator,
    pub ports: Arc<SessionPortResolver>,
}

impl RuntimePreparationSession {
    /// Both preparation and Reconciler observe the existing Core owner's
    /// store; the session never constructs a parallel runtime authority.
    pub fn snapshot_store(&self) -> Arc<super::runtime::RuntimeSnapshotStore> {
        self.ports.runtime()
    }
}

#[derive(Debug)]
pub struct SessionPortResolver {
    runtime: Arc<super::runtime::RuntimeSnapshotStore>,
}

impl SessionPortResolver {
    pub fn new(runtime: Arc<super::runtime::RuntimeSnapshotStore>) -> Self {
        Self { runtime }
    }

    pub(crate) fn runtime(&self) -> Arc<super::runtime::RuntimeSnapshotStore> {
        self.runtime.clone()
    }

    /// Resolves the ports a candidate runtime would bind. The baseline is the
    /// confirmed binding, never an earlier candidate: re-probing a field the
    /// running core still holds would make a Fixed strategy report its own
    /// port as occupied and move an AllowFallback one off it. Writes nothing.
    pub fn resolve_candidate(
        &self,
        clash: &ClashConfig,
    ) -> Result<CandidatePortBindings, PortResolveError> {
        let fingerprint = ports_fingerprint(clash);
        let previous = self
            .runtime
            .confirmed()
            .filter(|record| record.available)
            .map(|record| {
                let candidate = &record.receipt.ports;
                (candidate.fingerprint.clone(), candidate.bindings.clone())
            });
        if let Some((confirmed, ports)) = previous.as_ref()
            && *confirmed == fingerprint
        {
            return Ok(CandidatePortBindings {
                fingerprint,
                bindings: ports.clone(),
            });
        }

        // Re-pick only the fields whose strategy actually changed.
        let unchanged = |same: bool| -> Option<&ResolvedPortBindings> {
            match previous.as_ref() {
                Some((_, ports)) if same => Some(ports),
                _ => None,
            }
        };
        let mixed_port = match unchanged(
            previous
                .as_ref()
                .is_some_and(|(prev, _)| prev.mixed == fingerprint.mixed),
        ) {
            Some(ports) => ports.mixed_port,
            None => *clash
                .mixed_port
                .pick_and_try_port()
                .context(ResolvePortSnafu {
                    field: PortField::Mixed,
                })?,
        };
        let port = match unchanged(
            previous
                .as_ref()
                .is_some_and(|(prev, _)| prev.http == fingerprint.http),
        ) {
            Some(ports) => ports.port,
            None => clash
                .http_port
                .as_ref()
                .map(|strategy| strategy.pick_and_try_port())
                .transpose()
                .context(ResolvePortSnafu {
                    field: PortField::Http,
                })?
                .map(|picked| *picked),
        };
        let socks_port = match unchanged(
            previous
                .as_ref()
                .is_some_and(|(prev, _)| prev.socks == fingerprint.socks),
        ) {
            Some(ports) => ports.socks_port,
            None => clash
                .socks_port
                .as_ref()
                .map(|strategy| strategy.pick_and_try_port())
                .transpose()
                .context(ResolvePortSnafu {
                    field: PortField::Socks,
                })?
                .map(|picked| *picked),
        };
        let redir_port = match unchanged(
            previous
                .as_ref()
                .is_some_and(|(prev, _)| prev.redir == fingerprint.redir),
        ) {
            Some(ports) => ports.redir_port,
            None => clash
                .redir_port
                .as_ref()
                .map(PortStrategy::pick_and_try_port)
                .transpose()
                .context(ResolvePortSnafu {
                    field: PortField::Redir,
                })?
                .map(|picked| *picked),
        };
        let tproxy_port = match unchanged(
            previous
                .as_ref()
                .is_some_and(|(prev, _)| prev.tproxy == fingerprint.tproxy),
        ) {
            Some(ports) => ports.tproxy_port,
            None => clash
                .tproxy_port
                .as_ref()
                .map(PortStrategy::pick_and_try_tcp_udp_port)
                .transpose()
                .context(ResolvePortSnafu {
                    field: PortField::Tproxy,
                })?
                .map(|picked| *picked),
        };
        // The external controller compares host and port strategy separately:
        // a host-only change must keep the session port pick (re-probing it
        // would race the running core exactly like the fields above).
        let external_port = match unchanged(
            previous
                .as_ref()
                .is_some_and(|(prev, _)| prev.external.port == fingerprint.external.port),
        ) {
            Some(ports) => ports
                .external_controller
                .as_deref()
                .and_then(|addr| addr.rsplit(':').next())
                .and_then(|raw| raw.parse::<u16>().ok()),
            None => None,
        };
        let external_port =
            match external_port {
                Some(port) => port,
                None => *clash.external_controller.port.pick_and_try_port().context(
                    ResolvePortSnafu {
                        field: PortField::ExternalController,
                    },
                )?,
            };
        let external_controller = Some(format!(
            "{}:{}",
            clash.external_controller.host, external_port
        ));

        let mut used = std::collections::HashMap::new();
        let external_controller_port = external_controller
            .as_deref()
            .and_then(|address| address.rsplit(':').next())
            .and_then(|raw| raw.parse::<u16>().ok());
        for (field, port) in [
            (PortField::Mixed, Some(mixed_port)),
            (PortField::Http, port),
            (PortField::Socks, socks_port),
            (PortField::Redir, redir_port),
            (PortField::Tproxy, tproxy_port),
            (PortField::ExternalController, external_controller_port),
        ] {
            let Some(port) = port else { continue };
            if let Some(first) = used.insert(port, field) {
                return Err(PortResolveError::PortConflict {
                    first,
                    second: field,
                    port,
                });
            }
        }

        let ports = ResolvedPortBindings {
            mixed_port,
            port,
            socks_port,
            redir_port,
            tproxy_port,
            external_controller,
        };
        Ok(CandidatePortBindings {
            fingerprint,
            bindings: ports,
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn confirm(&self, candidate: &CandidatePortBindings) {
        self.runtime
            .publish_confirmed(Arc::new(test_runtime_receipt(candidate.clone())));
    }

    pub fn confirmed(&self) -> Option<ResolvedPortBindings> {
        self.runtime
            .accepted_binding()
            .map(|receipt| receipt.ports.bindings.clone())
    }

    pub fn invalidate(&self) {
        self.runtime.invalidate();
    }
}

impl SelfProxyPortSource for SessionPortResolver {
    fn mixed_port(&self) -> Option<u16> {
        self.confirmed().map(|ports| ports.mixed_port)
    }
}

impl Default for SessionPortResolver {
    fn default() -> Self {
        Self::new(Arc::new(super::runtime::RuntimeLifecycle::default()))
    }
}

#[cfg(any(test, feature = "test-support"))]
pub fn test_runtime_receipt(ports: CandidatePortBindings) -> super::runtime::RuntimeApplyReceipt {
    use crate::{actor_v2::endpoint::ExecutionHost, client::runtime::CoreRunIntent};

    use chimera_config::application::ClashCore;
    super::runtime::RuntimeApplyReceipt {
        revision: super::runtime::RuntimeRevisionAllocator::default()
            .allocate()
            .expect("test runtime revision should allocate"),
        config_text: Arc::from(""),
        config_digest: String::new(),
        target_core: ClashCore::Mihomo,
        core_spec: chimera_core_manager::CoreSpec {
            execution_guard: None,
            kind: chimera_core_manager::CoreKind::Mihomo,
            binary_path: camino::Utf8PathBuf::from("/test/mihomo"),
            version: None,
            features: Vec::new(),
        },
        host: ExecutionHost::Local,
        run_intent: CoreRunIntent::Running,
        local_ipc: chimera_core_manager::LocalIpcSettings {
            policy: chimera_core_manager::LocalIpcPolicy::Disable,
            keep_http_controller: true,
        },
        instance_id: None,
        controller_generation: None,
        applied_revision: chimera_ipc::api::status::ConfigRevisionInfo {
            epoch: 1,
            generation: 1,
            source_hash: String::new(),
            effective_hash: String::new(),
        },
        target: None,
        ports,
        artifact: None,
    }
}

#[cfg(any(test, feature = "test-support"))]
pub fn test_runtime_receipt_with_mixed_port(
    mixed_port: u16,
) -> super::runtime::RuntimeApplyReceipt {
    let mut ports = CandidatePortBindings::default();
    ports.bindings.mixed_port = mixed_port;
    test_runtime_receipt(ports)
}

pub fn effective_mixed_port(
    receipt: Option<&super::runtime::RuntimeApplyReceipt>,
    clash: &ClashConfig,
) -> Option<u16> {
    let confirmed = confirmed_mixed_port(receipt);
    confirmed.or_else(|| {
        (clash.mixed_port.kind == PortStrategyKind::Fixed).then_some(clash.mixed_port.start_port)
    })
}

pub fn confirmed_mixed_port(receipt: Option<&super::runtime::RuntimeApplyReceipt>) -> Option<u16> {
    receipt
        .map(|receipt| receipt.ports.bindings().mixed_port)
        .filter(|port| *port != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn resolve_and_confirm(
        resolver: &SessionPortResolver,
        clash: &ClashConfig,
    ) -> CandidatePortBindings {
        let candidate = resolver.resolve_candidate(clash).unwrap();
        resolver.confirm(&candidate);
        candidate
    }

    fn fixed(port: u16) -> PortStrategy {
        PortStrategy {
            kind: PortStrategyKind::Fixed,
            start_port: port,
        }
    }

    #[test]
    fn resolves_fixed_strategies_and_formats_external_controller() {
        // Reserve three distinct available ports instead of relying on fixed
        // ports that may already be occupied by other CI workers.
        let mixed_probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let socks_probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let external_probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let mixed = mixed_probe.local_addr().unwrap().port();
        let socks = socks_probe.local_addr().unwrap().port();
        let external = external_probe.local_addr().unwrap().port();
        drop((mixed_probe, socks_probe, external_probe));

        let resolver = SessionPortResolver::default();
        let mut clash = ClashConfig::default();
        clash.mixed_port = fixed(mixed);
        clash.socks_port = Some(fixed(socks));
        clash.http_port = None;
        clash.external_controller.port = fixed(external);

        let candidate = resolver.resolve_candidate(&clash).unwrap();
        let ports = candidate.bindings();
        assert_eq!(ports.mixed_port, mixed);
        assert_eq!(ports.socks_port, Some(socks));
        assert_eq!(ports.port, None);
        assert_eq!(
            ports.external_controller.as_deref(),
            Some(format!("127.0.0.1:{external}").as_str())
        );
        assert_eq!(resolver.confirmed(), None);
        resolver.confirm(&candidate);
        assert_eq!(resolver.confirmed(), Some(ports.clone()));
    }

    #[test]
    fn duplicate_managed_listener_ports_return_ref_typed_conflict() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let clash = ClashConfig {
            mixed_port: fixed(port),
            redir_port: Some(fixed(port)),
            ..Default::default()
        };
        assert!(matches!(
            SessionPortResolver::default().resolve_candidate(&clash),
            Err(PortResolveError::PortConflict {
                first: PortField::Mixed,
                second: PortField::Redir,
                port: conflict,
            }) if conflict == port
        ));
    }

    #[test]
    fn unavailable_fixed_listener_preserves_field_and_pick_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let clash = ClashConfig {
            mixed_port: fixed(port),
            ..Default::default()
        };
        assert!(matches!(
            SessionPortResolver::default().resolve_candidate(&clash),
            Err(PortResolveError::ResolvePort {
                field: PortField::Mixed,
                source: chimera_config::clash::config::clash_strategy::port::PickPortError::PortNotAvailable {port: occupied},
            }) if occupied == port
        ));
    }

    #[test]
    fn random_pick_is_sticky_until_fingerprint_changes() {
        let resolver = SessionPortResolver::default();
        let mut clash = ClashConfig::default();
        clash.mixed_port = PortStrategy {
            kind: PortStrategyKind::Random,
            start_port: 0,
        };

        let first = resolve_and_confirm(&resolver, &clash);
        let second = resolver.resolve_candidate(&clash).unwrap();
        assert_eq!(
            first.bindings(),
            second.bindings(),
            "same fingerprint must reuse the session pick"
        );

        // A fixed literal can be owned by another concurrent test or CI
        // process. Pick a currently free port distinct from confirmed picks.
        let mut probes = Vec::new();
        let socks = loop {
            let probe = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = probe.local_addr().unwrap().port();
            probes.push(probe);
            if port != first.bindings().mixed_port
                && first
                    .bindings()
                    .external_controller
                    .as_deref()
                    .and_then(|addr| addr.rsplit(':').next())
                    .and_then(|port| port.parse::<u16>().ok())
                    != Some(port)
            {
                break port;
            }
        };
        drop(probes);
        clash.socks_port = Some(fixed(socks));
        let third = resolver.resolve_candidate(&clash).unwrap();
        assert_eq!(third.bindings().socks_port, Some(socks));
        assert_eq!(
            third.bindings().mixed_port,
            first.bindings().mixed_port,
            "unchanged mixed strategy must keep the session pick"
        );
        assert_eq!(
            resolver.confirmed(),
            Some(first.bindings().clone()),
            "an unconfirmed candidate must not replace the last applied binding"
        );
    }

    #[test]
    fn effective_random_mixed_port_prefers_the_confirmed_runtime_binding() {
        let mut clash = ClashConfig::default();
        clash.mixed_port = PortStrategy {
            kind: PortStrategyKind::Random,
            start_port: 17890,
        };
        let resolver = SessionPortResolver::default();
        let candidate = resolver.resolve_candidate(&clash).unwrap();
        let actual_port = candidate.bindings().mixed_port;
        let receipt = test_runtime_receipt(candidate);

        assert_eq!(
            effective_mixed_port(Some(&receipt), &clash),
            Some(actual_port)
        );
        assert_eq!(confirmed_mixed_port(None), None);
        assert_eq!(confirmed_mixed_port(Some(&receipt)), Some(actual_port));
        assert_eq!(effective_mixed_port(None, &clash), None);

        let mut fixed_clash = clash.clone();
        fixed_clash.mixed_port.kind = PortStrategyKind::Fixed;
        assert_eq!(effective_mixed_port(None, &fixed_clash), Some(17890));

        let mut fallback_clash = clash;
        fallback_clash.mixed_port.kind = PortStrategyKind::AllowFallback;
        assert_eq!(effective_mixed_port(None, &fallback_clash), None);
    }

    #[test]
    fn unchanged_fields_are_not_reprobed_while_core_occupies_them() {
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let mixed = probe.local_addr().unwrap().port();
        drop(probe);
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let socks = probe.local_addr().unwrap().port();
        drop(probe);

        let resolver = SessionPortResolver::default();
        let mut clash = ClashConfig::default();
        clash.mixed_port = fixed(mixed);
        let first = resolve_and_confirm(&resolver, &clash);
        assert_eq!(first.bindings().mixed_port, mixed);

        let _core = TcpListener::bind(("127.0.0.1", mixed)).unwrap();
        assert_eq!(resolver.mixed_port(), Some(mixed));
        resolver.runtime.begin_transition();
        assert_eq!(resolver.mixed_port(), None);
        clash.socks_port = Some(fixed(socks));
        let second = resolver
            .resolve_candidate(&clash)
            .expect("unchanged mixed port must not be re-probed");
        assert_eq!(second.bindings().mixed_port, mixed);
        assert_eq!(second.bindings().socks_port, Some(socks));
        assert_eq!(resolver.mixed_port(), None);
        resolver.runtime.accept_transition();
        assert_eq!(resolver.mixed_port(), Some(mixed));
        resolver.invalidate();
        assert_eq!(resolver.mixed_port(), None);
    }

    #[test]
    fn external_host_change_keeps_port_pick() {
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let external = probe.local_addr().unwrap().port();
        drop(probe);

        let resolver = SessionPortResolver::default();
        let mut clash = ClashConfig::default();
        clash.external_controller.port = fixed(external);
        let first = resolve_and_confirm(&resolver, &clash);
        assert_eq!(
            first.bindings().external_controller.as_deref(),
            Some(format!("127.0.0.1:{external}").as_str())
        );

        let _core = TcpListener::bind(("127.0.0.1", external)).unwrap();
        clash.external_controller.host = "0.0.0.0".parse().unwrap();
        let second = resolver
            .resolve_candidate(&clash)
            .expect("host-only change must not re-probe the external port");
        assert_eq!(
            second.bindings().external_controller.as_deref(),
            Some(format!("0.0.0.0:{external}").as_str())
        );
    }

    #[test]
    fn allow_fallback_moves_off_an_occupied_port() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let taken = listener.local_addr().unwrap().port();
        let resolver = SessionPortResolver::default();
        let mut clash = ClashConfig::default();
        clash.mixed_port = PortStrategy::new_allow_fallback(taken);

        let ports = resolver.resolve_candidate(&clash).unwrap();
        assert_ne!(ports.bindings().mixed_port, taken);
    }

    #[test]
    // Contract: invalidate the accepted pick while another listener owns its
    // port; the next AllowFallback candidate must choose a new free port.
    // Reusing an unproven cached pick fails the final assertion.
    fn invalidation_drops_unproven_binding_before_the_next_candidate() {
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let taken = probe.local_addr().unwrap().port();
        drop(probe);
        let resolver = SessionPortResolver::default();
        let mut clash = ClashConfig::default();
        clash.mixed_port = PortStrategy::new_allow_fallback(taken);

        let confirmed = resolve_and_confirm(&resolver, &clash);
        assert_eq!(confirmed.bindings().mixed_port, taken);
        let _core = TcpListener::bind(("127.0.0.1", taken)).unwrap();
        resolver.invalidate();
        assert_eq!(resolver.confirmed(), None);
        assert!(
            resolver.runtime.last_confirmed_runtime_receipt().is_some(),
            "invalidating the accepted binding must preserve the receipt for recovery"
        );

        let next = resolver
            .resolve_candidate(&clash)
            .expect("invalidating an uncertain binding permits a fresh fallback pick");
        assert_ne!(
            next.bindings().mixed_port,
            taken,
            "a stale confirmed pick must not be reused after invalidation"
        );
    }

    #[test]
    // Contract: keep one accepted binding, resolve a different config without
    // applying it, and prove the accepted binding remains the resolver baseline.
    // A resolver that commits candidate picks during preparation fails here.
    fn candidate_resolution_does_not_change_confirmed_binding() {
        let resolver = SessionPortResolver::default();
        let mut baseline = ClashConfig::default();
        baseline.mixed_port = PortStrategy {
            kind: PortStrategyKind::Random,
            start_port: 0,
        };
        let confirmed = resolve_and_confirm(&resolver, &baseline);

        let mut candidate_config = baseline.clone();
        candidate_config.socks_port = Some(fixed(48235));
        let candidate = resolver.resolve_candidate(&candidate_config).unwrap();

        assert_eq!(candidate.bindings().socks_port, Some(48235));
        assert_eq!(resolver.confirmed(), Some(confirmed.bindings().clone()));
    }
}
