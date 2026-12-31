//! Linked shared command declarations backed by the existing Core owners.
pub mod archive;
pub mod logs;
pub mod meta;
pub mod profile;
pub mod proxy;
pub mod remote;
pub mod settings;
pub mod system;
pub mod traffic;

#[cfg(test)]
mod schema_tests {
    use crate::commands;

    #[test]
    fn shared_command_schemas_match_the_registry() {
        let functions = specta::function::collect_functions![
            commands::logs::app::close_log_session,
            commands::logs::app::list_log_files,
            commands::logs::app::open_log_session,
            commands::logs::app::query_logs,
            commands::logs::app::query_logs_summary,
            commands::logs::app::report_frontend_events,
            commands::logs::core::clear_core_logs,
            commands::logs::core::get_core_log,
            commands::logs::core::get_core_log_status,
            commands::logs::core::get_core_log_status_summary,
            commands::logs::core::query_core_logs,
            commands::logs::core::query_core_logs_summary,
            commands::profile::runtime::get_runtime_config,
            commands::settings::clash::patch_runtime_overrides,
            commands::system::activity::get_activity,
            commands::system::activity::get_activity_summary,
            commands::system::activity::mark_activity_read,
            commands::system::activity::dismiss_notice,
            commands::system::activity::clear_activity_history,
            commands::system::activity::restore_activity_history,
            commands::system::activity::cancel_task,
            commands::system::activity::retry_task,
            commands::system::activity::set_activity_notifications,
            commands::system::icons::is_tray_icon_set,
            commands::system::icons::is_widget_icon_set,
            commands::system::icons::set_tray_icon_from_bytes,
            commands::system::icons::set_widget_icon_from_bytes,
            commands::system::proxy::patch_clash_system_config,
            commands::system::proxy::patch_runtime_access,
            commands::system::proxy::patch_system_settings,
            commands::meta::rpc_describe,
            commands::meta::get_usage_notice_required,
            commands::settings::first_run::get_first_run_status,
            commands::profile::content::save_profile_file,
            commands::profile::content::read_profile_file,
            commands::profile::layout::create_profile_folder,
            commands::profile::layout::create_proxy_group_folder,
            commands::profile::layout::set_profile_layout,
            commands::profile::layout::set_proxy_group_layout,
            commands::profile::providers::clash_api_update_providers_rules,
            commands::profile::providers::update_proxy_provider,
            commands::profile::runtime::get_postprocessing_output,
            commands::profile::runtime::get_runtime_exists,
            commands::profile::runtime::get_runtime_yaml,
            commands::profile::runtime::inspect_applied_runtime,
            commands::profile::runtime::inspect_runtime,
            commands::profile::runtime::inspect_runtime_node,
            commands::profile::runtime::inspect_candidate_runtime,
            commands::profile::runtime::inspect_candidate_node,
            commands::profile::store::activate_profile,
            commands::profile::store::create_profile,
            commands::profile::store::delete_profile,
            commands::profile::store::enhance_profiles,
            commands::profile::store::get_profiles_listing,
            commands::profile::store::import_profile,
            commands::profile::store::patch_profile_metadata,
            commands::profile::store::patch_remote_profile_options,
            commands::profile::store::reorder_profile,
            commands::profile::store::reorder_profiles_by_list,
            commands::profile::store::replace_profile_definition,
            commands::profile::store::set_global_transforms,
            commands::profile::store::set_profile_valid_fields,
            commands::profile::store::update_profile,
            commands::profile::store::get_profiles,
            commands::profile::sync::get_profile_sync_logs,
            commands::profile::sync::get_profile_sync_runs,
            commands::profile::sync::get_profile_sync_runs_summary,
            commands::profile::sync::get_profile_sync_status,
            commands::profile::sync::get_profile_sync_status_summary,
            commands::proxy::connections::clash_api_delete_connections,
            commands::proxy::delay::clash_api_get_group_delay,
            commands::proxy::dns::clash_api_query_dns,
            commands::proxy::dns::clash_api_flush_fake_ip_cache,
            commands::proxy::dns::clash_api_flush_dns_cache,
            commands::proxy::groups::get_proxies,
            commands::proxy::groups::mutate_proxies,
            commands::proxy::groups::select_proxy,
            commands::proxy::groups::clear_proxy_fixed,
            commands::proxy::groups::get_proxy_group_icons,
            commands::proxy::mode::set_proxy_mode,
            commands::proxy::providers::clash_api_get_providers_proxies,
            commands::proxy::providers::clash_api_healthcheck_proxy_provider,
            commands::proxy::rules::clash_api_get_providers_rules,
            commands::proxy::rules::clash_api_get_rule_provider_content,
            commands::proxy::rules::clash_api_get_rules,
            commands::remote::sessions::list_remote_browser_sessions,
            commands::remote::sessions::revoke_remote_browser_session,
            commands::remote::sessions::create_http_launch_url,
            commands::remote::settings::set_remote_access,
            commands::remote::settings::reset_remote_access_tls,
            commands::remote::settings::get_remote_access_certificate,
            commands::remote::settings::get_local_socket_status,
            commands::remote::settings::list_local_networks,
            commands::remote::tokens::list_remote_access_tokens,
            commands::remote::tokens::create_remote_access_token,
            commands::remote::tokens::revoke_remote_access_token,
            commands::settings::app::get_app_config,
            commands::settings::app::get_app_settings,
            commands::settings::app::patch_app_config,
            commands::settings::clash::clash_api_get_settings,
            commands::settings::clash::clash_api_get_configs,
            commands::settings::clash::get_clash_config,
            commands::settings::clash::get_clash_info,
            commands::settings::clash::get_clash_settings,
            commands::settings::clash::patch_clash_config,
            commands::settings::network::probe_direct_egress,
            commands::settings::storage::clear_storage,
            commands::settings::storage::get_all_storage_items,
            commands::settings::storage::get_storage_item,
            commands::settings::storage::remove_storage_item,
            commands::settings::storage::set_storage_item,
            commands::settings::sync::get_sync_status,
            commands::settings::sync::get_sync_settings,
            commands::settings::sync::get_sync_provider_kinds,
            commands::settings::sync::list_sync_conflicts,
            commands::settings::sync::list_sync_snapshots,
            commands::settings::sync::list_sync_devices,
            commands::settings::sync::configure_sync,
            commands::settings::sync::test_sync_connection,
            commands::settings::sync::enable_sync,
            commands::settings::sync::disable_sync,
            commands::settings::sync::sync_now,
            commands::settings::sync::resolve_sync_conflicts,
            commands::settings::sync::restore_sync_snapshot,
            commands::system::core::get_config_features,
            commands::system::core::get_core_status_summary,
            commands::system::core::clash_api_get_version,
            commands::system::core::list_core_slots,
            commands::system::core::refresh_core_catalog,
            commands::system::core::inspect_core_catalog,
            commands::system::core::inspect_core_catalog_summary,
            commands::system::core::inspect_updater,
            commands::system::core::inspect_updater_summary,
            commands::system::core::list_core_slots_summary,
            commands::system::core::get_core_status,
            commands::system::core::get_core_agent_skills,
            commands::system::core::get_core_agent_skills_summary,
            commands::system::core::get_core_dir,
            commands::system::core::restart_sidecar,
            commands::system::core::stop_core,
            commands::system::hotkeys::get_hotkey_functions,
            commands::system::hotkeys::get_hotkeys,
            commands::system::network::apply_network_automation,
            commands::system::network::get_network_automation_status,
            commands::system::network::request_wifi_name_access,
            commands::system::network::get_ip_lookup_providers,
            commands::system::os::is_appimage,
            commands::system::service::get_service_status_summary,
            commands::system::service::status_service,
            commands::system::service::get_service_install_prompt,
            commands::system::status::retry_configuration_runtime,
            commands::system::status::get_http_server_status,
            commands::system::status::get_configuration_status_summary,
            commands::traffic::connections::clear_clash_ws_history,
            commands::traffic::connections::get_clash_ws_snapshot,
            commands::traffic::connections::query_traffic_active_connection_ids,
            commands::traffic::connections::query_traffic_closed_connections,
            commands::traffic::connections::set_clash_ws_recording,
            commands::traffic::usage::get_traffic_summary,
            commands::traffic::usage::query_traffic_report,
            commands::traffic::usage::query_traffic_usage,
            commands::traffic::usage::query_traffic_usage_by_keys
        ](&mut specta::Types::default());
        let linked: std::collections::HashSet<_> = inventory::iter::<crate::registry::CommandEntry>
            .into_iter()
            .filter(|entry| entry.transport_neutral)
            .map(|entry| entry.name)
            .collect();
        let mut seen = std::collections::HashSet::new();
        for function in &functions {
            assert!(linked.contains(function.name()), "{}", function.name());
            assert!(seen.insert(function.name()));
            assert!(function.args().iter().all(|(name, _)| !matches!(
                name.as_ref(),
                "client" | "window" | "caller" | "context"
            )));
        }
        assert_eq!(seen, linked);
        let dns = functions
            .iter()
            .find(|f| f.name() == "clash_api_query_dns")
            .unwrap();
        assert_eq!(
            dns.args()
                .iter()
                .map(|(name, _)| name.as_ref())
                .collect::<Vec<_>>(),
            ["name", "record_type"]
        );
        assert!(dns.result().is_some());
    }
}
