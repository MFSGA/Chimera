import type {
  AccessTokenSummary,
  ActionReceipt_Serialize,
  ActionRequest_Deserialize,
  ActivityReceipt,
  ActivitySnapshot_Serialize,
  ActivitySummary,
  ApplicationPreferencesPatch_Deserialize,
  ApplicationSettings_Serialize,
  BrowserSessionSummary,
  ClashApiSettings,
  ClashCore_Deserialize,
  ClashOverridesSettingsPatch_Deserialize,
  ClashSettings_Serialize,
  ClashSettingsPatch_Deserialize,
  ClashVersion,
  ClashWsKind,
  ClashWsRecording,
  ClashWsSnapshot,
  ClearReceipt,
  ClearRequest,
  ClosedCursor,
  ClosedPage,
  CommitReceipt,
  ConfigFeatures,
  ConfigurationStatusSummary,
  CoreAgentSkillSummary,
  CoreLogCursor,
  CoreLogPage,
  CoreLogPageSummary,
  CoreLogQuery,
  CoreLogRecord,
  CoreLogStatus,
  CoreLogStatusSummary,
  CoreLogSummaryQuery,
  CoreStatusSummary,
  CreatedRemoteAccessToken,
  CreateRemoteAccessTokenRequest,
  DegradationPhase,
  Dimension,
  DnsResponse,
  FolderId,
  FrontendEventBatch,
  HttpServerStatus,
  LocalNetwork,
  LocalSocketStatus,
  LogFileInfo,
  LogPage,
  LogPageSummary,
  LogSession,
  LogSource,
  Metric,
  Mode,
  NoticeVersion,
  OpenLogs,
  ProfileId,
  ProfileMetadataPatch_Deserialize,
  ProfilesListing_Serialize,
  ProfileSyncSummary,
  ProvidersRulesRes,
  Proxies_Serialize,
  ProxyProviderSummary_Serialize,
  QueryLogs,
  QueryLogSummary,
  ReadThrough,
  RemoteAccessCertificates,
  RemoteAccessConfig,
  RemoteAccessMutationResult,
  RemoteProfileOptionsPatch_Deserialize,
  ReportRequest,
  RestoreReceipt,
  RestoreRequest,
  RpcDescribeResponse,
  RuleProviderContentPage,
  RuleProviderContentQuery,
  RulesRes,
  RunCursorDto,
  ServiceStatusSummary,
  StorageItem,
  StorageRevision,
  SyncRunPageSummary,
  TrafficFilter,
  TrafficQuery,
  TrafficRange,
  TrafficReport,
  TrafficSummary,
  TransformKind,
  UsageCursor,
  UsageGroup,
  UsagePage,
} from '../bindings';
import type { RpcTransport } from './transport';

export const RPC_PROTOCOL_VERSION = 2;

/** The common commit envelope shared by the public and full mutation responses.
 * The reason union differs by authorization; consumers must not assume private diagnostic text.
 */
export type SharedMutationOutcome<T> = {
  value: T;
  commits: CommitReceipt[];
  notifications_pending: boolean;
} & (
  | { status: 'committed' }
  | {
      status: 'committed_degraded';
      degradations: Array<{
        phase: DegradationPhase;
        reason: unknown;
        retryable: boolean;
        message?: string;
      }>;
    }
);

export type SharedUnitMutationOutcome = SharedMutationOutcome<null>;

/** Only linked shared RPC commands belong here. Native-only legacy wrappers stay separate. */
export function createRpcClient(transport: RpcTransport) {
  const invoke = transport.commands.invoke;
  // Session owners are scoped to this RPC transport/client nonce. No global cache
  // should keep raw log text or sessions after browser revocation or logout.
  const logSessions = new Map<string, LogSource>();
  const closeLogSession = async (source: LogSource, session: string) => {
    logSessions.delete(session);
    await invoke<null>('close_log_session', { source, session });
  };
  const clearTrackedLogSessions = async () => {
    const entries = Array.from(logSessions, ([session, source]) => ({
      source,
      session,
    }));
    logSessions.clear();
    await Promise.allSettled(
      entries.map(({ source, session }) =>
        invoke<null>('close_log_session', { source, session }),
      ),
    );
  };
  return {
    getActivity: () => invoke<ActivitySnapshot_Serialize>('get_activity'),
    getActivitySummary: () => invoke<ActivitySummary>('get_activity_summary'),
    markActivityRead: (request: ReadThrough) =>
      invoke<ActivityReceipt>('mark_activity_read', { request }),
    dismissNotice: (request: NoticeVersion) =>
      invoke<ActivityReceipt>('dismiss_notice', { request }),
    clearActivityHistory: (request: ClearRequest) =>
      invoke<ClearReceipt>('clear_activity_history', { request }),
    restoreActivityHistory: (request: RestoreRequest) =>
      invoke<RestoreReceipt>('restore_activity_history', { request }),
    retryTask: (request: ActionRequest_Deserialize) =>
      invoke<ActionReceipt_Serialize>('retry_task', { request }),
    cancelTask: (request: ActionRequest_Deserialize) =>
      invoke<ActionReceipt_Serialize>('cancel_task', { request }),
    async rpcDescribe() {
      const snapshot = await invoke<RpcDescribeResponse>('rpc_describe');
      if (
        !snapshot ||
        snapshot.protocol !== RPC_PROTOCOL_VERSION ||
        !Array.isArray(snapshot.commands) ||
        !snapshot.principal ||
        !snapshot.permissions
      ) {
        throw new Error('Incompatible RPC discovery response');
      }
      return snapshot;
    },
    getAppSettings: () =>
      invoke<ApplicationSettings_Serialize>('get_app_settings'),
    // Remote callers only need availability, never a path on the host.
    getCoreAgentSkillsSummary: (coreType: ClashCore_Deserialize) =>
      invoke<CoreAgentSkillSummary[]>('get_core_agent_skills_summary', {
        coreType,
      }),
    getCoreStatusSummary: () =>
      invoke<CoreStatusSummary>('get_core_status_summary'),
    getServiceStatusSummary: () =>
      invoke<ServiceStatusSummary>('get_service_status_summary'),
    getCoreLogStatusSummary: () =>
      invoke<CoreLogStatusSummary>('get_core_log_status_summary'),
    queryCoreLogsSummary: (query: CoreLogSummaryQuery) =>
      invoke<CoreLogPageSummary>('query_core_logs_summary', { query }),
    getConfigFeatures: () => invoke<ConfigFeatures>('get_config_features'),
    clashApiGetVersion: () => invoke<ClashVersion>('clash_api_get_version'),
    getHttpServerStatus: () =>
      invoke<HttpServerStatus>('get_http_server_status'),
    getLocalSocketStatus: () =>
      invoke<LocalSocketStatus>('get_local_socket_status'),
    listLocalNetworks: () => invoke<LocalNetwork[]>('list_local_networks'),
    getRemoteAccessCertificate: () =>
      invoke<RemoteAccessCertificates | null>('get_remote_access_certificate'),
    listRemoteAccessTokens: () =>
      invoke<AccessTokenSummary[]>('list_remote_access_tokens'),
    listRemoteBrowserSessions: () =>
      invoke<BrowserSessionSummary[]>('list_remote_browser_sessions'),
    setRemoteAccess: (config: RemoteAccessConfig) =>
      invoke<RemoteAccessMutationResult>('set_remote_access', { config }),
    resetRemoteAccessTls: () =>
      invoke<RemoteAccessMutationResult>('reset_remote_access_tls'),
    createRemoteAccessToken: (request: CreateRemoteAccessTokenRequest) =>
      invoke<CreatedRemoteAccessToken>('create_remote_access_token', {
        request,
      }),
    revokeRemoteAccessToken: (id: string) =>
      invoke<null>('revoke_remote_access_token', { id }),
    revokeRemoteBrowserSession: (id: string) =>
      invoke<null>('revoke_remote_browser_session', { id }),
    createHttpLaunchUrl: () => invoke<string | null>('create_http_launch_url'),
    retryConfigurationRuntime: () =>
      invoke<null>('retry_configuration_runtime'),
    getClashWsSnapshot: () => invoke<ClashWsSnapshot>('get_clash_ws_snapshot'),
    clearClashWsHistory: (kind: ClashWsKind) =>
      invoke<null>('clear_clash_ws_history', { kind }),
    setClashWsRecording: (kind: ClashWsKind, enabled: boolean) =>
      invoke<ClashWsRecording>('set_clash_ws_recording', { kind, enabled }),
    clashApiDeleteConnections: (id: string | null) =>
      invoke<null>('clash_api_delete_connections', { id }),
    getTrafficSummary: () => invoke<TrafficSummary>('get_traffic_summary'),
    queryTrafficReport: (request: ReportRequest) =>
      invoke<TrafficReport>('query_traffic_report', { request }),
    queryTrafficActiveConnectionIds: (filters: TrafficFilter[]) =>
      invoke<string[]>('query_traffic_active_connection_ids', { filters }),
    queryTrafficClosedConnections: (
      range: TrafficRange,
      filters: TrafficFilter[],
      before: ClosedCursor | null,
      limit: number,
    ) =>
      invoke<ClosedPage>('query_traffic_closed_connections', {
        range,
        filters,
        before,
        limit,
      }),
    queryTrafficUsage: (
      query: TrafficQuery,
      groupBy: Dimension,
      metric: Metric,
      after: UsageCursor | null,
      limit: number,
    ) =>
      invoke<UsagePage>('query_traffic_usage', {
        query,
        group_by: groupBy,
        metric,
        after,
        limit,
      }),
    queryTrafficUsageByKeys: (
      query: TrafficQuery,
      groupBy: Dimension,
      keys: string[],
    ) =>
      invoke<UsageGroup[]>('query_traffic_usage_by_keys', {
        query,
        group_by: groupBy,
        keys,
      }),
    getConfigurationStatusSummary: () =>
      invoke<ConfigurationStatusSummary>('get_configuration_status_summary'),
    getProxies: () => invoke<Proxies_Serialize>('get_proxies'),
    mutateProxies: () => invoke<Proxies_Serialize>('mutate_proxies'),
    selectProxy: (group: string, name: string) =>
      invoke<SharedUnitMutationOutcome>('select_proxy', { group, name }),
    clearProxyFixed: (group: string) =>
      invoke<SharedUnitMutationOutcome>('clear_proxy_fixed', { group }),
    getProxyGroupIcons: () =>
      invoke<Record<string, string>>('get_proxy_group_icons'),
    setProxyMode: (mode: Mode) =>
      invoke<SharedUnitMutationOutcome>('set_proxy_mode', { mode }),
    getStorageItem: (key: string) =>
      invoke<StorageItem<string>>('get_storage_item', { key }),
    setStorageItem: (key: string, value: string) =>
      invoke<StorageRevision>('set_storage_item', { key, value }),
    removeStorageItem: (key: string) =>
      invoke<StorageRevision>('remove_storage_item', { key }),
    getClashSettings: () =>
      invoke<ClashSettings_Serialize>('get_clash_settings'),
    clashApiGetSettings: () =>
      invoke<ClashApiSettings>('clash_api_get_settings'),
    patchAppPreferences: (patch: ApplicationPreferencesPatch_Deserialize) =>
      invoke<SharedUnitMutationOutcome>('patch_app_config', { patch }),
    patchClashSettings: (patch: ClashSettingsPatch_Deserialize) =>
      invoke<SharedUnitMutationOutcome>('patch_clash_config', { patch }),
    patchRuntimeOverrides: (patch: ClashOverridesSettingsPatch_Deserialize) =>
      invoke<SharedUnitMutationOutcome>('patch_runtime_overrides', { patch }),
    clashApiGetRules: () => invoke<RulesRes>('clash_api_get_rules'),
    clashApiGetProvidersRules: () =>
      invoke<ProvidersRulesRes>('clash_api_get_providers_rules'),
    clashApiGetRuleProviderContent: (query: RuleProviderContentQuery) =>
      invoke<RuleProviderContentPage>('clash_api_get_rule_provider_content', {
        query,
      }),
    clashApiGetProvidersProxies: () =>
      invoke<Record<string, ProxyProviderSummary_Serialize>>(
        'clash_api_get_providers_proxies',
      ),
    clashApiHealthcheckProxyProvider: (name: string) =>
      invoke<null>('clash_api_healthcheck_proxy_provider', { name }),
    getProfilesListing: () =>
      invoke<ProfilesListing_Serialize>('get_profiles_listing'),
    activateProfile: (uid: ProfileId | null) =>
      invoke<SharedUnitMutationOutcome>('activate_profile', { uid }),
    updateProfile: (
      uid: ProfileId,
      option: RemoteProfileOptionsPatch_Deserialize | null = null,
    ) => invoke<SharedUnitMutationOutcome>('update_profile', { uid, option }),
    importProfile: (
      url: string,
      name: string | null = null,
      option: RemoteProfileOptionsPatch_Deserialize | null = null,
      transform: TransformKind | null = null,
      folder: FolderId | null = null,
    ) =>
      invoke<SharedMutationOutcome<ProfileId>>('import_profile', {
        url,
        name,
        option,
        transform,
        folder,
      }),
    deleteProfile: (uid: ProfileId) =>
      invoke<SharedUnitMutationOutcome>('delete_profile', { uid }),
    patchProfileMetadata: (
      uid: ProfileId,
      patch: ProfileMetadataPatch_Deserialize,
    ) =>
      invoke<SharedUnitMutationOutcome>('patch_profile_metadata', {
        uid,
        patch,
      }),
    readProfileFile: (uid: ProfileId) =>
      invoke<string>('read_profile_file', { uid }),
    saveProfileFile: (uid: ProfileId, fileData: string) =>
      invoke<SharedUnitMutationOutcome>('save_profile_file', {
        uid,
        file_data: fileData,
      }),
    getProfileSyncStatusSummary: (uid: ProfileId) =>
      invoke<ProfileSyncSummary>('get_profile_sync_status_summary', { uid }),
    getProfileSyncRunsSummary: (uid: ProfileId, after: RunCursorDto | null) =>
      invoke<SyncRunPageSummary>('get_profile_sync_runs_summary', {
        uid,
        after,
      }),
    listLogFiles: (source: LogSource) =>
      invoke<LogFileInfo[]>('list_log_files', { source }),
    openLogSession: async (source: LogSource, request: OpenLogs) => {
      const result = await invoke<LogSession>('open_log_session', {
        source,
        request,
      });
      logSessions.set(result.id, source);
      return result;
    },
    queryLogsSummary: (source: LogSource, request: QueryLogSummary) =>
      invoke<LogPageSummary>('query_logs_summary', { source, request }),
    queryLogs: (source: LogSource, request: QueryLogs) =>
      invoke<LogPage>('query_logs', { source, request }),
    closeLogSession,
    clearTrackedLogSessions,
    /** Stop retention immediately when the caller's credentials are no longer valid. */
    discardTrackedLogSessions: () => {
      logSessions.clear();
    },
    reportFrontendEvents: (batch: FrontendEventBatch) =>
      invoke<void>('report_frontend_events', { batch }),
    getCoreLogStatus: () => invoke<CoreLogStatus>('get_core_log_status'),
    queryCoreLogs: (query: CoreLogQuery) =>
      invoke<CoreLogPage>('query_core_logs', { query }),
    getCoreLog: (cursor: CoreLogCursor) =>
      invoke<CoreLogRecord>('get_core_log', { cursor }),
    clearCoreLogs: () => invoke<null>('clear_core_logs'),
    clashApiQueryDns: (name: string, recordType: string) =>
      invoke<DnsResponse>('clash_api_query_dns', { name, recordType }),
    clashApiFlushDnsCache: () => invoke<null>('clash_api_flush_dns_cache'),
    events: transport.events,
    icons: transport.icons,
  };
}

export type RpcClient = ReturnType<typeof createRpcClient>;
