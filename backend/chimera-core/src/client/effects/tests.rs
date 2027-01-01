//! Post-commit isolation and coalescing, using explicit actor acknowledgements.
use super::{
    actor::{EffectsArgs, EffectsClient, EffectsSnapshot},
    plan::{
        ApplicationEffect, ApplicationEffectInputs, ApplicationEffectPlan, SystemProxyDesired,
        TrayRefresh,
    },
    ports::{ApplicationEffectsPort, CommitNotifications},
    status::{EffectHealth, EffectRevision, EffectStatus},
};
use chimera_config::{
    application::{ChimeraAppConfig, I18nLanguage},
    clash::config::ClashConfig,
    runtime::executor::ResolvedPortBindings,
};
use chimera_runtime_values::configuration::{EffectFailureCode, EffectKind};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use tokio::sync::Notify;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

#[derive(Default)]
struct Port {
    calls: Mutex<Vec<(EffectRevision, Vec<ApplicationEffect>)>>,
    block: Option<EffectKind>,
    entered: Notify,
    release: Notify,
    blocked: AtomicBool,
    fail: AtomicBool,
    fail_kind: Option<EffectKind>,
    retryable: bool,
}
#[async_trait::async_trait]
impl ApplicationEffectsPort for Port {
    async fn shutdown(&self) -> Vec<EffectStatus> {
        vec![]
    }
    async fn apply(
        &self,
        revision: EffectRevision,
        plan: ApplicationEffectPlan,
    ) -> Vec<EffectStatus> {
        self.calls
            .lock()
            .unwrap()
            .push((revision, plan.effects().to_vec()));
        if plan.effects().iter().any(|e| Some(e.kind()) == self.block)
            && !self.blocked.swap(true, Ordering::SeqCst)
        {
            self.entered.notify_one();
            self.release.notified().await;
        }
        plan.effects()
            .iter()
            .map(|e| EffectStatus {
                kind: e.kind(),
                desired_revision: revision,
                applied_revision: revision,
                health: if matches!(e, ApplicationEffect::SystemProxy(desired) if desired.enabled && desired.port.is_none()) {
                    EffectHealth::Degraded { code: EffectFailureCode::SystemProxyPortUnresolved.into(), message: "no binding".into(), retryable: true }
                } else if self.fail.load(Ordering::SeqCst) && self.fail_kind.is_none_or(|kind| kind == e.kind()) {
                    EffectHealth::Degraded {
                        code: EffectFailureCode::LoggerRefreshFailed.into(),
                        message: "failed".into(),
                        retryable: self.retryable,
                    }
                } else {
                    EffectHealth::Healthy
                },
            })
            .collect()
    }
}
fn inputs() -> ApplicationEffectInputs {
    ApplicationEffectInputs::project(&ChimeraAppConfig::default(), &ClashConfig::default(), None)
}
/// The effects owner's share of the root shutdown.
struct Shutdown {
    token: CancellationToken,
    tasks: TaskTracker,
}
impl Shutdown {
    fn new() -> Self {
        Self {
            token: CancellationToken::new(),
            tasks: TaskTracker::new(),
        }
    }
    fn request(&self) {
        self.token.cancel();
        self.tasks.close();
    }
    async fn run(&self) {
        self.request();
        self.tasks.wait().await;
    }
}
async fn graph(port: Arc<dyn ApplicationEffectsPort>) -> (EffectsClient, Shutdown) {
    let shutdown = Shutdown::new();
    let client = EffectsClient::spawn_tracked(
        EffectsArgs {
            activity: None,
            port,
            initial: inputs(),
        },
        shutdown.token.clone(),
        &shutdown.tasks,
    )
    .await
    .unwrap();
    (client, shutdown)
}
async fn wait(
    client: &EffectsClient,
    predicate: impl Fn(&EffectsSnapshot) -> bool,
) -> EffectsSnapshot {
    let mut status = client.subscribe();
    tokio::time::timeout(Duration::from_secs(5), status.wait_for(predicate))
        .await
        .unwrap()
        .unwrap()
        .clone()
}
#[tokio::test]
async fn blocked_pac_does_not_block_visual_or_hotkey_group() {
    let port = Arc::new(Port {
        block: Some(EffectKind::SystemProxy),
        ..Default::default()
    });
    let (client, shutdown) = graph(port.clone()).await;
    client.publish_full(None);
    port.entered.notified().await;
    let state = wait(&client, |s| {
        s.effects
            .iter()
            .map(|e| &e.status)
            .any(|s| s.kind == EffectKind::Tray && s.health == EffectHealth::Healthy)
            && s.effects
                .iter()
                .map(|e| &e.status)
                .any(|s| s.kind == EffectKind::Hotkeys && s.health == EffectHealth::Healthy)
    })
    .await;
    for kind in [EffectKind::SystemProxy, EffectKind::AutoLaunch] {
        assert!(
            state
                .effects
                .iter()
                .map(|e| &e.status)
                .any(|s| s.kind == kind && s.health == EffectHealth::Pending),
            "{kind:?} shares the held system proxy owner"
        );
    }
    port.release.notify_one();
    wait(&client, |s| {
        s.effects
            .iter()
            .map(|e| &e.status)
            .all(|s| s.health == EffectHealth::Healthy)
    })
    .await;
    shutdown.run().await;
}

#[tokio::test]
async fn blocked_gui_does_not_block_proxy_group() {
    let port = Arc::new(Port {
        block: Some(EffectKind::Tray),
        ..Default::default()
    });
    let (client, shutdown) = graph(port.clone()).await;
    client.publish_full(None);
    port.entered.notified().await;
    wait(&client, |s| {
        s.effects
            .iter()
            .map(|e| &e.status)
            .any(|s| s.kind == EffectKind::SystemProxy && s.health == EffectHealth::Healthy)
    })
    .await;
    port.release.notify_one();
    shutdown.run().await;
}

#[tokio::test]
async fn queued_visual_targets_coalesce_and_full_subsumes_part() {
    let port = Arc::new(Port {
        block: Some(EffectKind::Locale),
        ..Default::default()
    });
    let (client, shutdown) = graph(port.clone()).await;
    let mut desired = inputs();
    desired.app.language = I18nLanguage::Korean;
    client.application_committed(Default::default(), desired.app.clone(), Vec::new());
    port.entered.notified().await;
    desired.app.language = I18nLanguage::English;
    client.application_committed(Default::default(), desired.app.clone(), Vec::new());
    desired.app.enable_tray_text = !desired.app.enable_tray_text;
    client.application_committed(Default::default(), desired.app.clone(), Vec::new());
    client.barrier().await;
    assert_eq!(port.calls.lock().unwrap().len(), 1);
    port.release.notify_one();
    wait(&client, |s| {
        s.effects
            .iter()
            .map(|e| &e.status)
            .all(|s| s.health == EffectHealth::Healthy)
    })
    .await;
    let calls = port.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(
        calls[1].1,
        vec![
            ApplicationEffect::Locale(I18nLanguage::English),
            // Widened to the queued rebuild, rendered from the newest view.
            ApplicationEffect::Tray(TrayRefresh::Full, desired.tray_view())
        ]
    );
    drop(calls);
    shutdown.run().await;
}

/// The newest `kind` effect the owners were handed, once every slice sent so
/// far has been planned and the newest plan for `kind` applied.
async fn last_applied(client: &EffectsClient, port: &Port, kind: EffectKind) -> ApplicationEffect {
    client.barrier().await;
    wait(client, |s| {
        s.effects
            .iter()
            .map(|e| &e.status)
            .any(|s| s.kind == kind && s.health == EffectHealth::Healthy)
    })
    .await;
    let applied = port
        .calls
        .lock()
        .unwrap()
        .iter()
        .rev()
        .flat_map(|(_, effects)| effects)
        .find(|effect| effect.kind() == kind)
        .cloned();
    applied.expect("the effect was planned")
}

/// V29: the application and the Runtime each send their own slice, and the
/// two interleave. Each replaces only its own part of what the effects owner
/// holds, so the system proxy, which reads both, gets the newest of each.
#[tokio::test]
async fn interleaved_slices_from_two_owners_each_keep_their_newest_value() {
    let port = Arc::new(Port::default());
    let (client, shutdown) = graph(port.clone()).await;
    let bound = |mixed_port| {
        Some(ResolvedPortBindings {
            mixed_port,
            ..ResolvedPortBindings::default()
        })
    };
    let mut app = inputs().app;
    app.enable_system_proxy = true;
    app.system_proxy_bypass = "first".into();
    client.application_committed(Default::default(), app.clone(), Vec::new());
    client.runtime_bound(bound(7890), false);
    app.system_proxy_bypass = "second".into();
    client.application_committed(Default::default(), app.clone(), Vec::new());
    assert_eq!(
        last_applied(&client, &port, EffectKind::SystemProxy).await,
        ApplicationEffect::SystemProxy(SystemProxyDesired {
            enabled: true,
            bypass: "second".into(),
            port: Some(7890),
            pac_url: None,
        }),
        "the application's slice keeps the ports the Runtime sent"
    );

    client.runtime_bound(bound(7891), false);
    assert_eq!(
        last_applied(&client, &port, EffectKind::SystemProxy).await,
        ApplicationEffect::SystemProxy(SystemProxyDesired {
            enabled: true,
            bypass: "second".into(),
            port: Some(7891),
            pac_url: None,
        }),
        "the Runtime's slice keeps the application's"
    );
    shutdown.run().await;
}

#[tokio::test]
async fn stale_completion_does_not_publish_success_for_new_desired() {
    let port = Arc::new(Port {
        block: Some(EffectKind::SystemProxy),
        ..Default::default()
    });
    let (client, shutdown) = graph(port.clone()).await;
    let mut desired = inputs();
    desired.app.system_proxy_bypass = "old".into();
    client.application_committed(Default::default(), desired.app.clone(), Vec::new());
    port.entered.notified().await;
    desired.app.system_proxy_bypass = "new".into();
    client.application_committed(Default::default(), desired.app, Vec::new());
    client.barrier().await;
    let revision = client.snapshot().revision;
    port.fail.store(true, Ordering::SeqCst);
    port.release.notify_one();
    let state = wait(&client, |s| {
        s.effects.iter().map(|e| &e.status).any(|s| {
            s.kind == EffectKind::SystemProxy && matches!(s.health, EffectHealth::Degraded { .. })
        })
    })
    .await;
    let status = state
        .effects
        .iter()
        .map(|e| &e.status)
        .find(|s| s.kind == EffectKind::SystemProxy)
        .unwrap();
    assert_eq!(status.desired_revision.get(), revision);
    assert_eq!(status.applied_revision.get(), 0);
    assert_eq!(port.calls.lock().unwrap().len(), 2);
    shutdown.run().await;
}

#[tokio::test]
async fn independent_graphs_and_shutdown_admission() {
    let a = Arc::new(Port::default());
    let b = Arc::new(Port::default());
    let (left, left_shutdown) = graph(a.clone()).await;
    let (right, right_shutdown) = graph(b.clone()).await;
    left_shutdown.request();
    // Queued before this test yields, so ahead of the drain: only the token
    // keeps it from reaching the owners.
    left.publish_full(None);
    left_shutdown.tasks.wait().await;
    assert!(a.calls.lock().unwrap().is_empty());
    right.publish_full(None);
    wait(&right, |s| {
        s.effects.len() == 12
            && s.effects
                .iter()
                .map(|e| &e.status)
                .all(|s| s.health == EffectHealth::Healthy)
    })
    .await;
    assert_eq!(b.calls.lock().unwrap().len(), 4);
    right_shutdown.run().await;
}

#[tokio::test(start_paused = true)]
async fn automatic_retries_are_bounded_and_manual_probe_does_not_refill_budget() {
    use chimera_runtime_values::configuration::ConvergenceHealth;
    let port = Arc::new(Port {
        fail: AtomicBool::new(true),
        retryable: true,
        ..Default::default()
    });
    let (client, shutdown) = graph(port.clone()).await;
    let mut desired = inputs();
    desired.app.language = I18nLanguage::Korean;
    client.application_committed(Default::default(), desired.app.clone(), Vec::new());
    wait(&client, |s| {
        s.effects.iter().any(|p| {
            p.status.kind == EffectKind::Locale && p.health == ConvergenceHealth::RetryScheduled
        })
    })
    .await;
    for (delay, remaining) in [(1, 2), (5, 1), (30, 0)] {
        tokio::time::advance(Duration::from_secs(delay)).await;
        wait(&client, |s| {
            s.effects.iter().any(|p| {
                p.status.kind == EffectKind::Locale
                    && p.automatic_remaining == remaining
                    && p.health != ConvergenceHealth::Pending
            })
        })
        .await;
    }
    let exhausted = client.snapshot();
    assert!(
        exhausted
            .effects
            .iter()
            .filter(|p| p.status.kind == EffectKind::Locale)
            .all(|p| p.health == ConvergenceHealth::Blocked && p.attempts == 4)
    );
    let count = port.calls.lock().unwrap().len();
    tokio::time::advance(Duration::from_secs(100)).await;
    client.barrier().await;
    assert_eq!(port.calls.lock().unwrap().len(), count);
    // An unrelated save neither probes Locale nor creates a fresh budget.
    desired.app.system_proxy_bypass = "unrelated".into();
    client.application_committed(Default::default(), desired.app, Vec::new());
    client.barrier().await;
    assert_eq!(
        client
            .snapshot()
            .effects
            .iter()
            .find(|p| p.status.kind == EffectKind::Locale)
            .unwrap()
            .automatic_remaining,
        0
    );
    client.retry_now(EffectKind::Locale).unwrap();
    wait(&client, |s| {
        s.effects.iter().any(|p| {
            p.status.kind == EffectKind::Locale
                && p.attempts == 5
                && p.health == ConvergenceHealth::Blocked
        })
    })
    .await;
    assert_eq!(
        client
            .snapshot()
            .effects
            .iter()
            .find(|p| p.status.kind == EffectKind::Locale)
            .unwrap()
            .automatic_remaining,
        0
    );
    shutdown.run().await;
}

#[tokio::test(start_paused = true)]
async fn stale_retry_callback_keeps_the_replacement_timer_and_shutdown_cancels_it() {
    use chimera_runtime_values::configuration::ConvergenceHealth;
    let port = Arc::new(Port {
        fail: AtomicBool::new(true),
        fail_kind: Some(EffectKind::Locale),
        retryable: true,
        ..Default::default()
    });
    let (client, shutdown) = graph(port.clone()).await;
    let mut desired = inputs();
    desired.app.language = I18nLanguage::Korean;
    client.application_committed(Default::default(), desired.app, Vec::new());
    wait(&client, |s| {
        s.effects.iter().any(|effect| {
            effect.status.kind == EffectKind::Locale
                && effect.health == ConvergenceHealth::RetryScheduled
        })
    })
    .await;
    let first = client.retry_deadline().await.unwrap();
    tokio::time::advance(Duration::from_millis(500)).await;
    client.retry_now(EffectKind::Locale).unwrap();
    wait(&client, |s| {
        s.effects.iter().any(|effect| {
            effect.status.kind == EffectKind::Locale
                && effect.attempts == 2
                && effect.health == ConvergenceHealth::RetryScheduled
        })
    })
    .await;
    let replacement = client.retry_deadline().await.unwrap();
    assert!(replacement > first);
    let identity = client.retry_timer_id().await;
    client.stale_tick(first);
    client.barrier().await;
    assert_eq!(client.retry_deadline().await, Some(replacement));
    assert_eq!(client.retry_timer_id().await, identity);
    tokio::time::advance(replacement.saturating_duration_since(tokio::time::Instant::now())).await;
    wait(&client, |s| {
        s.effects.iter().any(|effect| {
            effect.status.kind == EffectKind::Locale
                && effect.attempts == 3
                && effect.health == ConvergenceHealth::RetryScheduled
        })
    })
    .await;
    assert!(client.retry_deadline().await.is_some());
    shutdown.run().await;
    let calls = port.calls.lock().unwrap().len();
    tokio::time::advance(Duration::from_secs(60)).await;
    assert_eq!(port.calls.lock().unwrap().len(), calls);
}

#[tokio::test]
async fn missing_binding_waits_without_spending_apply_budget() {
    use chimera_runtime_values::configuration::ConvergenceHealth;
    let port = Arc::new(Port::default());
    let (client, shutdown) = graph(port.clone()).await;
    let mut desired = inputs();
    desired.app.enable_system_proxy = true;
    desired.app.enable_proxy_guard = true;
    client.application_committed(Default::default(), desired.app, Vec::new());
    let state = wait(&client, |s| {
        s.effects.iter().any(|p| {
            p.status.kind == EffectKind::SystemProxy
                && p.health == ConvergenceHealth::WaitingDependency
        })
    })
    .await;
    let proxy = state
        .effects
        .iter()
        .find(|p| p.status.kind == EffectKind::SystemProxy)
        .unwrap();
    assert_eq!((proxy.attempts, proxy.automatic_remaining), (0, 3));

    client.retry_now(EffectKind::SystemProxy).unwrap();
    client.barrier().await;
    let state = wait(&client, |s| {
        s.effects.iter().any(|p| {
            p.status.kind == EffectKind::SystemProxy
                && p.health == ConvergenceHealth::WaitingDependency
        })
    })
    .await;
    assert_eq!(
        state
            .effects
            .iter()
            .find(|p| p.status.kind == EffectKind::SystemProxy)
            .unwrap()
            .attempts,
        0
    );
    shutdown.run().await;
}

#[tokio::test]
async fn same_port_runtime_binding_reapplies_transparent_proxy_for_new_generation() {
    let port = Arc::new(Port::default());
    let (client, shutdown) = graph(port.clone()).await;
    let binding = Some(ResolvedPortBindings {
        mixed_port: 7890,
        ..ResolvedPortBindings::default()
    });
    client.publish_full(binding.clone());
    wait(&client, |snapshot| {
        snapshot.effects.iter().any(|effect| {
            effect.status.kind == EffectKind::TransparentProxy
                && effect.health
                    == chimera_runtime_values::configuration::ConvergenceHealth::Healthy
        })
    })
    .await;
    let first_count = port
        .calls
        .lock()
        .unwrap()
        .iter()
        .flat_map(|(_, effects)| effects)
        .filter(|effect| effect.kind() == EffectKind::TransparentProxy)
        .count();

    client.runtime_bound(binding, false);
    wait(&client, |snapshot| {
        snapshot.effects.iter().any(|effect| {
            effect.status.kind == EffectKind::TransparentProxy
                && effect.attempts >= 2
                && effect.health
                    == chimera_runtime_values::configuration::ConvergenceHealth::Healthy
        })
    })
    .await;
    let second_count = port
        .calls
        .lock()
        .unwrap()
        .iter()
        .flat_map(|(_, effects)| effects)
        .filter(|effect| effect.kind() == EffectKind::TransparentProxy)
        .count();
    assert_eq!(second_count, first_count + 1);
    shutdown.run().await;
}

#[tokio::test]
async fn same_named_failed_target_gets_one_probe_without_budget_reset() {
    use chimera_runtime_values::configuration::ConvergenceHealth;
    let port = Arc::new(Port {
        fail: AtomicBool::new(true),
        ..Default::default()
    });
    let (client, shutdown) = graph(port.clone()).await;
    let mut desired = inputs();
    desired.app.language = I18nLanguage::Korean;
    client.application_committed(
        Default::default(),
        desired.app.clone(),
        vec![EffectKind::Locale],
    );
    wait(&client, |s| {
        s.effects
            .iter()
            .any(|p| p.status.kind == EffectKind::Locale && p.health == ConvergenceHealth::Blocked)
    })
    .await;
    assert_eq!(
        client
            .snapshot()
            .effects
            .iter()
            .find(|p| p.status.kind == EffectKind::Locale)
            .unwrap()
            .attempts,
        1
    );
    client.application_committed(Default::default(), desired.app, vec![EffectKind::Locale]);
    wait(&client, |s| {
        s.effects.iter().any(|p| {
            p.status.kind == EffectKind::Locale
                && p.attempts == 2
                && p.health == ConvergenceHealth::Blocked
        })
    })
    .await;
    shutdown.run().await;
}

#[tokio::test]
async fn the_shutdown_awaits_running_groups_and_starts_no_new_one() {
    let port = Arc::new(Port {
        block: Some(EffectKind::SystemProxy),
        ..Default::default()
    });
    let (client, shutdown) = graph(port.clone()).await;
    client.publish_full(None);
    port.entered.notified().await;
    wait(&client, |s| {
        s.effects
            .iter()
            .map(|e| &e.status)
            .any(|s| s.kind == EffectKind::Tray && s.health == EffectHealth::Healthy)
            && s.effects
                .iter()
                .map(|e| &e.status)
                .any(|s| s.kind == EffectKind::Hotkeys && s.health == EffectHealth::Healthy)
    })
    .await;
    let started = port.calls.lock().unwrap().len();

    shutdown.request();
    // Queued before this test yields, so ahead of the drain: only the token
    // keeps them from starting a group.
    let mut desired = inputs();
    desired.app.language = I18nLanguage::Korean;
    client.application_committed(Default::default(), desired.app, Vec::new());
    assert!(client.retry_now(EffectKind::Locale).is_err());
    client.queue_retry(EffectKind::Locale);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), shutdown.tasks.wait())
            .await
            .is_err(),
        "the blocked group is awaited, not aborted"
    );

    port.release.notify_one();
    tokio::time::timeout(Duration::from_secs(5), shutdown.tasks.wait())
        .await
        .expect("the owner stops once its group ended");
    assert_eq!(
        port.calls.lock().unwrap().len(),
        started,
        "no group started after the cancel"
    );
}
