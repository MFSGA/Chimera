use csscolorparser::Color as CssColor;
use serde::{Deserialize, Serialize};
use specta::Type;
use struct_patch::Patch;

mod clash_core;
mod core_logs;
mod first_run;
mod i18n;
mod logging;
mod network_automation;
mod permission;
mod public_ip_probe;
mod section_open;
mod traffic;
mod update;
mod widget;
pub use section_open::*;
mod window_close;

pub use clash_core::*;
pub use core_logs::*;
pub use first_run::*;
pub use i18n::*;
pub use logging::*;
pub use network_automation::*;
pub use permission::*;
mod remote_access;
pub use public_ip_probe::*;
pub use remote_access::*;
pub use traffic::*;
pub use update::*;
pub use widget::*;
pub use window_close::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default, Type)]
#[serde(rename_all = "snake_case")]
pub enum ProxiesSelectorMode {
    Hidden,
    #[default]
    Normal,
    Submenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default, Type)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default, Type)]
#[serde(rename_all = "snake_case")]
pub enum CoreRunIntent {
    #[default]
    Running,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseChannel {
    Stable,
    Beta,
    Nightly,
}

impl ReleaseChannel {
    pub fn resolve(self, preference: Option<Self>) -> Self {
        if self == Self::Nightly {
            Self::Nightly
        } else {
            preference.unwrap_or(self)
        }
    }
}

/// Whether the tray menu uses the system-native menu or the WebView menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TrayMenuMode {
    Native,
    Webview,
}

impl Default for TrayMenuMode {
    fn default() -> Self {
        if cfg!(windows) {
            TrayMenuMode::Webview
        } else {
            TrayMenuMode::Native
        }
    }
}

/// What a left click on the tray icon does. A right click always opens the
/// tray menu.
///
/// Platform-dependent default: `OpenMenu` on macOS, where a menu bar item opens
/// its menu on click, and `OpenApp` elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TrayLeftClickAction {
    OpenApp,
    OpenMenu,
}

impl Default for TrayLeftClickAction {
    fn default() -> Self {
        if cfg!(target_os = "macos") {
            TrayLeftClickAction::OpenMenu
        } else {
            TrayLeftClickAction::OpenApp
        }
    }
}

/// Which bundled logo the tray shows while no proxy is on. A normal icon the
/// user stored replaces it whatever this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TrayNormalIconTone {
    /// The black logo on a light taskbar or menu bar and the white logo on a
    /// dark one. Linux has no reliable way to tell a panel's color, so it
    /// shows the white logo.
    #[default]
    Auto,
    /// Always the white logo, for a dark bar.
    White,
    /// Always the black logo, for a light bar.
    Black,
}

/// What happens to the WebView tray menu window when it loses focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default, Type)]
#[serde(rename_all = "snake_case")]
pub enum TrayMenuCloseBehavior {
    #[default]
    Hide,
    Close,
}

/// Chimera-specific dual-UI selector retained as a real product difference from REF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Default, Type)]
#[serde(rename_all = "snake_case")]
pub enum WindowType {
    Main,
    #[default]
    Legacy,
}

/// The desktop application's choice of program for opening a profile file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Default, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProfileFileOpener {
    #[default]
    SystemDefault,
    VsCode,
    Zed,
    NotepadPlusPlus,
    Custom {
        path: std::path::PathBuf,
    },
}

/// Typed application-owned subset of the legacy `verge.yaml` schema.
///
/// Clash-owned fields live in `clash::config::ClashConfig`; window geometry
/// remains session-state compatibility until the dual-UI state migration lands.
#[derive(Debug, Clone, Deserialize, Serialize, Type, Patch)]
#[serde(default)]
#[patch(attribute(serde_with::skip_serializing_none))]
#[patch(attribute(derive(Debug, Default, Clone, Serialize, Deserialize, specta::Type)))]
#[patch(attribute(serde(default)))]
#[patch(attribute(specta(skip_attr = "serde")))]
pub struct ChimeraAppConfig {
    /// app listening port for app singleton
    #[patch(attribute(specta(optional)))]
    pub app_singleton_port: u16,
    #[patch(attribute(specta(optional)))]
    pub app_log_level: LoggingLevel,
    #[patch(attribute(specta(optional)))]
    #[serde(default)]
    pub first_run: FirstRunState,
    #[patch(attribute(specta(optional)))]
    pub language: I18nLanguage,
    #[patch(attribute(specta(optional)))]
    pub theme_mode: ThemeMode,
    /// Public-IP discovery requires explicit opt-in (ref defaults to false).
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub enable_local_ip_probe: bool,
    /// STUN destinations, with no HTTP fallback unless separately consented to.
    #[serde(default = "default_stun_servers")]
    #[patch(attribute(specta(optional)))]
    pub stun_servers: Vec<StunServer>,
    /// HTTP lookup providers are never used until individually consented to.
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub ip_lookup_providers: Vec<IpLookupProvider>,
    /// enable traffic graph
    #[patch(attribute(specta(optional)))]
    pub traffic_graph: bool,
    /// show memory info (only for Clash Meta)
    #[patch(attribute(specta(optional)))]
    pub enable_memory_usage: bool,
    #[patch(attribute(specta(optional)))]
    pub lighten_animation_effects: bool,
    #[patch(attribute(specta(optional)))]
    pub enable_service_mode: bool,

    /// Allow desktop activity reminders while the main window is hidden.
    #[serde(default = "default_activity_notifications")]
    #[patch(attribute(specta(optional)))]
    pub enable_activity_notifications: bool,

    /// Device-local program selection; RPC writes require the desktop-only command.
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub profile_file_opener: ProfileFileOpener,

    #[patch(attribute(specta(optional)))]
    pub enable_auto_launch: bool,
    #[patch(attribute(specta(optional)))]
    pub enable_silent_start: bool,
    #[patch(attribute(specta(optional)))]
    pub enable_system_proxy: bool,
    #[patch(attribute(specta(optional)))]
    pub enable_proxy_guard: bool,
    #[patch(attribute(specta(optional)))]
    pub system_proxy_bypass: String,
    #[patch(attribute(specta(optional)))]
    #[patch(attribute(serde(alias = "proxy_guard_duration")))]
    pub proxy_guard_interval: u64,
    #[specta(type = String)]
    #[patch(attribute(specta(type = String)))]
    #[patch(attribute(specta(optional)))]
    pub theme_color: CssColor,
    #[patch(attribute(specta(optional)))]
    #[patch(attribute(serde(alias = "clash_core")))]
    pub core: ClashCore,

    /// Durable desired lifecycle state of the proxy core (`running` or `stopped`).
    /// Written only by dedicated core lifecycle operations, never by preference or
    /// system-settings patches.
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub core_run_intent: CoreRunIntent,
    #[serde(default)]
    #[specta(skip)]
    #[patch(attribute(specta(skip)))]
    pub core_variants: std::collections::BTreeMap<ClashCore, std::collections::BTreeSet<String>>,

    /// hotkey map, formatted as `{func},{key}`
    #[patch(attribute(specta(optional)))]
    pub hotkeys: Vec<String>,
    /// default URL used for latency tests
    #[patch(attribute(specta(optional)))]
    pub default_latency_test: String,
    #[patch(attribute(specta(optional)))]
    pub enable_builtin_enhanced: bool,
    /// proxy page layout column count
    #[patch(attribute(specta(optional)))]
    pub proxy_layout_column: i32,
    #[patch(attribute(specta(optional)))]
    pub max_log_files: usize,

    /// 单个日志文件的大小上限，单位：MiB
    #[serde(default = "default_max_log_file_size")]
    #[patch(attribute(specta(optional)))]
    pub max_log_file_size: u64,

    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub core_logs: CoreLogSettings,
    #[patch(attribute(specta(optional)))]
    pub enable_auto_check_update: bool,
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub enable_auto_download_update: bool,
    /// None in older configurations means the channel of the installed build.
    #[serde(default)]
    #[patch(attribute(serde(default, with = "::serde_with::rust::double_option")))]
    #[patch(attribute(specta(type = Option<Option<ReleaseChannel>>)))]
    #[patch(attribute(specta(optional)))]
    pub release_channel: Option<ReleaseChannel>,
    /// Enabled application update package sources, in priority order.
    #[serde(default = "default_update_sources")]
    #[patch(attribute(specta(optional)))]
    pub update_sources: Vec<UpdateSource>,
    #[patch(attribute(specta(optional)))]
    #[patch(attribute(serde(alias = "clash_tray_selector")))]
    pub tray_selector_mode: ProxiesSelectorMode,
    #[patch(attribute(specta(optional)))]
    pub always_on_top: bool,
    #[patch(attribute(specta(optional)))]
    pub tray_menu_mode: TrayMenuMode,

    /// What a left click on the tray icon does.
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub tray_left_click_action: TrayLeftClickAction,

    /// Which bundled logo the tray shows while no proxy is on.
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub tray_normal_icon_tone: TrayNormalIconTone,

    /// Ref-style window close policy. A missing field preserves Destroy.
    #[patch(nesting)]
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub window_close: WindowCloseSettings,
    #[patch(nesting)]
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub section_open: SectionOpenSettings,
    #[patch(attribute(specta(optional)))]
    pub tray_menu_close_behavior: TrayMenuCloseBehavior,
    #[patch(attribute(specta(optional)))]
    pub network_statistic_widget: NetworkStatisticWidgetConfig,
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub network_statistic_widget_logo: NetworkStatisticWidgetLogo,
    /// How long recorded connection traffic is kept.
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub traffic_retention: TrafficRetention,
    /// Remote access is written by a dedicated, authorized command.
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub remote_access: RemoteAccessConfig,
    /// Ref network-specific capture policy, saved atomically as one document.
    /// Remains disabled until the network observer and permission-scoped RPC
    /// have a production owner in Chimera.
    #[serde(default)]
    #[patch(attribute(specta(optional)))]
    pub network_automation: NetworkAutomation,
    /// PAC URL for automatic proxy configuration.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[patch(attribute(serde(default, with = "::serde_with::rust::double_option")))]
    #[patch(attribute(specta(type = Option<Option<String>>)))]
    #[patch(attribute(specta(optional)))]
    pub pac_url: Option<url::Url>,
    #[patch(attribute(specta(optional)))]
    pub enable_tray_text: bool,
    #[patch(attribute(specta(optional)))]
    pub enable_tray_traffic: bool,
    /// Use legacy UI (the original `/` route) when opening the app.
    #[patch(attribute(specta(optional)))]
    pub use_legacy_ui: bool,
    #[patch(attribute(specta(optional)))]
    pub window_type: WindowType,
}

impl ChimeraAppConfig {
    /// The generic settings IPC does not carry the sensitive network rule
    /// document. Only a future permission-scoped RPC may return SSIDs,
    /// gateway MACs, rule IDs or network-specific action preferences.
    #[must_use]
    pub fn unprivileged_settings_view(&self) -> Self {
        let mut result = self.clone();
        result.network_automation = NetworkAutomation::default();
        result.remote_access = RemoteAccessConfig::default();
        result.first_run = FirstRunState::default();
        result
    }
}

fn default_max_log_file_size() -> u64 {
    10
}

impl Default for ChimeraAppConfig {
    fn default() -> Self {
        Self {
            app_singleton_port: 0,
            app_log_level: LoggingLevel::default(),
            first_run: FirstRunState::default(),
            language: default_i18n_language(),
            theme_mode: ThemeMode::System,
            enable_local_ip_probe: false,
            stun_servers: default_stun_servers(),
            ip_lookup_providers: Vec::new(),
            traffic_graph: true,
            enable_memory_usage: true,
            lighten_animation_effects: false,
            enable_service_mode: false,
            enable_activity_notifications: default_activity_notifications(),
            profile_file_opener: ProfileFileOpener::default(),
            enable_auto_launch: false,
            enable_silent_start: false,
            enable_system_proxy: false,
            enable_proxy_guard: false,
            system_proxy_bypass: String::new(),
            proxy_guard_interval: 10,
            theme_color: CssColor::from_rgba8(24, 103, 192, 255),
            core: ClashCore::default(),
            core_run_intent: CoreRunIntent::default(),
            core_variants: Default::default(),
            hotkeys: Vec::new(),
            default_latency_test: "http://www.gstatic.com/generate_204".into(),
            enable_builtin_enhanced: true,
            proxy_layout_column: 0,
            max_log_files: 7,
            max_log_file_size: default_max_log_file_size(),
            core_logs: CoreLogSettings::default(),
            enable_auto_check_update: true,
            enable_auto_download_update: false,
            release_channel: None,
            update_sources: default_update_sources(),
            tray_selector_mode: ProxiesSelectorMode::default(),
            always_on_top: false,
            tray_menu_mode: TrayMenuMode::default(),
            tray_left_click_action: TrayLeftClickAction::default(),
            tray_normal_icon_tone: TrayNormalIconTone::default(),
            window_close: WindowCloseSettings::default(),
            section_open: SectionOpenSettings::default(),
            tray_menu_close_behavior: TrayMenuCloseBehavior::default(),
            network_statistic_widget: NetworkStatisticWidgetConfig::default(),
            network_statistic_widget_logo: NetworkStatisticWidgetLogo::default(),
            traffic_retention: TrafficRetention::default(),
            remote_access: RemoteAccessConfig::default(),
            network_automation: NetworkAutomation::default(),
            pac_url: None,
            enable_tray_text: false,
            enable_tray_traffic: false,
            use_legacy_ui: false,
            window_type: WindowType::Legacy,
        }
    }
}

fn default_activity_notifications() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use struct_patch::Status;

    #[test]
    fn profile_file_opener_defaults_for_older_configs() {
        let mut value = serde_json::to_value(ChimeraAppConfig::default()).unwrap();
        value.as_object_mut().unwrap().remove("profile_file_opener");
        let config: ChimeraAppConfig = serde_json::from_value(value).unwrap();
        assert_eq!(config.profile_file_opener, ProfileFileOpener::SystemDefault);
    }

    /// A file written before the tray click and icon tone settings existed
    /// still loads, with their defaults.
    #[test]
    fn tray_click_and_icon_tone_default_when_missing() {
        let mut value = serde_json::to_value(ChimeraAppConfig::default()).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("tray_left_click_action");
        object.remove("tray_normal_icon_tone");
        let config: ChimeraAppConfig = serde_json::from_value(value).unwrap();
        assert_eq!(
            config.tray_left_click_action,
            TrayLeftClickAction::default()
        );
        assert_eq!(config.tray_normal_icon_tone, TrayNormalIconTone::Auto);
    }

    #[test]
    fn max_log_file_size_defaults_for_existing_configurations() {
        let mut value = serde_json::to_value(ChimeraAppConfig::default()).unwrap();
        value.as_object_mut().unwrap().remove("max_log_file_size");
        let config: ChimeraAppConfig = serde_json::from_value(value).unwrap();
        assert_eq!(config.max_log_file_size, 10);
    }

    #[test]
    fn remote_access_defaults_off_and_cannot_be_written_by_generic_settings() {
        let mut old = serde_json::to_value(ChimeraAppConfig::default()).unwrap();
        old.as_object_mut().unwrap().remove("remote_access");
        let config: ChimeraAppConfig = serde_json::from_value(old).unwrap();
        assert_eq!(config.remote_access, RemoteAccessConfig::default());
        let mut enabled = config;
        enabled.remote_access.local_socket.enabled = true;
        let decoded: ChimeraAppConfig =
            serde_json::from_value(serde_json::to_value(&enabled).unwrap()).unwrap();
        assert_eq!(decoded.remote_access, enabled.remote_access);
        assert_eq!(
            decoded.unprivileged_settings_view().remote_access,
            RemoteAccessConfig::default()
        );
        for request in [
            serde_json::json!({"remote_access": {}}),
            serde_json::json!({"remote_access": {"local_socket": {"enabled": true}}}),
        ] {
            assert!(
                serde_json::from_value::<ApplicationPreferencesPatch>(request.clone()).is_err()
            );
            assert!(serde_json::from_value::<SystemSettingsPatch>(request).is_err());
        }
    }

    #[test]
    fn core_run_intent_defaults_to_running_when_missing() {
        let mut value = serde_json::to_value(ChimeraAppConfig::default()).unwrap();
        assert_eq!(value["core_run_intent"], "running");
        value.as_object_mut().unwrap().remove("core_run_intent");
        let config: ChimeraAppConfig = serde_json::from_value(value).unwrap();
        assert_eq!(config.core_run_intent, CoreRunIntent::Running);
    }

    #[test]
    fn network_automation_defaults_from_old_configs_and_replaces_as_a_whole() {
        let mut value = serde_json::to_value(ChimeraAppConfig::default()).unwrap();
        value.as_object_mut().unwrap().remove("network_automation");
        let mut config: ChimeraAppConfig = serde_json::from_value(value).unwrap();
        assert_eq!(config.network_automation, NetworkAutomation::default());

        let patch: ChimeraAppConfigPatch = serde_json::from_str(
            r#"{"network_automation":{"enabled":false,"default_actions":{"tun":"disable"}}}"#,
        )
        .unwrap();
        config.apply(patch);
        assert_eq!(
            config.network_automation.default_actions,
            MechanismActions {
                tun: MechanismAction::Disable,
                ..Default::default()
            }
        );
        assert!(!config.network_automation.enabled);

        let patch: ChimeraAppConfigPatch =
            serde_json::from_str(r#"{"network_automation":{"rules":[]}}"#).unwrap();
        config.apply(patch);
        assert_eq!(config.network_automation, NetworkAutomation::default());
    }

    #[test]
    fn generic_settings_view_redacts_all_network_rule_identifiers_and_conditions() {
        let mut config = ChimeraAppConfig::default();
        config.network_automation = serde_json::from_value(serde_json::json!({
            "enabled": false,
            "default_actions": { "system_proxy": "disable" },
            "rules": [{
                "id": "private-network-id",
                "name": "Private network name",
                "conditions": {
                    "wifi_ssid": "private-wifi-ssid",
                    "gateway_mac": "aa:bb:cc:dd:ee:ff"
                }
            }]
        }))
        .unwrap();
        let view = config.unprivileged_settings_view();
        assert_eq!(view.network_automation, NetworkAutomation::default());
        assert_eq!(view.language, config.language);
        assert_eq!(view.enable_system_proxy, config.enable_system_proxy);
        let serialized = serde_json::to_string(&view).unwrap();
        for sensitive in [
            "private-network-id",
            "Private network name",
            "private-wifi-ssid",
            "aa:bb:cc:dd:ee:ff",
        ] {
            assert!(!serialized.contains(sensitive), "leaked {sensitive}");
        }
        assert_eq!(config.network_automation.rules.len(), 1);
    }

    #[test]
    fn local_ip_probe_is_opt_in_and_can_be_patched() {
        let mut config: ChimeraAppConfig =
            serde_yaml_ng::from_str("enable_system_proxy: true\n").unwrap();
        assert!(!config.enable_local_ip_probe);
        assert_eq!(config.stun_servers, default_stun_servers());
        let patch: ChimeraAppConfigPatch =
            serde_yaml_ng::from_str("enable_local_ip_probe: true\n").unwrap();
        config.apply(patch);
        assert!(config.enable_local_ip_probe);
    }

    #[test]
    fn patch_honours_legacy_aliases() {
        let patch: ChimeraAppConfigPatch = serde_yaml_ng::from_str(
            "proxy_guard_duration: 45\nclash_core: chimera-client\nclash_tray_selector: hidden\n",
        )
        .expect("aliased patch must deserialize");

        assert_eq!(patch.proxy_guard_interval, Some(45));
        assert_eq!(patch.core, Some(ClashCore::ChimeraClient));
        assert_eq!(patch.tray_selector_mode, Some(ProxiesSelectorMode::Hidden));
        assert!(!patch.is_empty());
    }

    #[test]
    fn missing_window_close_patch_defaults_and_nested_override_keeps_other_fields() {
        let patch: ChimeraAppConfigPatch =
            serde_yaml_ng::from_str("enable_silent_start: true\n").unwrap();
        let mut config = ChimeraAppConfig::default();
        config.window_close.global = WindowCloseBehavior::Hide;
        config.apply(patch);
        assert!(config.enable_silent_start);
        assert_eq!(config.window_close.global, WindowCloseBehavior::Hide);

        let patch: ChimeraAppConfigPatch =
            serde_yaml_ng::from_str("window_close:\n  editor: hide\n").unwrap();
        config.apply(patch);
        assert_eq!(config.window_close.global, WindowCloseBehavior::Hide);
        assert_eq!(config.window_close.main, WindowCloseOverride::Inherit);
        assert_eq!(config.window_close.editor, WindowCloseOverride::Hide);
    }

    #[test]
    fn patch_skips_absent_fields() {
        let mut patch = ChimeraAppConfig::new_empty_patch();
        patch.enable_system_proxy = Some(true);
        let dumped = serde_yaml_ng::to_string(&patch).expect("serialize patch");
        assert!(dumped.contains("enable_system_proxy: true"));
        assert!(!dumped.contains("enable_service_mode"));
    }

    #[test]
    fn missing_ref_fields_use_compatibility_defaults() {
        let config: ChimeraAppConfig =
            serde_yaml_ng::from_str("enable_system_proxy: true\nwindow_type: legacy\n")
                .expect("older typed config must remain readable");

        assert!(config.enable_system_proxy);
        assert_eq!(config.app_singleton_port, 0);
        assert!(config.traffic_graph);
        assert_eq!(
            config.default_latency_test,
            "http://www.gstatic.com/generate_204"
        );
        assert!(!config.use_legacy_ui);
        assert!(!config.enable_auto_download_update);
        assert_eq!(config.release_channel, None);
        assert_eq!(config.update_sources, default_update_sources());
    }

    #[test]
    fn update_channel_patch_preserves_clear_and_set_semantics() {
        let set: ChimeraAppConfigPatch =
            serde_yaml_ng::from_str("release_channel: beta\n").expect("channel patch");
        assert_eq!(set.release_channel, Some(Some(ReleaseChannel::Beta)));

        let clear: ChimeraAppConfigPatch =
            serde_yaml_ng::from_str("release_channel: null\n").expect("clear patch");
        assert_eq!(clear.release_channel, Some(None));

        let sources: ChimeraAppConfigPatch =
            serde_yaml_ng::from_str("update_sources: [ghfast, sourceforge, github, chimera]\n")
                .expect("source priority patch");
        assert_eq!(
            sources.update_sources,
            Some(vec![
                UpdateSource::Ghfast,
                UpdateSource::Sourceforge,
                UpdateSource::Github,
                UpdateSource::Chimera,
            ])
        );
    }
}

mod settings_view;
pub use settings_view::ApplicationSettings;

mod preferences;
mod system_settings;
pub use preferences::ApplicationPreferencesPatch;
pub use system_settings::SystemSettingsPatch;
