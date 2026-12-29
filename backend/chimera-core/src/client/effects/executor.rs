//! The implementation of [`ApplicationEffectsPort`]: it fans one plan out to
//! the owner of each effect, handing presentation items to the
//! [`PresentationEffectsPort`] at their place in the plan. Inside the client,
//! [`CoreRuntimeEffects`] adds the Core log owners the client spawns itself.
//!
//! The fan-out is by capability, not by lookup — there is no `get::<T>()` here,
//! so the facade keeps one dependency and this stays a dispatcher rather than a
//! service locator.

use std::sync::Arc;

use chimera_runtime_values::configuration::{EffectFailureCode, EffectKind};

use super::{
    plan::{
        ApplicationEffect, ApplicationEffectPlan, LoggerDesired, ProxyGuardDesired,
        SystemProxyDesired, TransparentProxyDesired,
    },
    ports::{ApplicationEffectsPort, LogRotation, LoggerRefresher, PresentationEffectsPort},
    status,
    status::{EffectHealth, EffectRevision, EffectStatus, degraded, healthy},
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::client::system_proxy::SystemProxyClient;
use crate::{actor_v2::CoreClient, clash::ws::StreamsClient};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
/// Applies shared effects and delegates presentation items in the supplied plan order.
pub struct ApplicationEffectExecutor {
    system_proxy: Option<SystemProxyClient>,
    logger: Arc<dyn LoggerRefresher>,
    presentation: Option<Arc<dyn PresentationEffectsPort>>,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl ApplicationEffectExecutor {
    /// Wires the shared owners and optional system-proxy / presentation executors.
    pub fn new(
        system_proxy: Option<SystemProxyClient>,
        logger: Arc<dyn LoggerRefresher>,
        presentation: Option<Arc<dyn PresentationEffectsPort>>,
    ) -> Self {
        Self {
            system_proxy,
            logger,
            presentation,
        }
    }

    fn apply_logger(&self, revision: EffectRevision, desired: &LoggerDesired) -> EffectStatus {
        let refreshed = self.logger.refresh(
            Some(desired.level.clone()),
            Some(LogRotation {
                max_files: desired.max_files,
                max_file_size: desired.max_file_size,
            }),
        );
        match refreshed {
            Ok(()) => status::healthy(EffectKind::Logger, revision),
            // Retryable: the configuration is committed, so the next reconcile
            // hands the same desired value to the same adapter again.
            Err(error) => status::degraded(
                EffectKind::Logger,
                revision,
                error.code(),
                status::failure_text(&error),
                true,
            ),
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[async_trait::async_trait]
impl ApplicationEffectsPort for ApplicationEffectExecutor {
    async fn apply(
        &self,
        revision: EffectRevision,
        plan: ApplicationEffectPlan,
    ) -> Vec<EffectStatus> {
        let (proxy, guard, auto_launch) = system_proxy_desires(&plan);
        // Filled on the first effect the system proxy actor owns. One round
        // trip, not three: all three belong to the same actor, and the guard's
        // timer depends on the proxy value applied beside it.
        let mut system_proxy_statuses: Option<Vec<EffectStatus>> = None;

        // Strictly in plan order, which is `EffectKind` order: the locale has
        // to be set before the tray menu is rebuilt from it, and the tray reads
        // the settled value of everything before it.
        let mut statuses = Vec::with_capacity(plan.effects().len());
        for effect in plan.effects() {
            let status = match effect {
                ApplicationEffect::Locale(_)
                | ApplicationEffect::Hotkeys(_)
                | ApplicationEffect::Widget(_)
                | ApplicationEffect::WidgetLogo(_)
                | ApplicationEffect::Tray(_, _) => {
                    if let Some(presentation) = &self.presentation {
                        statuses.extend(
                            presentation
                                .apply(
                                    revision,
                                    ApplicationEffectPlan::from_effects(vec![effect.clone()]),
                                )
                                .await,
                        );
                        continue;
                    }
                    EffectStatus {
                        kind: effect.kind(),
                        desired_revision: revision,
                        applied_revision: EffectRevision::default(),
                        health: EffectHealth::Unsupported {
                            code: EffectFailureCode::PresentationUnsupported.into(),
                        },
                    }
                }
                ApplicationEffect::Logger(desired) => self.apply_logger(revision, desired),
                ApplicationEffect::CoreLogLevel(_)
                | ApplicationEffect::CoreLogStorage(_)
                | ApplicationEffect::TransparentProxy(_) => {
                    unreachable!("CoreRuntimeEffects applies core runtime effects")
                }
                ApplicationEffect::AutoLaunch(_)
                | ApplicationEffect::SystemProxy(_)
                | ApplicationEffect::ProxyGuard(_) => {
                    if let Some(system_proxy) = &self.system_proxy {
                        let owned = match system_proxy_statuses {
                            Some(ref owned) => owned,
                            None => system_proxy_statuses.insert(
                                system_proxy
                                    .reconcile(revision, proxy.clone(), guard, auto_launch)
                                    .await,
                            ),
                        };
                        let kind = effect.kind();
                        owned
                            .iter()
                            .find(|status| status.kind == kind)
                            .cloned()
                            .unwrap_or_else(|| {
                                status::degraded(
                                    kind,
                                    revision,
                                    EffectFailureCode::EffectOwnerSilent,
                                    format!("the owner of {kind:?} reported no status"),
                                    true,
                                )
                            })
                    } else {
                        let code = match effect {
                            ApplicationEffect::AutoLaunch(_) => {
                                EffectFailureCode::AutoLaunchUnsupported
                            }
                            ApplicationEffect::SystemProxy(_)
                            | ApplicationEffect::ProxyGuard(_) => {
                                EffectFailureCode::SystemProxyUnsupported
                            }
                            _ => unreachable!("matched system proxy or auto-launch effect"),
                        };
                        EffectStatus {
                            kind: effect.kind(),
                            desired_revision: revision,
                            applied_revision: EffectRevision::default(),
                            health: EffectHealth::Unsupported { code: code.into() },
                        }
                    }
                }
            };
            statuses.push(status);
        }
        statuses
    }

    async fn shutdown(&self) -> Vec<EffectStatus> {
        match &self.presentation {
            Some(presentation) => presentation.shutdown().await,
            None => Vec::new(),
        }
    }
}

/// Applies the Core log capture level and storage settings and hands every
/// other effect to the executor. The client spawns the Core log owners after
/// the composition root has built the executor, so the client wraps the
/// executor instead of joining it.
pub struct CoreRuntimeEffects {
    executor: Arc<dyn ApplicationEffectsPort>,
    streams: StreamsClient,
    core: CoreClient,
}
impl CoreRuntimeEffects {
    pub fn new(
        executor: Arc<dyn ApplicationEffectsPort>,
        streams: StreamsClient,
        core: CoreClient,
    ) -> Self {
        Self {
            executor,
            streams,
            core,
        }
    }
    async fn apply_transparent_proxy(
        &self,
        revision: EffectRevision,
        desired: &TransparentProxyDesired,
    ) -> EffectStatus {
        use chimera_config::clash::config::TransparentProxyMode as ConfigMode;
        use chimera_ipc::api::network::transparent_proxy::{
            NetworkTransparentProxyMode as WireMode, NetworkTransparentProxyRequest,
        };

        let enabled = desired.config.mode != ConfigMode::Disabled;
        if !cfg!(target_os = "linux") && !enabled {
            return healthy(EffectKind::TransparentProxy, revision);
        }
        let port = if enabled {
            match desired.port.filter(|port| *port != 0) {
                Some(port) => port,
                None => {
                    return degraded(
                        EffectKind::TransparentProxy,
                        revision,
                        "transparent_proxy_failed",
                        "transparent proxy listener port is not resolved".into(),
                        true,
                    );
                }
            }
        } else {
            0
        };
        let mode = match desired.config.mode {
            ConfigMode::Disabled => WireMode::Disabled,
            ConfigMode::Redir => WireMode::Redir,
            ConfigMode::Tproxy => WireMode::Tproxy,
        };
        let request = NetworkTransparentProxyRequest {
            mode,
            port,
            local: desired.config.local,
            interfaces: desired.config.interfaces.clone(),
            ipv6: desired.config.ipv6,
            expected_revision: chimera_ipc::api::status::RevisionIdInfo {
                epoch: 0,
                generation: 0,
                effective_hash: String::new(),
            },
        };
        let result = self
            .core
            .reconcile_transparent_proxy(request)
            .await
            .map_err(|error| (error.to_string(), error.retryable));
        let status = match result {
            Ok(status) => status,
            Err((message, retryable)) => {
                return degraded(
                    EffectKind::TransparentProxy,
                    revision,
                    "transparent_proxy_failed",
                    message,
                    retryable,
                );
            }
        };
        if !status.supported && !enabled && !status.active {
            return healthy(EffectKind::TransparentProxy, revision);
        }
        if let Some(error) = status.error {
            return degraded(
                EffectKind::TransparentProxy,
                revision,
                "transparent_proxy_failed",
                error,
                true,
            );
        }
        if !status.supported || status.active != enabled || (enabled && status.mode != Some(mode)) {
            return degraded(
                EffectKind::TransparentProxy,
                revision,
                "transparent_proxy_failed",
                "the Service did not reach the requested transparent proxy state".into(),
                true,
            );
        }
        healthy(EffectKind::TransparentProxy, revision)
    }
}

#[async_trait::async_trait]
impl ApplicationEffectsPort for CoreRuntimeEffects {
    async fn apply(
        &self,
        revision: EffectRevision,
        plan: ApplicationEffectPlan,
    ) -> Vec<EffectStatus> {
        // Preserve the plan's order, including the system-proxy owner's grouped request.
        let mut statuses = Vec::with_capacity(plan.effects().len());
        let mut others = Vec::new();
        for effect in plan.effects() {
            match effect {
                ApplicationEffect::CoreLogLevel(_)
                | ApplicationEffect::CoreLogStorage(_)
                | ApplicationEffect::TransparentProxy(_) => {}
                effect => others.push(effect.clone()),
            }
        }
        let owned = if others.is_empty() {
            Vec::new()
        } else {
            self.executor
                .apply(revision, ApplicationEffectPlan::from_effects(others))
                .await
        };
        for effect in plan.effects() {
            let status = match effect {
                ApplicationEffect::CoreLogLevel(level) => {
                    match self.streams.set_log_level(*level).await {
                        Ok(()) => status::healthy(EffectKind::CoreLogLevel, revision),
                        Err(error) => status::degraded(
                            EffectKind::CoreLogLevel,
                            revision,
                            EffectFailureCode::EffectOwnerSilent,
                            format!("{error:#}"),
                            false,
                        ),
                    }
                }
                ApplicationEffect::CoreLogStorage(settings) => {
                    match self.streams.core_logs().configure(*settings).await {
                        Ok(()) => healthy(EffectKind::CoreLogStorage, revision),
                        Err(error) => degraded(
                            EffectKind::CoreLogStorage,
                            revision,
                            "core_log_storage_failed",
                            error.to_string(),
                            false,
                        ),
                    }
                }
                ApplicationEffect::TransparentProxy(desired) => {
                    self.apply_transparent_proxy(revision, desired).await
                }
                effect => owned
                    .iter()
                    .find(|status| status.kind == effect.kind())
                    .cloned()
                    .unwrap_or_else(|| {
                        degraded(
                            effect.kind(),
                            revision,
                            "effect_owner_silent",
                            format!("the owner of {:?} reported no status", effect.kind()),
                            true,
                        )
                    }),
            };
            statuses.push(status);
        }
        statuses
    }
    async fn shutdown(&self) -> Vec<EffectStatus> {
        self.executor.shutdown().await
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
/// The three effects the system proxy actor owns, as one request.
fn system_proxy_desires(
    plan: &ApplicationEffectPlan,
) -> (
    Option<SystemProxyDesired>,
    Option<ProxyGuardDesired>,
    Option<bool>,
) {
    let mut proxy = None;
    let mut guard = None;
    let mut auto_launch = None;
    for effect in plan.effects() {
        match effect {
            ApplicationEffect::SystemProxy(desired) => proxy = Some(desired.clone()),
            ApplicationEffect::ProxyGuard(desired) => guard = Some(*desired),
            ApplicationEffect::AutoLaunch(enabled) => auto_launch = Some(*enabled),
            _ => {}
        }
    }
    (proxy, guard, auto_launch)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::client::effects::ports::MockLoggerRefresher;
    use chimera_config::application::LoggingLevel;

    #[tokio::test]
    async fn absent_system_proxy_reports_unsupported_for_proxy_and_auto_launch_effects() {
        let mut logger = MockLoggerRefresher::new();
        logger.expect_refresh().times(1).returning(|_, _| Ok(()));

        let executor = ApplicationEffectExecutor::new(None, Arc::new(logger), None);
        let plan = ApplicationEffectPlan::from_effects(vec![
            ApplicationEffect::Logger(LoggerDesired {
                level: LoggingLevel::Info,
                max_files: 8,
                max_file_size: 1024 * 1024,
            }),
            ApplicationEffect::AutoLaunch(true),
            ApplicationEffect::SystemProxy(SystemProxyDesired {
                enabled: true,
                bypass: String::new(),
                port: Some(7890),
                pac_url: None,
            }),
            ApplicationEffect::ProxyGuard(ProxyGuardDesired {
                enabled: true,
                interval: Duration::from_secs(30),
            }),
        ]);

        let statuses = executor.apply(EffectRevision::new(1), plan).await;
        assert_eq!(statuses.len(), 4);
        assert!(matches!(statuses[0].health, EffectHealth::Healthy));
        assert_eq!(statuses[1].kind, EffectKind::AutoLaunch);
        assert!(matches!(
            statuses[1].health,
            EffectHealth::Unsupported {
                code: "auto_launch_unsupported"
            }
        ));
        assert_eq!(statuses[2].kind, EffectKind::SystemProxy);
        assert!(matches!(
            statuses[2].health,
            EffectHealth::Unsupported {
                code: "system_proxy_unsupported"
            }
        ));
        assert_eq!(statuses[3].kind, EffectKind::ProxyGuard);
        assert!(matches!(
            statuses[3].health,
            EffectHealth::Unsupported {
                code: "system_proxy_unsupported"
            }
        ));
    }
}
