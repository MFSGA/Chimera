/** Browser pages are limited to migrated shared RPC surfaces. No native route is a fallback. */
export const browserPages = [
  {
    path: '/main/dashboard',
    commands: [
      'get_core_status_summary',
      'get_traffic_summary',
      'get_configuration_status_summary',
      'get_clash_ws_snapshot',
    ],
  },
  {
    path: '/main/connections',
    commands: ['get_clash_ws_snapshot', 'query_traffic_closed_connections'],
  },
  { path: '/main/topology', commands: ['query_traffic_report'] },
  { path: '/main/proxies', commands: ['get_proxies'] },
  { path: '/main/profiles', commands: ['get_profiles_listing'] },
  { path: '/main/rules', commands: ['clash_api_get_rules'] },
  {
    path: '/main/providers',
    commands: [
      'clash_api_get_providers_proxies',
      'clash_api_get_providers_rules',
    ],
  },

  {
    path: '/main/settings',
    commands: [
      'clash_api_query_dns',
      'clash_api_flush_dns_cache',
      'get_app_settings',
      'get_http_server_status',
      'get_clash_settings',
      'clash_api_get_settings',
    ],
  },
  {
    path: '/main/logs',
    commands: [
      'get_core_log_status_summary',
      'query_core_logs_summary',
      'query_logs_summary',
      'query_logs',
    ],
  },
] as const;
export type BrowserPath = (typeof browserPages)[number]['path'];
export function visibleBrowserPages(canCall: (name: string) => boolean) {
  return browserPages.filter((page) => page.commands.some(canCall));
}
export function canOpenBrowserPage(
  path: string,
  canCall: (name: string) => boolean,
) {
  return visibleBrowserPages(canCall).some((page) => page.path === path);
}
