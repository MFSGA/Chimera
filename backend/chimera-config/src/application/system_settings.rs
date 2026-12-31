//! The application settings that change how the host system behaves, as one request contract.
//!
//! They start with the OS integration the application manages for the user (autostart, the
//! system proxy, its guard and bypass list, the PAC URL) and the network rules that switch it. Ordinary preferences are
//! [`super::ApplicationPreferencesPatch`]; hotkeys, service mode and core
//! selection have dedicated commands.

use serde::{Deserialize, Deserializer, Serialize};
use specta::Type;
use url::Url;

use crate::request::{FieldsRejected, reject_present};

use super::{ChimeraAppConfigPatch, NetworkAutomation};

/// A patch of the system-affecting application settings.
///
/// `network_automation` is a system setting because a rule applies by writing the system proxy,
/// TUN and transparent proxy switches, which this request owns: a principal that may not change
/// those directly must not be able to change them through a rule.
///
/// An omitted field stays unchanged, and so does a field sent as `null`; only `pac_url` treats
/// an explicit `null` as "clear the value" (a double option). Unrelated unknown keys and old
/// aliases behave as before, and a field of another class refuses the whole patch instead of being
/// silently dropped.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(default)]
pub struct SystemSettingsPatch {
    pub enable_auto_launch: Option<bool>,
    pub enable_system_proxy: Option<bool>,
    pub enable_proxy_guard: Option<bool>,
    pub system_proxy_bypass: Option<String>,
    pub proxy_guard_interval: Option<u64>,
    #[serde(with = "::serde_with::rust::double_option")]
    #[specta(type = Option<Option<Url>>)]
    pub pac_url: Option<Option<Url>>,
    pub network_automation: Option<NetworkAutomation>,
}

impl TryFrom<ChimeraAppConfigPatch> for SystemSettingsPatch {
    type Error = FieldsRejected;

    /// Projects the system-affecting fields. Any present field of another class, whatever its
    /// value, refuses the whole patch.
    ///
    /// The destructure names every field of the full patch, so a field added to the config must
    /// be classified here before this compiles.
    fn try_from(patch: ChimeraAppConfigPatch) -> Result<Self, Self::Error> {
        let ChimeraAppConfigPatch {
            app_singleton_port,
            app_log_level,
            core_logs,
            language,
            theme_mode,
            traffic_graph,
            enable_memory_usage,
            lighten_animation_effects,
            enable_service_mode,
            enable_activity_notifications,
            profile_file_opener,
            enable_auto_launch,
            enable_silent_start,
            enable_system_proxy,
            enable_proxy_guard,
            system_proxy_bypass,
            proxy_guard_interval,
            theme_color,
            core,
            first_run,
            core_run_intent,
            core_variants,
            hotkeys,
            default_latency_test,
            enable_builtin_enhanced,
            proxy_layout_column,
            max_log_files,
            max_log_file_size,
            enable_auto_check_update,
            enable_auto_download_update,
            release_channel,
            update_sources,
            tray_selector_mode,
            always_on_top,
            tray_menu_mode,
            tray_left_click_action,
            tray_normal_icon_tone,
            window_close,
            section_open,
            network_statistic_widget,
            network_statistic_widget_logo,
            traffic_retention,
            enable_local_ip_probe,
            stun_servers,
            ip_lookup_providers,
            remote_access,
            network_automation,
            pac_url,
            enable_tray_text,
            enable_tray_traffic,
            use_legacy_ui,
            window_type,
            tray_menu_close_behavior,
        } = patch;

        reject_present!(
            "system settings";
            remote_access,
            hotkeys,
            enable_service_mode,
            enable_activity_notifications,
            profile_file_opener,
            core,
            first_run,
            core_run_intent,
            core_variants,
            app_singleton_port,
            app_log_level,
            core_logs,
            language,
            theme_mode,
            traffic_graph,
            enable_memory_usage,
            lighten_animation_effects,
            enable_silent_start,
            theme_color,
            default_latency_test,
            enable_builtin_enhanced,
            proxy_layout_column,
            max_log_files,
            max_log_file_size,
            enable_auto_check_update,
            enable_auto_download_update,
            release_channel,
            update_sources,
            tray_selector_mode,
            always_on_top,
            tray_menu_mode,
            tray_left_click_action,
            tray_normal_icon_tone,
            network_statistic_widget,
            network_statistic_widget_logo,
            traffic_retention,
            enable_local_ip_probe,
            stun_servers,
            ip_lookup_providers,
            enable_tray_text,
            enable_tray_traffic,
            use_legacy_ui,
            window_type,
            tray_menu_close_behavior;
            nested: window_close,section_open,
        )?;

        Ok(Self {
            enable_auto_launch,
            enable_system_proxy,
            enable_proxy_guard,
            system_proxy_bypass,
            proxy_guard_interval,
            pac_url,
            network_automation,
        })
    }
}

impl From<SystemSettingsPatch> for ChimeraAppConfigPatch {
    /// The full patch that writes exactly the system-affecting settings. Every other field stays
    /// unset.
    fn from(system: SystemSettingsPatch) -> Self {
        let SystemSettingsPatch {
            enable_auto_launch,
            enable_system_proxy,
            enable_proxy_guard,
            system_proxy_bypass,
            proxy_guard_interval,
            pac_url,
            network_automation,
        } = system;

        Self {
            enable_auto_launch,
            enable_system_proxy,
            enable_proxy_guard,
            system_proxy_bypass,
            proxy_guard_interval,
            pac_url,
            network_automation,
            ..Self::default()
        }
    }
}

impl<'de> Deserialize<'de> for SystemSettingsPatch {
    /// Decodes the full patch first, so omitted and `null` fields, aliases and unknown keys behave
    /// exactly as before, then refuses a present field of another class before building the
    /// contract.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        ChimeraAppConfigPatch::deserialize(deserializer)?
            .try_into()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::{
        application::{ApplicationPreferencesPatch, ChimeraAppConfig},
        request::testing::assert_refused,
    };

    fn decode(value: Value) -> Result<SystemSettingsPatch, String> {
        serde_json::from_value(value).map_err(|error| error.to_string())
    }

    /// The serialized default config: every value is a valid spelling and a same-value write.
    fn default_config() -> Value {
        serde_json::to_value(ChimeraAppConfig::default()).unwrap()
    }

    /// Every field the system request refuses, with the serialized default and, where it
    /// differs, a valid value that changes it. The refusal helper proves each body is a valid
    /// unrestricted patch before it asserts the narrow request refuses it.
    fn refused_fields() -> Vec<(&'static str, Value)> {
        let config = default_config();
        let mut fields: Vec<_> = REFUSED
            .into_iter()
            .map(|field| (field, config[field].clone()))
            .collect();
        fields.extend([
            ("hotkeys", json!([])),
            ("enable_service_mode", json!(false)),
            ("enable_activity_notifications", json!(false)),
            ("enable_service_mode", json!(true)),
            ("enable_activity_notifications", json!(true)),
            (
                "profile_file_opener",
                json!({"type": "custom", "path": "editor"}),
            ),
            ("core", json!("mihomo")),
            ("first_run", json!({"notice":null})),
            ("core_run_intent", json!("stopped")),
            ("language", json!("en")),
            ("theme_mode", json!("light")),
            ("traffic_graph", json!(false)),
            ("enable_memory_usage", json!(false)),
            ("max_log_files", json!(0)),
            ("update_sources", json!([])),
            ("stun_servers", json!([])),
            ("release_channel", json!(null)),
            ("section_open", json!({"global":"last"})),
            ("window_close", json!({"global": "hide"})),
        ]);
        fields
    }

    const REFUSED: [&str; 42] = [
        "hotkeys",
        "enable_service_mode",
        "enable_activity_notifications",
        "profile_file_opener",
        "core",
        "first_run",
        "core_run_intent",
        "app_singleton_port",
        "app_log_level",
        "core_logs",
        "language",
        "theme_mode",
        "traffic_graph",
        "enable_memory_usage",
        "lighten_animation_effects",
        "enable_silent_start",
        "theme_color",
        "default_latency_test",
        "enable_builtin_enhanced",
        "proxy_layout_column",
        "max_log_files",
        "max_log_file_size",
        "enable_auto_check_update",
        "enable_auto_download_update",
        "release_channel",
        "update_sources",
        "tray_selector_mode",
        "always_on_top",
        "tray_menu_mode",
        "tray_left_click_action",
        "tray_normal_icon_tone",
        "section_open",
        "window_close",
        "traffic_retention",
        "enable_local_ip_probe",
        "stun_servers",
        "ip_lookup_providers",
        "enable_tray_text",
        "enable_tray_traffic",
        "use_legacy_ui",
        "window_type",
        "tray_menu_close_behavior",
    ];

    #[test]
    fn every_other_class_field_refuses_the_whole_patch_whatever_its_value() {
        for (field, value) in refused_fields() {
            assert_refused::<ChimeraAppConfigPatch, SystemSettingsPatch>(
                "system settings",
                field,
                json!({ field: value }),
            );
            // Mixed with an allowed field: nothing of the patch is accepted.
            assert_refused::<ChimeraAppConfigPatch, SystemSettingsPatch>(
                "system settings",
                field,
                json!({ field: value, "enable_system_proxy": true }),
            );
        }
        let error = decode(json!({
            "hotkeys": [], "enable_service_mode": false, "core": "mihomo",
            "language": "en"
        }))
        .unwrap_err();
        assert!(error.contains("[\"hotkeys\", \"enable_service_mode\", \"core\", \"language\"]"));
    }

    #[test]
    fn omitted_and_null_fields_keep_their_meaning() {
        let mut body = json!({"enable_system_proxy": false, "pac_url": null});
        // A null field of another class writes nothing, so it is accepted.
        for (field, _) in refused_fields() {
            // A nested patch is an object, never null.
            if field != "release_channel" && field != "window_close" && field != "section_open" {
                body[field] = Value::Null;
            }
        }
        let patch = decode(body).unwrap();
        let full = ChimeraAppConfigPatch::from(patch);
        assert_eq!(full.enable_system_proxy, Some(false));
        // The clearable setting clears on an explicit null ...
        assert_eq!(full.pac_url, Some(None));
        // ... every other null is a no-op ...
        assert!(full.enable_auto_launch.is_none() && full.system_proxy_bypass.is_none());
        // ... and an omitted field stays unchanged.
        let untouched = ChimeraAppConfigPatch::from(decode(json!({})).unwrap());
        assert!(untouched.pac_url.is_none());
        // `release_channel` clears on null, so it is a write of another class and is refused.
        let error = decode(json!({"release_channel": null})).unwrap_err();
        assert!(error.contains("\"release_channel\""), "{error}");
    }

    #[test]
    fn unrelated_unknown_keys_and_old_aliases_are_still_accepted() {
        let patch = decode(json!({
            "a_future_setting": true, "remoteAccess": null,
            "proxy_guard_duration": 15,
        }))
        .unwrap();
        assert_eq!(patch.proxy_guard_interval, Some(15));
        // The `clash_core` alias names a field of another class and stays refused under it.
        let error = decode(json!({"clash_core": "mihomo"})).unwrap_err();
        assert!(error.contains("\"core\""), "{error}");
    }

    #[test]
    fn the_converted_patch_writes_only_system_settings() {
        let patch = decode(json!({
            "enable_auto_launch": false, "enable_system_proxy": false, "enable_proxy_guard": false,
            "system_proxy_bypass": "", "proxy_guard_interval": 0,
            "pac_url": "http://127.0.0.1/proxy.pac",
            "network_automation": {"enabled": false},
        }))
        .unwrap();
        let full = serde_json::to_value(ChimeraAppConfigPatch::from(patch)).unwrap();
        let mut full = full.as_object().unwrap().clone();
        // The nested window patch serializes as an empty object: it names no leaf.
        assert_eq!(full.remove("section_open"), Some(json!({})));
        assert_eq!(full.remove("window_close"), Some(json!({})));
        let mut keys: Vec<_> = full.keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "enable_auto_launch",
                "enable_proxy_guard",
                "enable_system_proxy",
                "network_automation",
                "pac_url",
                "proxy_guard_interval",
                "system_proxy_bypass"
            ]
        );
    }

    #[test]
    fn the_schema_describes_only_the_permitted_fields() {
        let mut types = specta::Types::default();
        let definition = <SystemSettingsPatch as Type>::definition(&mut types);
        let rendered = format!("{definition:?}{types:?}");
        for (field, _) in refused_fields() {
            assert!(
                !rendered.contains(&format!("{field:?}")),
                "{field} is advertised"
            );
        }
        assert!(rendered.contains("\"enable_system_proxy\"") && rendered.contains("\"pac_url\""));
    }

    /// Each configured field is written by exactly one request type, or by a dedicated command;
    /// none is writable through two request types and none is silently unwritable. The sample is
    /// the serialized default config, so a newly added field takes part automatically.
    #[test]
    fn every_config_field_has_exactly_one_request_type() {
        const DEDICATED: [&str; 9] = [
            "hotkeys",
            "enable_service_mode",
            "enable_activity_notifications",
            "remote_access",
            "core",
            "first_run",
            "core_run_intent",
            "core_variants",
            "profile_file_opener",
        ];
        let config = serde_json::to_value(ChimeraAppConfig::default()).unwrap();
        for (field, value) in config.as_object().unwrap() {
            // A default `null` (an unset clearable field) is spelled as a write in both requests.
            let body = json!({ field: value });
            let empty = serde_json::to_value(ChimeraAppConfigPatch::default()).unwrap();
            let writes = |converted: Option<ChimeraAppConfigPatch>| {
                converted.is_some_and(|patch| {
                    serde_json::to_value(patch)
                        .unwrap()
                        .as_object()
                        .unwrap()
                        .get(field)
                        != empty.get(field)
                })
            };
            let preferences = writes(
                serde_json::from_value::<ApplicationPreferencesPatch>(body.clone())
                    .ok()
                    .map(Into::into),
            );
            let system = writes(
                serde_json::from_value::<SystemSettingsPatch>(body)
                    .ok()
                    .map(Into::into),
            );
            let expected = usize::from(!DEDICATED.contains(&field.as_str()));
            assert_eq!(
                usize::from(preferences) + usize::from(system),
                expected,
                "{field}: preferences={preferences} system={system}"
            );
        }
    }
}
