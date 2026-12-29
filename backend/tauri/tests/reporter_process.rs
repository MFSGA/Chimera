//! Run the real child dispatch with invalid input only. A valid report is
//! covered at the injected presentation boundary to avoid opening a dialog.

#![cfg(desktop)]

mod support;

use std::time::Duration;
use tokio::process::Command;

async fn rejected(args: &[&str], input: &[u8], expected: &str) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_chimera"));
    command.args(args);
    let diagnostic = support::run(command, input, Duration::from_secs(12), 1, expected).await;
    assert!(!diagnostic.contains("private-fixture-diagnostic"));
}

#[tokio::test]
async fn invalid_field_values_are_not_echoed_in_diagnostics() {
    for command in ["panic-dialog", "--chimera-internal-panic-dialog"] {
        rejected(
            &[command],
            br#"{"parent_pid":"private-fixture-diagnostic","backtrace":"trace"}"#,
            "failed to decode panic details",
        )
        .await;
    }
    for command in ["startup-failed", "--chimera-internal-startup-failed"] {
        rejected(
            &[command],
            br#"{"failure":{"stage":"private-fixture-diagnostic"}}"#,
            "failed to decode startup failure",
        )
        .await;
    }
}

#[tokio::test]
async fn panic_reporter_rejects_bad_input_before_discovering_application_directories() {
    let decode = "failed to decode panic details";
    let invalid = "invalid panic reporter arguments";
    let malformed = br#"{"private-fixture-diagnostic":"#;
    rejected(&["panic-dialog"], malformed, decode).await;
    for locale in ["en", "ja", "ko", "ru", "zh-cn", "zh-tw"] {
        rejected(&["panic-dialog", "--language", locale], malformed, decode).await;
    }
    rejected(&["--chimera-internal-panic-dialog"], malformed, decode).await;
    for args in [
        &["panic-dialog", "--language", "unknown"][..],
        &["panic-dialog", "--unexpected"],
        &["--chimera-internal-panic-dialog", "extra"],
    ] {
        rejected(args, malformed, invalid).await;
    }
    rejected(
        &["panic-dialog", "--language", "zh-cn"],
        &vec![b'x'; 1024 * 1024 + 1],
        "panic report exceeds maximum permitted size",
    )
    .await;
}

#[tokio::test]
async fn startup_reporter_still_rejects_malformed_input_and_invalid_arguments_early() {
    let malformed = br#"{"private-fixture-diagnostic":"#;
    for args in [
        &["startup-failed", "--language", "ko"][..],
        &["--chimera-internal-startup-failed"],
    ] {
        rejected(args, malformed, "failed to decode startup failure").await;
    }
    for args in [
        &["startup-failed", "--language", "unknown"][..],
        &["--chimera-internal-startup-failed", "extra"],
    ] {
        rejected(
            args,
            malformed,
            "invalid startup failure reporter arguments",
        )
        .await;
    }
}
