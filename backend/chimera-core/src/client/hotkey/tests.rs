//! Hotkey parsing and domain behavior without platform registration.
//! Contract: `docs/testing/contracts/hotkey-bindings.md`.

use super::ports::{
    AcceleratorValidator, HotkeyAction, HotkeyBindings, HotkeyOp, HotkeyParseError,
};

fn entries(raw: &[&str]) -> Vec<String> {
    raw.iter().map(ToString::to_string).collect()
}

struct AnyAccelerator;

impl AcceleratorValidator for AnyAccelerator {
    fn validate(&self, _accelerator: &str) -> Result<(), HotkeyParseError> {
        Ok(())
    }

    fn canonical(&self, accelerator: &str) -> Result<String, HotkeyParseError> {
        Ok(accelerator.to_owned())
    }
}

#[test]
fn parse_accepts_the_persisted_action_comma_accelerator_format() {
    let bindings = HotkeyBindings::parse(
        &entries(&[
            "open_or_close_dashboard,Control+Q",
            " toggle_tun_mode , Control+Shift+T ",
        ]),
        &AnyAccelerator,
    )
    .expect("well-formed persisted bindings should parse");

    assert_eq!(
        bindings.as_map().get("Control+Q"),
        Some(&HotkeyAction::OpenOrCloseDashboard)
    );
    assert_eq!(
        bindings.as_map().get("Control+Shift+T"),
        Some(&HotkeyAction::ToggleTunMode),
        "surrounding whitespace is not part of the accelerator"
    );
}

#[test]
fn parse_rejects_malformed_unknown_empty_segment_and_unmodified_bindings() {
    assert!(matches!(
        HotkeyBindings::parse(&entries(&["open_or_close_dashboard"]), &AnyAccelerator),
        Err(HotkeyParseError::MalformedEntry { .. })
    ));
    assert!(matches!(
        HotkeyBindings::parse(&entries(&["make_coffee,Control+Q"]), &AnyAccelerator),
        Err(HotkeyParseError::UnknownFunction { .. })
    ));
    assert!(matches!(
        HotkeyBindings::parse(&entries(&["toggle_tun_mode,Control++"]), &AnyAccelerator),
        Err(HotkeyParseError::EmptyKeySegment { .. })
    ));
    assert!(matches!(
        HotkeyBindings::parse(&entries(&["toggle_tun_mode,Q"]), &AnyAccelerator),
        Err(HotkeyParseError::MissingSuperKey { .. })
    ));
}

#[test]
fn transparent_capture_shortcuts_are_available_only_on_linux() {
    for action in [
        "toggle_transparent_proxy",
        "enable_transparent_proxy",
        "disable_transparent_proxy",
    ] {
        let binding = format!("{action},Control+Q");
        let result = HotkeyBindings::parse(&[binding], &AnyAccelerator);
        assert_eq!(result.is_ok(), cfg!(target_os = "linux"));
    }
}

#[test]
fn parser_rejects_duplicate_canonical_accelerators() {
    let error = HotkeyBindings::parse(
        &entries(&["enable_tun_mode,Control+Q", "disable_tun_mode,Control+Q"]),
        &AnyAccelerator,
    )
    .expect_err("one global accelerator cannot run two actions");
    assert!(matches!(
        error,
        HotkeyParseError::DuplicateAccelerator { .. }
    ));
}

#[test]
fn diff_emits_only_unbind_rebind_and_bind_operations() {
    let before = HotkeyBindings::from_pairs([
        ("Control+A", HotkeyAction::EnableTunMode),
        ("Control+B", HotkeyAction::EnableSystemProxy),
        ("Control+C", HotkeyAction::ClashModeRule),
    ]);
    let after = HotkeyBindings::from_pairs([
        ("Control+B", HotkeyAction::DisableSystemProxy),
        ("Control+C", HotkeyAction::ClashModeRule),
        ("Control+D", HotkeyAction::ToggleTunMode),
    ]);

    assert_eq!(
        before.diff(&after),
        vec![
            HotkeyOp::Unbind {
                accelerator: "Control+A".to_owned(),
            },
            HotkeyOp::Rebind {
                accelerator: "Control+B".to_owned(),
                action: HotkeyAction::DisableSystemProxy,
            },
            HotkeyOp::Bind {
                accelerator: "Control+D".to_owned(),
                action: HotkeyAction::ToggleTunMode,
            },
        ]
    );
}

#[test]
fn transparent_capture_switch_preserves_mode_and_existing_listener() {
    use chimera_config::clash::config::{
        ClashConfig, TransparentProxyMode,
        clash_strategy::port::{PortStrategy, PortStrategyKind},
    };
    let mut config = ClashConfig::default();
    config.tproxy_port = None;
    let patch = super::switch_patch(&config, true);
    assert_eq!(
        patch.transparent_proxy.mode,
        Some(TransparentProxyMode::Tproxy)
    );
    assert_eq!(
        patch.tproxy_port,
        Some(Some(PortStrategy {
            kind: PortStrategyKind::Fixed,
            start_port: 7894
        }))
    );
    config.tproxy_port = Some(PortStrategy::new_allow_fallback(7895));
    assert!(super::switch_patch(&config, true).tproxy_port.is_none());
    config.transparent_proxy.mode = TransparentProxyMode::Redir;
    let keep = super::switch_patch(&config, true);
    assert_eq!(
        keep.transparent_proxy.mode,
        Some(TransparentProxyMode::Redir)
    );
    assert!(keep.tproxy_port.is_none());
    let disable = super::switch_patch(&config, false);
    assert_eq!(
        disable.transparent_proxy.mode,
        Some(TransparentProxyMode::Disabled)
    );
    assert!(disable.tproxy_port.is_none());
}
