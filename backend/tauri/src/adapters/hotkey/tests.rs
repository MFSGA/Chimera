//! Real shortcut parser behavior and facade validation before committing hotkeys.

use crate::adapters::hotkey::PlatformAcceleratorValidator;
use chimera_core::client::hotkey::ports::{AcceleratorValidator, HotkeyBindings};
use chimera_runtime_values::hotkey::HotkeyParseError;

fn entries(raw: &[&str]) -> Vec<String> {
    raw.iter().map(ToString::to_string).collect()
}

#[test]
fn parse_rejects_what_the_platform_parser_refuses() {
    let error = HotkeyBindings::parse(
        &entries(&["toggle_tun_mode,Control+DefinitelyNotAKey"]),
        &PlatformAcceleratorValidator,
    )
    .unwrap_err();
    assert!(
        matches!(
            &error,
            HotkeyParseError::UnsupportedAccelerator { accelerator, .. }
                if accelerator == "Control+DefinitelyNotAKey"
        ),
        "the shape rules alone cannot tell a key name from a typo: {error:?}"
    );
    assert!(
        HotkeyBindings::parse(
            &entries(&["toggle_tun_mode,Control+Shift+T"]),
            &PlatformAcceleratorValidator,
        )
        .is_ok()
    );
}

/// The OS keys a grab by the parsed shortcut, not by the text, so two
/// spellings of one accelerator would otherwise be two bindings here and one
/// registration there — the second silently replacing the first.
#[test]
fn equivalent_spellings_are_the_same_binding() {
    let abbreviated = HotkeyBindings::parse(
        &entries(&["toggle_tun_mode,Ctrl+Q"]),
        &PlatformAcceleratorValidator,
    )
    .expect("an abbreviated modifier is a valid accelerator");
    let spelled_out = HotkeyBindings::parse(
        &entries(&["toggle_tun_mode,Control+Q"]),
        &PlatformAcceleratorValidator,
    )
    .expect("the long modifier is the same accelerator");

    assert_eq!(abbreviated, spelled_out);
    assert!(
        abbreviated.diff(&spelled_out).is_empty(),
        "rewriting a binding into the other spelling must not touch the OS"
    );
    let error = HotkeyBindings::parse(
        &entries(&["enable_tun_mode,Ctrl+Q", "disable_tun_mode,Control+Q"]),
        &PlatformAcceleratorValidator,
    )
    .unwrap_err();
    assert!(
        matches!(&error, HotkeyParseError::DuplicateAccelerator { accelerator, .. } if accelerator == "Control+Q"),
        "one grab cannot run two functions: {error:?}"
    );
}

#[test]
fn parser_accepts_cmd_and_normalizes_the_plus_key_for_the_platform() {
    let cmd = PlatformAcceleratorValidator
        .canonical("CMD+K")
        .expect("CMD is a supported modifier on the current platform parser");
    assert!(!cmd.is_empty());

    let shifted_plus = PlatformAcceleratorValidator
        .canonical("SHIFT+PLUS")
        .expect("the saved PLUS spelling maps to the platform Equal key");
    let shifted_equal = PlatformAcceleratorValidator
        .canonical("SHIFT+EQUAL")
        .expect("the platform key spelling should be accepted");
    assert_eq!(shifted_plus, shifted_equal);
}

#[test]
fn equivalent_platform_spellings_cannot_be_bound_to_different_actions() {
    let error = HotkeyBindings::parse(
        &entries(&["enable_tun_mode,Ctrl+Q", "disable_tun_mode,Control+Q"]),
        &PlatformAcceleratorValidator,
    )
    .expect_err("the platform maps both spellings to one global shortcut");

    assert!(matches!(
        error,
        HotkeyParseError::DuplicateAccelerator { .. }
    ));
}

async fn assert_rejected_before_commit(raw: &[&str], expected: &str, accelerator: &str) {
    use crate::client::tests::isolated_application_client;
    use chimera_config::application::{ChimeraAppConfig, ChimeraAppConfigPatch};

    let dir = tempfile::tempdir().unwrap();
    let config_path = camino::Utf8Path::from_path(dir.path())
        .unwrap()
        .join("application.yaml");
    let seed = ChimeraAppConfig {
        hotkeys: entries(&["toggle_tun_mode,Control+T"]),
        ..Default::default()
    };
    std::fs::write(&config_path, serde_yaml::to_string(&seed).unwrap()).unwrap();
    let (client, events) = isolated_application_client(false, Some(config_path.clone())).await;
    let before = client.get_app_config().await.unwrap();
    assert_eq!(before.hotkeys, seed.hotkeys);
    let before = serde_json::to_value(before).unwrap();
    let bytes_before = std::fs::read(&config_path).unwrap();

    let error = client
        .set_hotkeys(entries(raw))
        .await
        .expect_err("the shortcut editor must reject before writing");
    assert_eq!(error.to_string(), expected);
    assert!(
        error.to_string().contains(accelerator),
        "the rejected shortcut must be visible in {error}"
    );
    assert_eq!(std::fs::read(&config_path).unwrap(), bytes_before);
    assert_eq!(
        serde_json::to_value(client.get_app_config().await.unwrap()).unwrap(),
        before
    );

    let error = client
        .patch_app_config(ChimeraAppConfigPatch {
            hotkeys: Some(entries(raw)),
            ..Default::default()
        })
        .await
        .expect_err("a config patch must run the same validator");
    assert!(
        format!("{error:#}").contains(expected),
        "unexpected rejection {error:#}"
    );
    assert_eq!(std::fs::read(&config_path).unwrap(), bytes_before);
    assert_eq!(
        serde_json::to_value(client.get_app_config().await.unwrap()).unwrap(),
        before
    );
    assert!(
        events.lock().unwrap().is_empty(),
        "no changes may reach the injected UI and Core ports"
    );
    client.request_shutdown();
}

#[tokio::test]
async fn platform_invalid_accelerator_is_rejected_before_commit() {
    let accelerator = "Control+DefinitelyNotAKey";
    let expected = rust_i18n::t!("hotkey_error.invalid_hotkey", hotkey = accelerator);
    assert_rejected_before_commit(
        &["toggle_tun_mode,Control+DefinitelyNotAKey"],
        &expected,
        accelerator,
    )
    .await;
}

#[tokio::test]
async fn duplicate_accelerators_are_rejected_before_commit() {
    let accelerator = "Control+Q";
    let expected = rust_i18n::t!("hotkey_error.duplicate_accelerator", hotkey = accelerator);
    assert_rejected_before_commit(
        &["enable_tun_mode,Ctrl+Q", "disable_tun_mode,Control+Q"],
        &expected,
        accelerator,
    )
    .await;
}

#[test]
fn all_desktop_locales_show_the_rejected_entry_function_or_shortcut() {
    use rust_i18n::t;
    for locale in ["en", "ja", "ko", "ru", "zh-cn", "zh-tw"] {
        for (message, value) in [
            (
                t!(
                    "hotkey_error.malformed_entry",
                    locale = locale,
                    entry = "broken-entry"
                ),
                "broken-entry",
            ),
            (
                t!(
                    "hotkey_error.unknown_function",
                    locale = locale,
                    function = "unrecognized-action"
                ),
                "unrecognized-action",
            ),
            (
                t!(
                    "hotkey_error.invalid_hotkey",
                    locale = locale,
                    hotkey = "Control+WrongKey"
                ),
                "Control+WrongKey",
            ),
            (
                t!(
                    "hotkey_error.duplicate_accelerator",
                    locale = locale,
                    hotkey = "Control+K"
                ),
                "Control+K",
            ),
        ] {
            assert_eq!(
                message.matches(value).count(),
                1,
                "locale {locale}, expected {value} in {message}"
            );
        }
    }
}
