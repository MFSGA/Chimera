import { mutationOptions, queryOptions } from '@tanstack/react-query';
import { RULE_PROVIDER_CONTENT_QUERY_KEY } from './consts';
import type { RpcClient } from './rpc-transport/client';

/** Ref-style per-client bindings; isolated from legacy native result and query-key semantics. */
export function createQueryBindings(rpc: RpcClient) {
  const commands = rpc;
  const queryKeys = {
    clashApiGetRuleProviderContent: () => RULE_PROVIDER_CONTENT_QUERY_KEY,
  };
  const queries = {
    getProfilesListing: () =>
      queryOptions({
        queryKey: ['rpc', 'getProfilesListing'],
        queryFn: commands.getProfilesListing,
      }),
    readProfileFile: (uid: string) =>
      queryOptions({
        queryKey: ['rpc', 'readProfileFile', uid],
        queryFn: () => commands.readProfileFile(uid),
        gcTime: 0,
        staleTime: Infinity,
        retry: false,
        refetchOnWindowFocus: false,
        refetchOnReconnect: false,
      }),
    getProfileSyncStatusSummary: (uid: string) =>
      queryOptions({
        queryKey: ['rpc', 'getProfileSyncStatusSummary', uid],
        queryFn: () => commands.getProfileSyncStatusSummary(uid),
      }),
    getProfileSyncRunsSummary: (
      ...args: Parameters<typeof commands.getProfileSyncRunsSummary>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getProfileSyncRunsSummary', ...args],
        queryFn: () => commands.getProfileSyncRunsSummary(...args),
      }),

    clashApiGetRules: () =>
      queryOptions({
        queryKey: ['rpc', 'clashApiGetRules'],
        queryFn: commands.clashApiGetRules,
      }),
    clashApiGetProvidersRules: () =>
      queryOptions({
        queryKey: ['rpc', 'clashApiGetProvidersRules'],
        queryFn: commands.clashApiGetProvidersRules,
      }),
    clashApiGetRuleProviderContent: (
      query: Parameters<typeof commands.clashApiGetRuleProviderContent>[0],
    ) =>
      queryOptions({
        queryKey: [...queryKeys.clashApiGetRuleProviderContent(), query],
        queryFn: () => commands.clashApiGetRuleProviderContent(query),
      }),
    clashApiGetProvidersProxies: () =>
      queryOptions({
        queryKey: ['rpc', 'clashApiGetProvidersProxies'],
        queryFn: commands.clashApiGetProvidersProxies,
      }),

    getProxies: (...args: Parameters<typeof commands.getProxies>) =>
      queryOptions({
        queryKey: ['rpc', 'getProxies', ...args],
        queryFn: () => commands.getProxies(...args),
      }),
    getProxyGroupIcons: (
      ...args: Parameters<typeof commands.getProxyGroupIcons>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getProxyGroupIcons', ...args],
        queryFn: () => commands.getProxyGroupIcons(...args),
      }),
    getStorageItem: (...args: Parameters<typeof commands.getStorageItem>) =>
      queryOptions({
        queryKey: ['rpc', 'getStorageItem', ...args],
        queryFn: () => commands.getStorageItem(...args),
      }),
    getClashSettings: (...args: Parameters<typeof commands.getClashSettings>) =>
      queryOptions({
        queryKey: ['rpc', 'getClashSettings', ...args],
        queryFn: () => commands.getClashSettings(...args),
      }),
    clashApiGetSettings: (
      ...args: Parameters<typeof commands.clashApiGetSettings>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'clashApiGetSettings', ...args],
        queryFn: () => commands.clashApiGetSettings(...args),
      }),

    getClashWsSnapshot: (
      ...args: Parameters<typeof commands.getClashWsSnapshot>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getClashWsSnapshot', ...args],
        queryFn: () => commands.getClashWsSnapshot(...args),
      }),
    getTrafficSummary: (
      ...args: Parameters<typeof commands.getTrafficSummary>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getTrafficSummary', ...args],
        queryFn: () => commands.getTrafficSummary(...args),
      }),
    queryTrafficReport: (
      ...args: Parameters<typeof commands.queryTrafficReport>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'queryTrafficReport', ...args],
        queryFn: () => commands.queryTrafficReport(...args),
      }),
    queryTrafficActiveConnectionIds: (
      ...args: Parameters<typeof commands.queryTrafficActiveConnectionIds>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'queryTrafficActiveConnectionIds', ...args],
        queryFn: () => commands.queryTrafficActiveConnectionIds(...args),
      }),
    queryTrafficClosedConnections: (
      ...args: Parameters<typeof commands.queryTrafficClosedConnections>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'queryTrafficClosedConnections', ...args],
        queryFn: () => commands.queryTrafficClosedConnections(...args),
      }),
    queryTrafficUsage: (
      ...args: Parameters<typeof commands.queryTrafficUsage>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'queryTrafficUsage', ...args],
        queryFn: () => commands.queryTrafficUsage(...args),
      }),
    queryTrafficUsageByKeys: (
      ...args: Parameters<typeof commands.queryTrafficUsageByKeys>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'queryTrafficUsageByKeys', ...args],
        queryFn: () => commands.queryTrafficUsageByKeys(...args),
      }),
    getConfigurationStatusSummary: (
      ...args: Parameters<typeof commands.getConfigurationStatusSummary>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getConfigurationStatusSummary', ...args],
        queryFn: () => commands.getConfigurationStatusSummary(...args),
      }),

    rpcDescribe: (...args: Parameters<typeof commands.rpcDescribe>) =>
      queryOptions({
        queryKey: ['rpc', 'rpcDescribe', ...args],
        queryFn: () => commands.rpcDescribe(...args),
        retry: false,
      }),
    getAppSettings: (...args: Parameters<typeof commands.getAppSettings>) =>
      queryOptions({
        queryKey: ['rpc', 'getAppSettings', ...args],
        queryFn: () => commands.getAppSettings(...args),
      }),
    getCoreAgentSkillsSummary: (
      ...args: Parameters<typeof commands.getCoreAgentSkillsSummary>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getCoreAgentSkillsSummary', ...args],
        queryFn: () => commands.getCoreAgentSkillsSummary(...args),
      }),
    getCoreStatusSummary: (
      ...args: Parameters<typeof commands.getCoreStatusSummary>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getCoreStatusSummary', ...args],
        queryFn: () => commands.getCoreStatusSummary(...args),
      }),
    getServiceStatusSummary: (
      ...args: Parameters<typeof commands.getServiceStatusSummary>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getServiceStatusSummary', ...args],
        queryFn: () => commands.getServiceStatusSummary(...args),
      }),
    getCoreLogStatusSummary: (
      ...args: Parameters<typeof commands.getCoreLogStatusSummary>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getCoreLogStatusSummary', ...args],
        queryFn: () => commands.getCoreLogStatusSummary(...args),
      }),
    queryCoreLogsSummary: (
      ...args: Parameters<typeof commands.queryCoreLogsSummary>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'queryCoreLogsSummary', ...args],
        queryFn: () => commands.queryCoreLogsSummary(...args),
      }),
    getConfigFeatures: (
      ...args: Parameters<typeof commands.getConfigFeatures>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getConfigFeatures', ...args],
        queryFn: () => commands.getConfigFeatures(...args),
      }),
    clashApiGetVersion: (
      ...args: Parameters<typeof commands.clashApiGetVersion>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'clashApiGetVersion', ...args],
        queryFn: () => commands.clashApiGetVersion(...args),
      }),
    getHttpServerStatus: (
      ...args: Parameters<typeof commands.getHttpServerStatus>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getHttpServerStatus', ...args],
        queryFn: () => commands.getHttpServerStatus(...args),
      }),
    getLocalSocketStatus: (
      ...args: Parameters<typeof commands.getLocalSocketStatus>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getLocalSocketStatus', ...args],
        queryFn: () => commands.getLocalSocketStatus(...args),
      }),
    listLocalNetworks: (
      ...args: Parameters<typeof commands.listLocalNetworks>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'listLocalNetworks', ...args],
        queryFn: () => commands.listLocalNetworks(...args),
      }),
    getRemoteAccessCertificate: (
      ...args: Parameters<typeof commands.getRemoteAccessCertificate>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'getRemoteAccessCertificate', ...args],
        queryFn: () => commands.getRemoteAccessCertificate(...args),
      }),
    listRemoteAccessTokens: (
      ...args: Parameters<typeof commands.listRemoteAccessTokens>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'listRemoteAccessTokens', ...args],
        queryFn: () => commands.listRemoteAccessTokens(...args),
      }),
    listRemoteBrowserSessions: (
      ...args: Parameters<typeof commands.listRemoteBrowserSessions>
    ) =>
      queryOptions({
        queryKey: ['rpc', 'listRemoteBrowserSessions', ...args],
        queryFn: () => commands.listRemoteBrowserSessions(...args),
      }),
  };
  const mutations = {
    activateProfile: () =>
      mutationOptions({
        mutationKey: ['rpc', 'activateProfile'],
        mutationFn: commands.activateProfile,
        retry: false,
      }),
    updateProfile: () =>
      mutationOptions({
        mutationKey: ['rpc', 'updateProfile'],
        mutationFn: (uid: string) => commands.updateProfile(uid),
        retry: false,
      }),
    importProfile: () =>
      mutationOptions({
        mutationKey: ['rpc', 'importProfile'],
        mutationFn: (input: { url: string; name: string | null }) =>
          commands.importProfile(input.url, input.name),
        retry: false,
        gcTime: 0,
      }),
    deleteProfile: () =>
      mutationOptions({
        mutationKey: ['rpc', 'deleteProfile'],
        mutationFn: commands.deleteProfile,
        retry: false,
      }),
    patchProfileMetadata: () =>
      mutationOptions({
        mutationKey: ['rpc', 'patchProfileMetadata'],
        mutationFn: (input: {
          uid: string;
          patch: Parameters<typeof commands.patchProfileMetadata>[1];
        }) => commands.patchProfileMetadata(input.uid, input.patch),
        retry: false,
        gcTime: 0,
      }),
    saveProfileFile: () =>
      mutationOptions({
        mutationKey: ['rpc', 'saveProfileFile'],
        mutationFn: (input: { uid: string; fileData: string }) =>
          commands.saveProfileFile(input.uid, input.fileData),
        retry: false,
        gcTime: 0,
      }),

    clashApiHealthcheckProxyProvider: () =>
      mutationOptions({
        mutationKey: ['rpc', 'clashApiHealthcheckProxyProvider'],
        mutationFn: commands.clashApiHealthcheckProxyProvider,
        retry: false,
      }),

    clearProxyFixed: () =>
      mutationOptions({
        mutationKey: ['rpc', 'clearProxyFixed'],
        mutationFn: (input: Parameters<typeof commands.clearProxyFixed>[0]) =>
          commands.clearProxyFixed(input),
        retry: false,
      }),
    setProxyMode: () =>
      mutationOptions({
        mutationKey: ['rpc', 'setProxyMode'],
        mutationFn: (input: Parameters<typeof commands.setProxyMode>[0]) =>
          commands.setProxyMode(input),
        retry: false,
      }),
    patchAppPreferences: () =>
      mutationOptions({
        mutationKey: ['rpc', 'patchAppPreferences'],
        mutationFn: (
          input: Parameters<typeof commands.patchAppPreferences>[0],
        ) => commands.patchAppPreferences(input),
        retry: false,
      }),
    patchClashSettings: () =>
      mutationOptions({
        mutationKey: ['rpc', 'patchClashSettings'],
        mutationFn: (
          input: Parameters<typeof commands.patchClashSettings>[0],
        ) => commands.patchClashSettings(input),
        retry: false,
      }),
    patchRuntimeOverrides: () =>
      mutationOptions({
        mutationKey: ['rpc', 'patchRuntimeOverrides'],
        mutationFn: (
          input: Parameters<typeof commands.patchRuntimeOverrides>[0],
        ) => commands.patchRuntimeOverrides(input),
        retry: false,
      }),
    removeStorageItem: () =>
      mutationOptions({
        mutationKey: ['rpc', 'removeStorageItem'],
        mutationFn: (input: Parameters<typeof commands.removeStorageItem>[0]) =>
          commands.removeStorageItem(input),
        retry: false,
      }),
    selectProxy: () =>
      mutationOptions({
        mutationKey: ['rpc', 'selectProxy'],
        mutationFn: (input: { group: string; name: string }) =>
          commands.selectProxy(input.group, input.name),
        retry: false,
      }),
    mutateProxies: () =>
      mutationOptions({
        mutationKey: ['rpc', 'mutateProxies'],
        mutationFn: () => commands.mutateProxies(),
        retry: false,
      }),
    setStorageItem: () =>
      mutationOptions({
        mutationKey: ['rpc', 'setStorageItem'],
        mutationFn: (input: { key: string; value: string }) =>
          commands.setStorageItem(input.key, input.value),
        retry: false,
      }),

    clearClashWsHistory: () =>
      mutationOptions({
        mutationKey: ['rpc', 'clearClashWsHistory'],
        mutationFn: (
          kind: Parameters<typeof commands.clearClashWsHistory>[0],
        ) => commands.clearClashWsHistory(kind),
        retry: false,
      }),
    setClashWsRecording: () =>
      mutationOptions({
        mutationKey: ['rpc', 'setClashWsRecording'],
        mutationFn: (input: {
          kind: Parameters<typeof commands.setClashWsRecording>[0];
          enabled: boolean;
        }) => commands.setClashWsRecording(input.kind, input.enabled),
        retry: false,
      }),
    clashApiDeleteConnections: () =>
      mutationOptions({
        mutationKey: ['rpc', 'clashApiDeleteConnections'],
        mutationFn: (id: string | null) =>
          commands.clashApiDeleteConnections(id),
        retry: false,
      }),

    setRemoteAccess: () =>
      mutationOptions({
        mutationKey: ['rpc', 'setRemoteAccess'],
        mutationFn: (input: Parameters<typeof commands.setRemoteAccess>[0]) =>
          commands.setRemoteAccess(input),
        retry: false,
      }),
    resetRemoteAccessTls: () =>
      mutationOptions({
        mutationKey: ['rpc', 'resetRemoteAccessTls'],
        mutationFn: () => commands.resetRemoteAccessTls(),
        retry: false,
      }),
    createRemoteAccessToken: () =>
      mutationOptions({
        mutationKey: ['rpc', 'createRemoteAccessToken'],
        mutationFn: (
          input: Parameters<typeof commands.createRemoteAccessToken>[0],
        ) => commands.createRemoteAccessToken(input),
        retry: false,
        gcTime: 0,
      }),
    revokeRemoteAccessToken: () =>
      mutationOptions({
        mutationKey: ['rpc', 'revokeRemoteAccessToken'],
        mutationFn: (
          input: Parameters<typeof commands.revokeRemoteAccessToken>[0],
        ) => commands.revokeRemoteAccessToken(input),
        retry: false,
      }),
    revokeRemoteBrowserSession: () =>
      mutationOptions({
        mutationKey: ['rpc', 'revokeRemoteBrowserSession'],
        mutationFn: (
          input: Parameters<typeof commands.revokeRemoteBrowserSession>[0],
        ) => commands.revokeRemoteBrowserSession(input),
        retry: false,
      }),
    createHttpLaunchUrl: () =>
      mutationOptions({
        mutationKey: ['rpc', 'createHttpLaunchUrl'],
        mutationFn: () => commands.createHttpLaunchUrl(),
        retry: false,
        gcTime: 0,
      }),
    retryConfigurationRuntime: () =>
      mutationOptions({
        mutationKey: ['rpc', 'retryConfigurationRuntime'],
        mutationFn: () => commands.retryConfigurationRuntime(),
        retry: false,
      }),
  };
  return { queries, mutations, queryKeys };
}
