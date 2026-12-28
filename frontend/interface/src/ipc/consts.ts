/**
 * Chimera backend event name, use tauri event api to listen this event
 */
export const CHIMERA_BACKEND_EVENT_NAME = 'state-changed-event';

/** Profile query key shared by Profile reads and mutation events. */
export const PROFILES_QUERY_KEY = 'getProfiles';

/**
 * Is appimage query key, used by useIsAppImage hook
 */
export const IS_APPIMAGE_QUERY_KEY = 'is-appimage';

/**
 * CHIMERA setting query key, used by useSettings hook
 */
export const CHIMERA_SETTING_QUERY_KEY = 'settings';

/**
 * Emitted after the backend commits a Verge setting patch so every WebView can refresh.
 */
export const CHIMERA_SETTING_UPDATED_EVENT = 'verge-config-updated';

/**
 * Nyanpasu system proxy query key, used by useSystemProxy hook
 */
export const CHIMERA_SYSTEM_PROXY_QUERY_KEY = 'system-proxy';

/**
 * Clash connections query key, used by clash ws provider to mutate connections via clash connections ws api
 */
export const CLASH_CONNECTIONS_QUERY_KEY = 'clash-connections';

/**
 * Clash info query key, used by useClashInfo hook
 */
export const CLASH_INFO_QUERY_KEY = 'clash-info';

/**
 * Clash config query key, used by useClashConfig hook
 */
export const CLASH_CONFIG_QUERY_KEY = 'clash-config';

/** Persistent typed Clash settings (`ClashConfig`), separate from live `/configs`. */
export const CLASH_SETTINGS_QUERY_KEY = 'clash-settings';

/** Current Service transparent proxy capture status. */
export const TRANSPARENT_PROXY_STATUS_QUERY_KEY = 'transparent-proxy-status';

/**
 * Applied runtime transform diagnostics query key.
 */
export const RUNTIME_TRANSFORM_DIAGNOSTICS_QUERY_KEY =
  'runtime-transform-diagnostics';

/**
 * Clash proxies query key, used by useClashProxies hook
 */
export const CLASH_PROXIES_QUERY_KEY = 'clash-proxies';

/** Normalized proxy graph: distinct from the legacy embedded-node response. */
export const NATIVE_PROXIES_QUERY_KEY = 'getNativeProxies';

/**
 * Clash rules query key, used by useClashRules hook
 */
export const CLASH_RULES_QUERY_KEY = 'clash-rules';

/**
 * Clash proxies provider query key, used by useClashProxiesProvider hook
 */
export const CLASH_PROXIES_PROVIDER_QUERY_KEY = 'clash-proxies-provider';

/**
 * Clash rules provider query key, used by useClashRulesProvider hook
 */
export const RULE_PROVIDER_CONTENT_QUERY_KEY = [
  'rpc',
  'clashApiGetRuleProviderContent',
] as const;
export const CLASH_RULES_PROVIDER_QUERY_KEY = 'clash-rules-provider';

/**
 * Clash core query key, used by useClashCores hook
 */
export const CLASH_CORE_QUERY_KEY = 'clash-core';

/**
 * Clash core runtime status query key.
 */
export const CLASH_CORE_STATUS_QUERY_KEY = 'clash-core-status';

/** Ref CoreActor host/generation/status projection query. */
export const CORE_ACTOR_STATUS_QUERY_KEY = 'getCoreActorStatus';

/**
 * Local HTTP server port query key.
 */
export const SERVER_PORT_QUERY_KEY = 'server-port';

/**
 * Core directory query key.
 */
export const CORE_DIR_QUERY_KEY = 'core-dir';

/**
 * Manual service installation prompt query key.
 */
export const SERVICE_PROMPT_QUERY_KEY = 'service-prompt';

/**
 * Clash version query key, used to fetch clash version from query
 */
export const CLASH_VERSION_QUERY_KEY = 'clash-version';

/**
 * Clash log query key, used by clash ws provider to mutate logs via clash logs ws api
 */
export const CLASH_LOGS_QUERY_KEY = 'clash-logs';

/**
 * Clash traffic query key, used by clash ws provider to mutate memory via clash traffic ws api
 */
export const CLASH_TRAAFFIC_QUERY_KEY = 'clash-traffic';

/**
 * Clash memory query key, used by clash ws provider to mutate memory via clash memory ws api
 */
export const CLASH_MEMORY_QUERY_KEY = 'clash-memory';

/**
 * Maximum connections history length, used by clash ws provider to limit connections history length
 */
export const MAX_CONNECTIONS_HISTORY = 32;

/**
 * Maximum memory history length, used by clash ws provider to limit memory history length
 */
export const MAX_MEMORY_HISTORY = 32;

/**
 * Maximum traffic history length, used by clash ws provider to limit traffic history length
 */
export const MAX_TRAFFIC_HISTORY = 32;

/**
 * Maximum logs history length, used by clash ws provider to limit logs history length
 */
export const MAX_LOGS_HISTORY = 1024;
