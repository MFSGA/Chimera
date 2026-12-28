//! Single source of truth for runtime command registration and TypeScript bindings.

#[cfg(any(test, all(debug_assertions, not(feature = "e2e"))))]
use std::{io, path::Path};

use tauri_specta::{collect_commands, collect_events};

#[cfg(feature = "agent")]
use crate::features;

/// Align Specta output with serde's flattened Profile enum representation.
#[cfg(any(test, all(debug_assertions, not(feature = "e2e"))))]
pub(crate) fn normalize_typescript_bindings(path: impl AsRef<Path>) -> io::Result<()> {
    // Profile domain types now carry the reference serde representation
    // directly, so generation needs no Chimera-specific flattening rewrite.
    let _ = path.as_ref();
    Ok(())
}

macro_rules! build_builder {
    ($($command_root:ident $(:: $command_path:ident)*),* $(,)?) => {
        tauri_specta::Builder::<tauri::Wry>::new()
            .commands(collect_commands![
                crate::greet,
                crate::ipc::get_sys_proxy,
                crate::ipc::get_profiles,
                crate::ipc::get_configuration_status,
                crate::ipc::get_configuration_status_summary,
                crate::ipc::retry_configuration_runtime,
                crate::ipc::retry_configuration_effect,
                crate::ipc::get_profile_sync_status,
                crate::ipc::get_profile_sync_status_summary,
                crate::ipc::get_profile_sync_runs,
                crate::ipc::get_profile_sync_runs_summary,
                crate::ipc::get_profile_sync_logs,
                crate::ipc::get_runtime_transform_diagnostics,
                crate::ipc::get_runtime_config,
                crate::ipc::get_runtime_yaml,
                crate::ipc::get_runtime_exists,
                crate::ipc::inspect_runtime,
                crate::ipc::inspect_applied_runtime,
                crate::ipc::inspect_runtime_node,
                crate::ipc::inspect_candidate_runtime,
                crate::ipc::inspect_candidate_node,
                crate::ipc::get_postprocessing_output,
                crate::ipc::flush_system_dns_cache,
                crate::ipc::probe_network,
                crate::ipc::probe_direct_egress,
                crate::ipc::get_ip_lookup_providers,
                crate::ipc::test_stun_server,
                crate::ipc::get_pending_deep_links,
                crate::ipc::claim_pending_deep_link,
                crate::ipc::probe_profile_url,
                crate::ipc::import_profile,
                crate::ipc::import_profile_with_mode,
                crate::ipc::view_profile,
                crate::ipc::reorder_profile,
                crate::ipc::reorder_profiles_by_list,
                crate::ipc::set_profile_layout,
                crate::ipc::create_profile_folder,
                crate::ipc::set_proxy_group_layout,
                crate::ipc::create_proxy_group_folder,
                crate::ipc::activate_profile,
                crate::ipc::set_profile_valid_fields,
                crate::ipc::set_global_transforms,
                crate::ipc::patch_profile_metadata,
                crate::ipc::patch_remote_profile_options,
                crate::ipc::replace_profile_definition,
                crate::ipc::update_profile,
                crate::ipc::delete_profile,
                crate::ipc::read_profile_file,
                crate::ipc::save_profile_file,
                crate::ipc::create_profile,
                crate::ipc::create_editor_window,
                crate::ipc::open_candidate_config_window,
                crate::ipc::get_verge_config,
                crate::ipc::get_app_config,
                crate::ipc::get_remote_access_settings,
                crate::ipc::call_rpc,
                crate::ipc::get_http_server_status,
                crate::ipc::get_local_socket_status,
                crate::ipc::get_remote_access_certificate,
                crate::ipc::list_local_networks,
                crate::ipc::create_http_launch_url,
                crate::ipc::open_http_webui,
                crate::ipc::list_remote_access_tokens,
                crate::ipc::create_remote_access_token,
                crate::ipc::revoke_remote_access_token,
                crate::ipc::list_remote_browser_sessions,
                crate::ipc::revoke_remote_browser_session,
                crate::ipc::set_remote_access,
                crate::ipc::reset_remote_access_tls,
                crate::ipc::patch_app_config,
                crate::ipc::get_clash_config,
                crate::ipc::get_dns_features,
                crate::ipc::get_config_features,
                crate::ipc::get_hotkey_functions,
                crate::ipc::patch_verge_config,
                crate::ipc::patch_runtime_overrides,
                crate::ipc::get_clash_info,
                crate::ipc::patch_clash_config,
                crate::ipc::patch_clash_core_config,
                crate::ipc::get_proxies,
                crate::ipc::get_native_proxies,
                crate::ipc::get_proxy_group_icons,
                crate::ipc::select_proxy,
                crate::ipc::clear_proxy_fixed,
                crate::ipc::change_clash_core,
                crate::ipc::get_core_status,
                crate::ipc::get_core_actor_status,
                crate::ipc::get_transparent_proxy_status,
                crate::ipc::get_core_lifecycle_status,
                crate::ipc::url_delay_test,
                crate::ipc::get_ipsb_asn,
                crate::ipc::uwp::invoke_uwp_tool,
                crate::ipc::collect_logs,
                crate::ipc::collect_envs,
                crate::ipc::get_custom_app_dir,
                crate::ipc::set_custom_app_dir,
                crate::ipc::clash_api_get_configs,
                crate::ipc::clash_api_get_version,
                crate::ipc::clash_api_query_dns,
                crate::ipc::clash_api_flush_dns_cache,
                crate::ipc::clash_api_flush_fake_ip_cache,
                crate::ipc::clash_api_get_rules,
                crate::ipc::clash_api_get_providers_rules,
                crate::ipc::clash_api_get_rule_provider_content,
                crate::ipc::clash_api_update_providers_rules,
                crate::ipc::clash_api_get_providers_proxies,
                crate::ipc::update_proxy_provider,
                crate::ipc::healthcheck_proxy_provider,
                crate::ipc::clash_api_get_proxy_delay,
                crate::ipc::clash_api_get_group_delay,
                crate::ipc::test_native_proxy_group_delay,
                crate::ipc::test_native_proxy_node_delay,
                crate::ipc::clash_api_delete_connections,
                crate::ipc::get_traffic_summary,
                crate::ipc::query_traffic_report,
                crate::ipc::query_traffic_usage,
                crate::ipc::query_traffic_usage_by_keys,
                crate::ipc::query_traffic_closed_connections,
                crate::ipc::query_traffic_active_connection_ids,
                crate::ipc::get_clash_ws_connections_state,
                crate::ipc::get_clash_ws_snapshot,
                crate::ipc::set_clash_ws_recording,
                crate::ipc::clear_clash_ws_history,
                crate::ipc::report_frontend_events,
                crate::ipc::list_log_files,
                crate::ipc::open_log_session,
                crate::ipc::query_logs,
                crate::ipc::query_logs_summary,
                crate::ipc::close_log_session,
                crate::ipc::query_core_logs,
                crate::ipc::query_core_logs_summary,
                crate::ipc::get_core_log,
                crate::ipc::get_core_log_status,
                crate::ipc::get_core_log_status_summary,
                crate::ipc::clear_core_logs,
                crate::ipc::subscribe_clash_connection_details,
                crate::ipc::unsubscribe_clash_connection_details,
                crate::ipc::get_app_update_state,
                crate::ipc::get_app_update_changelog,
                crate::ipc::get_release_channel,
                crate::ipc::check_app_update,
                crate::ipc::download_app_update,
                crate::ipc::cancel_app_update_download,
                crate::ipc::install_app_update,
                crate::ipc::discard_app_update_package,
                crate::ipc::set_release_channel,
                crate::ipc::is_portable,
                crate::ipc::is_appimage,
                crate::ipc::install_cli,
                crate::ipc::set_cli_user_path,
                crate::ipc::get_cli_integration,
                crate::ipc::install_agent_skill,
                crate::ipc::is_tray_icon_set,
                crate::ipc::is_widget_icon_set,
                crate::ipc::set_tray_icon_from_bytes,
                crate::ipc::set_widget_icon_from_bytes,
                crate::ipc::set_tray_icon,
                crate::ipc::set_widget_icon,
                crate::ipc::open_that,
                crate::ipc::cleanup_processes,
                crate::ipc::get_server_port,
                crate::ipc::get_core_dir,
                crate::ipc::get_core_agent_skills,
                crate::ipc::get_core_agent_skills_summary,
                crate::ipc::get_service_install_prompt,
                crate::ipc::open_app_config_dir,
                crate::ipc::open_app_data_dir,
                crate::ipc::open_core_dir,
                crate::ipc::open_logs_dir,
                crate::ipc::get_core_version,
                crate::ipc::update_core,
                crate::ipc::restart_sidecar,
                crate::ipc::fetch_latest_core_versions,
                crate::ipc::inspect_updater,
                crate::ipc::get_storage_item,
                crate::ipc::set_storage_item,
                crate::ipc::remove_storage_item,
                crate::ipc::get_all_storage_items,
                crate::ipc::get_hotkeys,
                crate::ipc::set_hotkeys,
                crate::ipc::clear_storage,
                crate::ipc::service::status_service,
                crate::ipc::service::install_service,
                crate::ipc::service::uninstall_service,
                crate::ipc::service::start_service,
                crate::ipc::service::stop_service,
                crate::ipc::service::restart_service,
                crate::ipc::save_window_size_state,
                crate::ipc::create_main_window,
                crate::ipc::copy_clash_env,
                crate::ipc::quit_application,
                crate::ipc::restart_application,
                crate::ipc::create_legacy_window,
                crate::ipc::report_window_ready,
                crate::ipc::get_app_startup_status,
                $($command_root $(::$command_path)*),*
            ])
            .events(collect_events![
                crate::client::event_sink::StateChangedEvent,
                crate::client::event_sink::CoreStatusChangedEvent,
                crate::client::event_sink::ConfigurationStatusSummaryChanged,
                crate::adapters::events::AppUpdateStateChanged,
                crate::core::storage::StorageValueChangedEvent,
                crate::core::storage::StorageResyncEvent,
                crate::core::clash::ClashConnectionsEvent,
                crate::core::clash::ws::ClashWsEvent,
                crate::core::clash::CoreLogsChangedEvent,
            ])
            // Export the actual shared RPC wire contracts, without adding native commands.
            .typ::<chimera_rpc_protocol::RpcDescribeResponse>()
            .typ::<chimera_config::application::ApplicationSettings>()
            .typ::<chimera_config::profile::ProfilesListing>()
            .typ::<chimera_config::application::ApplicationPreferencesPatch>()
            .typ::<chimera_config::clash::config::ClashSettings>()
            .typ::<chimera_config::clash::config::ClashSettingsPatch>()
            .typ::<chimera_config::clash::config::overrides::ClashOverridesSettingsPatch>()
            .typ::<chimera_core::clash::api::ClashApiSettings>()
            .typ::<chimera_runtime_values::observation::CoreStatusSummary>()
            .typ::<chimera_runtime_values::observation::ServiceStatusSummary>()
            .dangerously_cast_bigints_to_number()
    };
}

pub(crate) fn build_specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    #[cfg(feature = "agent")]
    let builder = build_builder![
        features::agent::commands::agent_get_manifest,
        features::agent::commands::agent_get_audit_history,
        features::agent::commands::agent_capture_diagnostic_history,
        features::agent::commands::agent_get_diagnostic_history,
        features::agent::commands::agent_execute_tool,
        features::agent::commands::agent_execute_readonly_tool,
        features::agent::commands::agent_probe_network,
        features::agent::commands::agent_resolve_intent,
        features::agent::commands::agent_get_network_snapshot,
        features::agent::commands::agent_propose_network_action,
        features::agent::commands::agent_execute_network_action,
        features::agent::commands::agent_cancel_network_action,
    ];
    #[cfg(not(feature = "agent"))]
    let builder = build_builder![];
    builder
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{build_specta_builder, normalize_typescript_bindings};

    const BINDINGS_PATH: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../frontend/interface/src/ipc/bindings.ts"
    );
    const PRETTIER_CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.prettierrc.cjs");

    fn export_bindings(path: &Path) {
        build_specta_builder()
            .export(
                specta_typescript::Typescript::default()
                    .header("/* oxlint-disable */\n// @ts-nocheck"),
                path,
            )
            .expect("failed to export TypeScript bindings");
    }

    fn format_bindings(path: &Path) {
        let formatter = if cfg!(target_os = "windows") {
            "pnpm.cmd"
        } else {
            "pnpm"
        };
        let status = std::process::Command::new(formatter)
            .args(["exec", "prettier", "--config", PRETTIER_CONFIG, "--write"])
            .arg(path)
            .status()
            .expect("failed to run Prettier");
        assert!(status.success(), "Prettier failed for generated bindings");
    }

    #[test]
    fn typescript_bindings_are_fresh() {
        let interface_directory = Path::new(BINDINGS_PATH)
            .parent()
            .expect("bindings path must have a parent");
        let directory = tempfile::Builder::new()
            .prefix(".specta-check-")
            .tempdir_in(interface_directory)
            .expect("failed to create bindings temp directory");
        let generated_path = directory.path().join("bindings.ts");
        export_bindings(&generated_path);
        format_bindings(&generated_path);
        normalize_typescript_bindings(&generated_path)
            .expect("failed to normalize generated TypeScript bindings");
        let generated = read_bindings_with_normalized_line_endings(generated_path);
        let checked_in = read_bindings_with_normalized_line_endings(BINDINGS_PATH);
        assert_eq!(
            checked_in, generated,
            "TypeScript bindings are stale; run the ignored update_typescript_bindings test"
        );
    }

    fn read_bindings_with_normalized_line_endings(path: impl AsRef<Path>) -> String {
        std::fs::read_to_string(path)
            .expect("failed to read TypeScript bindings")
            .replace("\r\n", "\n")
    }

    #[test]
    #[ignore = "writes frontend/interface/src/ipc/bindings.ts"]
    fn update_typescript_bindings() {
        let path = Path::new(BINDINGS_PATH);
        export_bindings(path);
        format_bindings(path);
        normalize_typescript_bindings(path)
            .expect("failed to normalize generated TypeScript bindings");
    }
}
