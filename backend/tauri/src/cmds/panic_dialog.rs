use std::io::{self, Read as _};

use anyhow::{Context as _, bail};
use chimera_config::application::I18nLanguage;

use crate::{
    panic_reporter::{MAX_REPORT_BYTES, PanicDetails, format_report},
    utils,
};

pub(crate) fn show(language: Option<I18nLanguage>) -> anyhow::Result<()> {
    let locale = language
        .map(|language| language.as_str())
        .unwrap_or_else(utils::help::detect_system_i18n_key);
    rust_i18n::set_locale(locale);
    read_and_show(io::stdin().lock(), |details| {
        let message = format_report(&details);
        let concise = message.lines().take(44).collect::<Vec<_>>().join("\n");
        utils::dialog::panic_dialog(&concise);
        Ok(())
    })
}

/// An injectable presentation boundary mirrors the upstream parser and
/// keeps malformed input from creating a GUI or touching user data.
fn read_and_show(
    mut input: impl io::Read,
    show: impl FnOnce(PanicDetails) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let mut json = Vec::new();
    input
        .by_ref()
        .take(MAX_REPORT_BYTES + 1)
        .read_to_end(&mut json)
        .context("failed to read panic report from stdin")?;
    if json.len() as u64 > MAX_REPORT_BYTES {
        bail!("panic report exceeds maximum permitted size");
    }
    let details: PanicDetails =
        serde_json::from_slice(&json).context("failed to decode panic details")?;
    show(details)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_upstream_panic_detail_wire_without_starting_gui() {
        let report = PanicDetails {
            parent_pid: 32,
            payload: Some("unexpected state".into()),
            location: Some("src/main.rs:20".into()),
            backtrace: "0: 0x123".into(),
        };
        let wire = br#"{"parent_pid":32,"payload":"unexpected state","location":"src/main.rs:20","backtrace":"0: 0x123"}"#;
        let encoded = crate::panic_reporter::encode_report(&report).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&encoded).unwrap(),
            serde_json::from_slice::<serde_json::Value>(wire).unwrap()
        );
        read_and_show(wire.as_slice(), |decoded| {
            assert_eq!(decoded.parent_pid, 32);
            assert_eq!(decoded.payload.as_deref(), Some("unexpected state"));
            assert_eq!(decoded.location.as_deref(), Some("src/main.rs:20"));
            assert_eq!(decoded.backtrace, "0: 0x123");
            assert!(format_report(&decoded).contains("0: 0x123"));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn the_report_limit_applies_to_encoded_bytes_in_both_directions() {
        let mut report = PanicDetails {
            parent_pid: 12,
            payload: Some("多字节".into()),
            location: None,
            backtrace: String::new(),
        };
        let overhead = serde_json::to_vec(&report).unwrap().len();
        report.backtrace = "a".repeat(MAX_REPORT_BYTES as usize - overhead);
        let mut wire = crate::panic_reporter::encode_report(&report).unwrap();
        assert_eq!(wire.len(), MAX_REPORT_BYTES as usize);
        let mut displayed = false;
        read_and_show(wire.as_slice(), |details| {
            assert_eq!(details.payload.as_deref(), Some("多字节"));
            assert_eq!(details.backtrace, report.backtrace);
            displayed = true;
            Ok(())
        })
        .unwrap();
        assert!(displayed);

        report.backtrace.push('a');
        assert!(crate::panic_reporter::encode_report(&report).is_err());
        // A space after the document would still be valid JSON.
        wire.push(b' ');
        let error = read_and_show(wire.as_slice(), |_| {
            panic!("over-limit input reached display")
        })
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "panic report exceeds maximum permitted size"
        );
    }

    #[test]
    fn malformed_and_oversized_panic_reports_fail_before_display() {
        assert!(
            read_and_show(b"invalid".as_slice(), |_| {
                panic!("a malformed input must never display a window");
            })
            .is_err()
        );
        assert!(
            read_and_show(vec![b'x'; MAX_REPORT_BYTES as usize + 1].as_slice(), |_| {
                panic!("oversized input must never display a window");
            })
            .is_err()
        );
    }
}
