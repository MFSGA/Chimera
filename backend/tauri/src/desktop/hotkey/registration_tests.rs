//! Assert confirmed registrations and the result of the two shutdown callers.
//! Contract in `docs/testing/contracts/hotkey-bindings.md`.

use super::*;
use crate::setup::StartupOwners;
use chimera_core::client::effects::status::EffectStatus;
use std::collections::BTreeMap;

fn effect_code(status: &EffectStatus) -> Option<&str> {
    match &status.health {
        EffectHealth::Degraded { code, .. } => Some(code),
        _ => None,
    }
}

#[tokio::test]
async fn actor_releases_every_changed_accelerator_before_registering() {
    let registrar = RecordingRegistrar::new();
    let client = client_with(registrar.clone()).await;
    client
        .reconcile(
            EffectRevision::new(1),
            bindings(&["enable_tun_mode,Control+A", "enable_system_proxy,Control+B"]),
        )
        .await;
    registrar.calls.lock().unwrap().clear();

    let status = client
        .reconcile(
            EffectRevision::new(2),
            bindings(&["enable_tun_mode,Control+B", "enable_system_proxy,Control+A"]),
        )
        .await;

    assert_eq!(status.health, EffectHealth::Healthy);
    let calls = registrar.calls();
    let first_register = calls
        .iter()
        .position(|call| call.starts_with("register:"))
        .expect("changed bindings are registered");
    let last_unregister = calls
        .iter()
        .rposition(|call| call.starts_with("unregister:"))
        .expect("changed bindings are released");
    assert!(last_unregister < first_register, "calls were {calls:?}");
    assert_eq!(
        *registrar.registered.lock().unwrap(),
        BTreeMap::from([
            ("Control+A".to_owned(), HotkeyAction::EnableSystemProxy),
            ("Control+B".to_owned(), HotkeyAction::EnableTunMode),
        ])
    );
}

#[tokio::test]
async fn invalid_desired_binding_does_not_release_a_working_binding() {
    let registrar = RecordingRegistrar::new();
    let client = client_with(registrar.clone()).await;
    client
        .reconcile(
            EffectRevision::new(1),
            bindings(&["enable_tun_mode,Control+A"]),
        )
        .await;
    registrar.calls.lock().unwrap().clear();
    registrar
        .invalid
        .lock()
        .expect("invalid set")
        .push("Control+B".to_owned());
    let desired = HotkeyBindings::from(BTreeMap::from([
        ("Control+A".to_owned(), HotkeyAction::EnableTunMode),
        ("Control+B".to_owned(), HotkeyAction::EnableSystemProxy),
    ]));

    let status = client.reconcile(EffectRevision::new(2), desired).await;

    assert_eq!(effect_code(&status), Some("hotkey_invalid_bindings"));
    assert_eq!(
        registrar
            .registered
            .lock()
            .expect("registered set")
            .get("Control+A"),
        Some(&HotkeyAction::EnableTunMode)
    );
    assert!(
        registrar.calls().is_empty(),
        "validation must finish before any OS registration changes"
    );
}

#[tokio::test]
async fn partial_registration_keeps_successes_and_retries_only_missing_bindings() {
    let registrar = RecordingRegistrar::failing_register(&["Control+B"]);
    let client = client_with(registrar.clone()).await;
    let desired = bindings(&["enable_tun_mode,Control+A", "enable_system_proxy,Control+B"]);

    let first = client
        .reconcile(EffectRevision::new(1), desired.clone())
        .await;

    assert_eq!(effect_code(&first), Some("hotkey_partial_registration"));
    assert_eq!(client.status().await.registered.len(), 1);
    registrar.register_failures.lock().unwrap().clear();
    registrar.calls.lock().unwrap().clear();

    let recovered = client.reconcile(EffectRevision::new(2), desired).await;

    assert_eq!(recovered.health, EffectHealth::Healthy);
    let registered = client.status().await.registered;
    assert_eq!(registered.len(), 2);
    assert_eq!(registered, *registrar.registered.lock().unwrap());
    let registration_calls: Vec<_> = registrar
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("register:"))
        .collect();
    assert_eq!(registration_calls, ["register:Control+B"]);
}

#[tokio::test]
async fn stale_revision_is_superseded_without_touching_the_registrar() {
    let registrar = RecordingRegistrar::new();
    let client = client_with(registrar.clone()).await;
    client
        .reconcile(
            EffectRevision::new(2),
            bindings(&["enable_tun_mode,Control+A"]),
        )
        .await;
    registrar.calls.lock().unwrap().clear();

    let stale = client
        .reconcile(
            EffectRevision::new(1),
            bindings(&["enable_system_proxy,Control+B"]),
        )
        .await;

    assert_eq!(stale.health, EffectHealth::Superseded);
    assert!(registrar.calls().is_empty());
    assert_eq!(
        client.status().await.applied_revision,
        EffectRevision::new(2)
    );
}

#[tokio::test]
async fn unregister_all_closes_the_owner_against_late_reconciles() {
    let registrar = RecordingRegistrar::new();
    let client = client_with(registrar.clone()).await;
    client
        .reconcile(
            EffectRevision::new(1),
            bindings(&["enable_tun_mode,Control+A"]),
        )
        .await;
    assert_eq!(client.unregister_all().await.health, EffectHealth::Healthy);
    registrar.calls.lock().unwrap().clear();

    let late = client
        .reconcile(
            EffectRevision::new(2),
            bindings(&["enable_system_proxy,Control+B"]),
        )
        .await;

    assert_eq!(effect_code(&late), Some("hotkey_shut_down"));
    assert!(registrar.calls().is_empty());
}

#[tokio::test]
async fn registered_callback_dispatches_only_its_action_to_the_sink() {
    let registrar = RecordingRegistrar::new();
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let client = HotkeyClient::spawn(
        HotkeyArgs {
            registrar: registrar.clone(),
            sink: Arc::new(crate::adapters::hotkey::ChannelActionSink::new(sender)),
            shutdown: CancellationToken::new(),
        },
        &TaskTracker::new(),
    )
    .await
    .unwrap();
    client
        .reconcile(
            EffectRevision::new(1),
            bindings(&["toggle_tun_mode,Control+T"]),
        )
        .await;

    registrar.fire_last_shortcut();

    assert_eq!(receiver.try_recv().unwrap(), HotkeyAction::ToggleTunMode);
    assert!(matches!(
        receiver.try_recv(),
        Err(tokio::sync::mpsc::error::TryRecvError::Empty)
    ));
}

#[tokio::test]
async fn partial_startup_tracks_release_after_the_client_is_dropped() {
    let owners = StartupOwners::default();
    let registrar = RecordingRegistrar::new();
    let client = owned_client(registrar.clone(), &owners.shutdown, &owners.tasks).await;
    let result = client
        .reconcile(
            EffectRevision::new(9),
            bindings(&["toggle_tun_mode,Control+T"]),
        )
        .await;
    assert_eq!(result.health, EffectHealth::Healthy);
    assert_eq!(registrar.registered.lock().unwrap().len(), 1);
    drop(client);
    owners.request_shutdown();
    tokio::time::timeout(std::time::Duration::from_secs(2), owners.wait_shutdown())
        .await
        .unwrap();
    assert_eq!(registrar.calls(), ["register:Control+T", "unregister_all"]);
    assert!(registrar.registered.lock().unwrap().is_empty());
}

#[tokio::test]
async fn explicit_and_root_shutdown_share_one_failed_release_and_its_source() {
    let owners = StartupOwners::default();
    let registrar = Arc::new(RecordingRegistrar {
        release_fails: true,
        ..Default::default()
    });
    let client = owned_client(registrar.clone(), &owners.shutdown, &owners.tasks).await;
    let revision = EffectRevision::new(3);
    let status = client
        .reconcile(revision, bindings(&["toggle_tun_mode,Control+T"]))
        .await;
    assert_eq!(status.health, EffectHealth::Healthy);
    let mut release = std::pin::pin!(client.unregister_all());
    assert!(futures::poll!(release.as_mut()).is_pending());
    assert!(
        !owners.shutdown.is_cancelled(),
        "an effect cannot stop other owners"
    );
    owners.request_shutdown();
    let (first, second, ()) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        tokio::join!(release, client.unregister_all(), owners.wait_shutdown())
    })
    .await
    .unwrap();
    assert_eq!(first, second);
    assert_eq!(first.applied_revision, revision);
    assert_eq!(first.desired_revision, revision);
    assert_eq!(effect_code(&first), Some("hotkey_unregister_all_failed"));
    let EffectHealth::Degraded { message, .. } = first.health else {
        unreachable!()
    };
    assert!(message.contains("injected OS refusal"), "{message}");
    assert_eq!(registrar.calls(), ["register:Control+T", "unregister_all"]);
    assert_eq!(registrar.registered.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn caller_timeout_does_not_abandon_or_repeat_the_tracked_release() {
    let owners = StartupOwners::default();
    let registrar = Arc::new(RecordingRegistrar {
        release_gate: Some(tokio::sync::Notify::new()),
        ..Default::default()
    });
    let client = owned_client(registrar.clone(), &owners.shutdown, &owners.tasks).await;
    let start = tokio::time::Instant::now();
    let early = client.unregister_all().await;
    assert_eq!(effect_code(&early), Some("hotkey_timeout"));
    assert_eq!(start.elapsed(), std::time::Duration::from_secs(5));
    owners.request_shutdown();
    let mut waiting = std::pin::pin!(owners.wait_shutdown());
    assert!(futures::poll!(waiting.as_mut()).is_pending());
    registrar.release_gate.as_ref().unwrap().notify_one();
    tokio::time::timeout(std::time::Duration::from_secs(2), waiting)
        .await
        .unwrap();
    assert_eq!(client.unregister_all().await.health, EffectHealth::Healthy);
    assert_eq!(registrar.calls(), ["unregister_all"]);
}

#[test]
fn owner_failure_codes_round_trip_through_the_shared_wire_format() {
    for code in [
        EffectFailureCode::HotkeyInvalidBindings,
        EffectFailureCode::HotkeyPartialRegistration,
        EffectFailureCode::HotkeyShutDown,
        EffectFailureCode::HotkeyStopped,
    ] {
        let owner: &'static str = code.into();
        assert_eq!(serde_json::to_value(code).unwrap(), owner);
        assert_eq!(EffectFailureCode::from_owner_code(owner), code);
    }
}
