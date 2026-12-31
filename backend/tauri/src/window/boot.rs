//! What a new window's page is handed before any of its scripts run, so its
//! first screen does not wait for the queries that would ask for it.
//!
//! Only what a first screen waits for belongs here, already at hand without
//! waiting, and never a credential, a free-form URL, a connection target, a
//! local path or a host interface. See
//! `docs/spec/2026-12-25-window-boot-preload/design.md`.

use chimera_config::application::{ChimeraAppConfig, I18nLanguage, ThemeMode};
use chimera_core::client::first_run::{FirstRunStatus, USAGE_NOTICE_REVISION};
use chimera_rpc_protocol::RpcDescribeResponse;
use serde::Serialize;
use specta::Type;

// The local ApplicationSettings also contains network addresses. Only
// preload fields used before the ordinary settings query completes.
#[derive(Debug, Serialize, Type)]
pub(crate) struct BootSettings {
    pub language: I18nLanguage,
    pub theme_mode: ThemeMode,
    pub theme_color: String,
}

#[derive(Debug, Serialize, Type)]
pub(crate) struct WindowBoot {
    pub constants: BootConstants,
    pub state: BootState,
}

/// Fixed for the life of the process, so every load may read it.
#[derive(Debug, Serialize, Type)]
pub(crate) struct BootConstants {
    /// The answer to `rpc_describe`.
    pub describe: RpcDescribeResponse,
    pub is_appimage: bool,
}

/// As it was when the window was built, all from one configuration snapshot.
/// Only the first load may read it: a reload runs the same script again.
#[derive(Debug, Serialize, Type)]
pub(crate) struct BootState {
    pub settings: BootSettings,
    pub first_run: FirstRunStatus,
    pub usage_notice_required: bool,
}

impl WindowBoot {
    #[must_use]
    pub(super) fn new(describe: RpcDescribeResponse, app: &ChimeraAppConfig) -> Self {
        let [r, g, b, _] = app.theme_color.to_rgba8();
        let first_run = FirstRunStatus::derive(&app.first_run, USAGE_NOTICE_REVISION);

        Self {
            constants: BootConstants {
                describe,
                is_appimage: *crate::consts::IS_APPIMAGE,
            },
            state: BootState {
                settings: BootSettings {
                    language: app.language,
                    theme_mode: app.theme_mode,
                    theme_color: format!("#{r:02x}{g:02x}{b:02x}"),
                },
                usage_notice_required: first_run.notice_required(),
                first_run,
            },
        }
    }

    /// The script that leaves the data where the page's entry point reads it.
    ///
    /// The webview runs it in every document it loads, and WebView2 in every
    /// frame, so it writes only to a top-level page of `origin`.
    pub(super) fn script(&self, origin: &str) -> serde_json::Result<String> {
        let origin = js_string(origin)?;
        // Parsed rather than evaluated: a `__proto__` key stays a plain key.
        let data = js_string(&serde_json::to_string(self)?)?;

        Ok(format!(
            "if (window === window.top && location.origin === {origin}) \
             window.__CHIMERA_BOOT__ = JSON.parse({data});"
        ))
    }
}

/// `value` as a JavaScript string literal. The settings hold text that an HTTP
/// administrator may write, which must not become code running as the desktop
/// owner: not here, nor where an old Android WebView inlines the script in the
/// page's HTML and a `</script>` would end it.
fn js_string(value: &str) -> serde_json::Result<String> {
    Ok(serde_json::to_string(value)?
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029"))
}

/// The `location.origin` of the application's own pages.
pub(super) fn page_origin(app: &tauri::AppHandle) -> String {
    let dev_url = if tauri::is_dev() {
        app.config().build.dev_url.as_ref()
    } else {
        None
    };

    origin_of(dev_url)
}

/// Not `Url::origin` for the shipped pages: it is opaque, `null`, for `tauri:`.
/// `http` holds while no window turns `use_https_scheme` on.
fn origin_of(dev_url: Option<&tauri::Url>) -> String {
    match dev_url {
        Some(url) => url.origin().ascii_serialization(),
        None if cfg!(any(windows, target_os = "android")) => "http://tauri.localhost".into(),
        None => "tauri://localhost".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_data_is_not_script_source() {
        let encoded = js_string("</script>\u{2028}\u{2029}").unwrap();
        assert!(!encoded.contains(['<', '\u{2028}', '\u{2029}']));
        assert_eq!(
            serde_json::from_str::<String>(&encoded).unwrap(),
            "</script>\u{2028}\u{2029}"
        );
    }
    #[test]
    fn a_page_is_known_by_its_origin() {
        let dev = tauri::Url::parse("http://localhost:3040/main?x=1").unwrap();
        assert_eq!(origin_of(Some(&dev)), "http://localhost:3040");

        let shipped = if cfg!(any(windows, target_os = "android")) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        assert_eq!(origin_of(None), shipped);
    }
}
