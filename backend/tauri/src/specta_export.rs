//! Single source of truth for runtime command registration and TypeScript bindings.

#[cfg(any(test, all(debug_assertions, not(feature = "e2e"))))]
use std::{io, path::Path};

use crate::unified_rpc;
use tauri_specta::{collect_commands, collect_events};

#[cfg(feature = "agent")]
use crate::features;

#[cfg(any(test, all(debug_assertions, not(feature = "e2e"))))]
pub(crate) const SPECTA_BINDINGS_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../frontend/interface/src/ipc/bindings.ts"
);

/// Generate and format alongside the destination. A failed export must leave
/// the last usable bindings intact, even when debug startup exits early.
#[cfg(any(test, all(debug_assertions, not(feature = "e2e"))))]
pub(crate) fn export_typescript_bindings(
    rpc_schema_builder: &tauri_specta::Builder<tauri::Wry>,
    path: &Path,
) -> anyhow::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("no interface directory"))?;
    let directory = tempfile::Builder::new()
        .prefix(".specta-export-")
        .tempdir_in(parent)?;
    let generated_path = directory.path().join("bindings.ts");
    rpc_schema_builder.export(
        specta_typescript::Typescript::default().header("/* oxlint-disable */\n// @ts-nocheck"),
        &generated_path,
    )?;
    format_bindings(&generated_path)?;
    match std::fs::read(path) {
        Ok(current) if current == std::fs::read(&generated_path)? => return Ok(()),
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    std::fs::rename(generated_path, path)?;
    Ok(())
}

#[cfg(any(test, all(debug_assertions, not(feature = "e2e"))))]
fn format_bindings(path: &Path) -> io::Result<()> {
    let prettier_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../node_modules/.bin")
        .join(if cfg!(target_os = "windows") {
            "prettier.cmd"
        } else {
            "prettier"
        });
    let mut prettier = if cfg!(target_os = "windows") {
        let mut command = std::process::Command::new("cmd");
        command.arg("/C").arg(prettier_path);
        command
    } else {
        std::process::Command::new(prettier_path)
    };
    let output = prettier.arg("--write").arg(path).output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "Prettier failed for generated bindings ({})",
            output.status
        )));
    }
    Ok(())
}

macro_rules! desktop_events {
    () => {
        collect_events![
            crate::desktop::section_windows::DetachedSectionsChangedEvent,
            crate::window::WindowMessageEvent,
            crate::ipc::system::os::SchemeRequestReceivedEvent,
            crate::client::event_sink::StateChangedEvent,
            crate::client::event_sink::CoreStatusChangedEvent,
            crate::adapters::events::ServiceStatusSummaryChangedEvent,
            crate::client::event_sink::ConfigurationStatusSummaryChanged,
            crate::adapters::events::AppUpdateStateChanged,
            crate::adapters::events::SyncStatusChanged,
            crate::adapters::events::ActivityChanged,
            crate::adapters::events::ActivitySummaryChanged,
            crate::core::storage::StorageValueChangedEvent,
            crate::core::storage::StorageResyncEvent,
            crate::core::clash::ClashConnectionsEvent,
            crate::core::clash::ws::ClashWsEvent,
            crate::core::clash::CoreLogsChangedEvent,
        ]
    };
}

pub(crate) fn build_transport_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(collect_commands![unified_rpc::native::call_rpc])
        .events(desktop_events!())
        .dangerously_cast_bigints_to_number()
}

#[cfg(any(test, all(debug_assertions, not(feature = "e2e"))))]
/// Collect only function schemas; shared declarations have no native wrappers.
macro_rules! schema_commands {
    ($($command:tt)*) => {
        // rc.25 exposes the constructor used by collect_commands! rather than
        // ref's CollectedCommands. Schema collection never handles an invoke.
        tauri_specta::internal::command::<tauri::Wry, _>(
            |_| false,
            specta::function::collect_functions![$($command)*],
        )
    };
}

macro_rules! compatibility_commands {
    ($($command:tt)*) => {{
        let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool =
            tauri::generate_handler![$($command)*];
        handler
    }};
}

// The single-file interface still contains both call_rpc and typed commands.
// Keep their export order while the latter migrate to the shared registry.
macro_rules! command_list {
    ($collect:ident, [$($transport:tt)*], [
        $( $create_editor_window:ident )::+,
        $( $create_main_window:ident )::+,
        $( $create_legacy_window:ident )::+,
        $( $quit_application:ident )::+,
        $( $report_window_ready:ident )::+,
        $( $restart_application:ident )::+,
        $( $save_window_size_state:ident )::+], $($command_root:ident $(:: $command_path:ident)*),* $(,)?) => {
        $collect![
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
            crate::ipc::sync::get_sync_status,
            crate::ipc::sync::get_sync_settings,
            crate::ipc::sync::get_sync_provider_kinds,
            crate::ipc::sync::list_sync_conflicts,
            crate::ipc::sync::list_sync_snapshots,
            crate::ipc::sync::list_sync_devices,
            crate::ipc::sync::configure_sync,
            crate::ipc::sync::test_sync_connection,
            crate::ipc::sync::enable_sync,
            crate::ipc::sync::disable_sync,
            crate::ipc::sync::sync_now,
            crate::ipc::sync::resolve_sync_conflicts,
            crate::ipc::sync::restore_sync_snapshot,
            crate::ipc::inspect_candidate_runtime,
            crate::ipc::inspect_candidate_node,
            crate::ipc::get_postprocessing_output,
            crate::ipc::system::os::flush_system_dns_cache,
            crate::ipc::probe_network,
            crate::ipc::probe_direct_egress,
            crate::ipc::get_ip_lookup_providers,
            crate::ipc::test_stun_server,
            crate::ipc::system::os::get_pending_deep_links,
            crate::ipc::system::os::claim_pending_deep_link,
            crate::ipc::probe_profile_url,
            crate::ipc::import_profile,
            crate::ipc::import_profile_with_mode,
            crate::ipc::system::os::view_profile,
            crate::ipc::system::os::open_profile,
            crate::ipc::system::os::compat::set_profile_file_opener,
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
            $( $create_editor_window )::+,
            crate::ipc::get_verge_config,
            crate::ipc::get_app_config,
            crate::ipc::get_remote_access_settings,
            $($transport)*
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
            crate::unified_rpc::compat::collect_logs,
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
            crate::ipc::traffic::connections::subscribe_clash_connection_details,
            crate::ipc::traffic::connections::unsubscribe_clash_connection_details,
            crate::ipc::system::update::get_app_update_state,
            crate::ipc::system::update::get_app_update_changelog,
            crate::ipc::get_release_channel,
            crate::ipc::system::update::check_app_update,
            crate::ipc::system::update::download_app_update,
            crate::ipc::system::update::cancel_app_update_download,
            crate::ipc::system::update::install_app_update,
            crate::ipc::system::update::discard_app_update_package,
            crate::ipc::set_release_channel,
            crate::ipc::is_portable,
            crate::ipc::is_appimage,
            crate::unified_rpc::compat::install_cli,
            crate::unified_rpc::compat::set_cli_user_path,
            crate::unified_rpc::compat::get_cli_integration,
            crate::unified_rpc::compat::install_agent_skill,
            crate::unified_rpc::compat::is_tray_icon_set,
            crate::unified_rpc::compat::is_widget_icon_set,
            crate::unified_rpc::compat::set_tray_icon_from_bytes,
            crate::unified_rpc::compat::set_widget_icon_from_bytes,
            crate::unified_rpc::compat::set_tray_icon,
            crate::unified_rpc::compat::set_widget_icon,
            crate::unified_rpc::compat::open_native_file_dialog,
            crate::ipc::system::os::open_that,
            crate::ipc::cleanup_processes,
            crate::ipc::get_server_port,

            crate::ipc::get_core_dir,
            crate::ipc::get_core_agent_skills,
            crate::ipc::get_core_agent_skills_summary,
            crate::ipc::get_service_install_prompt,
            crate::ipc::system::os::open_app_config_dir,
            crate::ipc::system::os::open_app_data_dir,
            crate::ipc::system::core::open_core_dir,
            crate::ipc::system::os::open_logs_dir,
            crate::ipc::system::core::get_core_version,
            crate::ipc::system::core::update_core,
 crate::ipc::system::core::set_core_variant,
crate::ipc::system::update::get_app_update_summary,
            crate::ipc::restart_sidecar,
            crate::ipc::stop_core,
            crate::ipc::fetch_latest_core_versions,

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
            $( $save_window_size_state )::+,
            $( $create_main_window )::+,
            crate::unified_rpc::compat::copy_clash_env,
            $( $quit_application )::+,
            $( $restart_application )::+,
            $( $create_legacy_window )::+,
            $( $report_window_ready )::+,
            crate::ipc::get_app_startup_status,
            $($command_root $(::$command_path)*),*
        ]
    };
}

macro_rules! desktop_commands {
    (schema_commands, [$($transport:tt)*]) => {
        desktop_commands!(@list schema_commands, [$($transport)*], [
            crate::ipc::system::window::create_editor_window,
            crate::ipc::system::window::create_main_window,
            crate::ipc::system::window::create_legacy_window,
            crate::ipc::system::window::quit_application,
            crate::ipc::system::window::report_window_ready,
            crate::ipc::system::window::restart_application,
            crate::ipc::system::window::save_window_size_state])
    };
    ($runtime:ident, []) => {
        desktop_commands!(@list $runtime, [], [
            crate::unified_rpc::compat::direct_create_editor_window,
            crate::unified_rpc::compat::direct_create_main_window,
            crate::unified_rpc::compat::direct_create_legacy_window,
            crate::unified_rpc::compat::direct_quit_application,
            crate::unified_rpc::compat::direct_report_window_ready,
            crate::unified_rpc::compat::direct_restart_application,
            crate::unified_rpc::compat::direct_save_window_size_state])
    };
    (@list $collect:ident, [$($transport:tt)*], $windows:tt) => {{
        #[cfg(feature = "agent")]
        let commands = command_list![$collect, [$($transport)*], $windows,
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
        let commands = command_list![$collect, [$($transport)*], $windows,];
        commands
    }};
}

#[cfg(any(test, all(debug_assertions, not(feature = "e2e"))))]
pub(crate) fn build_specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(desktop_commands!(
            schema_commands,
            [crate::unified_rpc::native::call_rpc,]
        ))
        .events(desktop_events!())
        // Export the actual shared RPC wire contracts, without adding native commands.
        .typ::<chimera_runtime_values::activity::ActivitySnapshot>()
        .typ::<chimera_runtime_values::activity::ActivitySummary>()
        .typ::<chimera_runtime_values::activity::ActionReceipt>()
        .typ::<chimera_runtime_values::activity::ActionRequest>()
        .typ::<chimera_runtime_values::activity::ActivityReceipt>()
        .typ::<chimera_runtime_values::activity::ClearReceipt>()
        .typ::<chimera_runtime_values::activity::ClearRequest>()
        .typ::<chimera_runtime_values::activity::NoticeVersion>()
        .typ::<chimera_runtime_values::activity::ReadThrough>()
        .typ::<chimera_runtime_values::activity::RestoreReceipt>()
        .typ::<chimera_runtime_values::activity::RestoreRequest>()
        .typ::<crate::ipc::system::os::NativeDialogKind>()
        .typ::<crate::ipc::system::os::NativeDialogButtons>()
        .typ::<crate::window::boot::WindowBoot>()
        .typ::<chimera_config::application::NavigationSection>()
        .typ::<chimera_core::client::core_catalog::CoreSlotSummary>()
        .typ::<chimera_core::client::core_catalog::CatalogSlot>()
        .typ::<chimera_updater::UpdaterSummary>()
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
}

/// Direct commands remain callable by the installed UIs and agent until
/// their last typed caller migrates. The transport owns call_rpc exclusively.
pub(crate) fn invoke_handler(
    transport: impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    let compatibility: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool =
        desktop_commands!(compatibility_commands, []);
    move |invoke| {
        if invoke.message.command() == "call_rpc" {
            return transport(invoke);
        }
        compatibility(invoke)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{SPECTA_BINDINGS_PATH, build_specta_builder, export_typescript_bindings};

    // Use the real output's parent. Prettier may silently skip a system
    // temp path that matches the Tauri package's tmp/ ignore rule.
    fn bindings_test_directory() -> tempfile::TempDir {
        let interface_directory = Path::new(SPECTA_BINDINGS_PATH)
            .parent()
            .expect("bindings path must have a parent");
        tempfile::Builder::new()
            .prefix(".specta-check-")
            .tempdir_in(interface_directory)
            .expect("failed to create bindings temp directory")
    }

    #[test]
    fn window_invocations_use_the_audited_bridge() {
        macro_rules! paths {
            ($($path:path),* $(,)?) => { [$(stringify!($path).replace(' ', "")),*] };
        }
        let commands = desktop_commands!(paths, []);
        for name in [
            "create_editor_window",
            "create_main_window",
            "create_legacy_window",
            "report_window_ready",
            "save_window_size_state",
            "quit_application",
            "restart_application",
        ] {
            assert!(commands.contains(&format!("crate::unified_rpc::compat::direct_{name}")));
            assert!(!commands.contains(&format!("crate::ipc::system::window::{name}")));
        }
    }

    #[test]
    fn transport_only_registers_call_rpc() {
        struct InspectTransport;

        impl tauri_specta::LanguageExt for InspectTransport {
            type Error = std::io::Error;

            fn export(
                self,
                cfg: &tauri_specta::BuilderConfiguration,
                _path: &Path,
            ) -> Result<(), Self::Error> {
                assert_eq!(cfg.commands.len(), 1);
                assert_eq!(cfg.commands[0].name(), "call_rpc");
                assert!(cfg.events.contains_key("scheme-request-received-event"));
                Ok(())
            }
        }

        super::build_transport_builder()
            .export(InspectTransport, "unused")
            .unwrap();
    }

    #[test]
    fn typescript_bindings_are_fresh() {
        let directory = bindings_test_directory();
        let generated_path = directory.path().join("bindings.ts");
        export_typescript_bindings(&build_specta_builder(), &generated_path)
            .expect("failed to generate TypeScript bindings");
        let generated = read_bindings_with_normalized_line_endings(generated_path);
        let checked_in = read_bindings_with_normalized_line_endings(SPECTA_BINDINGS_PATH);
        assert_eq!(
            checked_in, generated,
            "TypeScript bindings are stale; run the ignored update_typescript_bindings test"
        );
    }

    #[test]
    fn failed_formatting_keeps_the_previous_bindings_and_removes_the_staging_directory() {
        let directory = bindings_test_directory();
        let path = directory.path().join("bindings.ts");
        let original = b"export const lastGood = true;\n";
        std::fs::write(&path, original).unwrap();
        std::fs::write(directory.path().join(".prettierrc.json"), b"{invalid").unwrap();

        let error = export_typescript_bindings(&build_specta_builder(), &path).unwrap_err();

        assert!(error.to_string().contains("Prettier failed"), "{error:#}");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 2);
    }

    fn read_bindings_with_normalized_line_endings(path: impl AsRef<Path>) -> String {
        std::fs::read_to_string(path)
            .expect("failed to read TypeScript bindings")
            .replace("\r\n", "\n")
    }

    #[test]
    #[ignore = "writes frontend/interface/src/ipc/bindings.ts"]
    fn update_typescript_bindings() {
        let path = Path::new(SPECTA_BINDINGS_PATH);
        export_typescript_bindings(&build_specta_builder(), path)
            .expect("failed to update TypeScript bindings");
    }
}
