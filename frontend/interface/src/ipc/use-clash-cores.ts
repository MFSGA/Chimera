import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { kebabCase } from 'lodash-es';
import { unwrapResult } from '../utils';
import {
  commands,
  type ClashCore_Deserialize,
  type ClashCore_Serialize,
} from './bindings';
import {
  CHIMERA_SETTING_QUERY_KEY,
  CLASH_CORE_STATUS_QUERY_KEY,
  CLASH_VERSION_QUERY_KEY,
  CORE_ACTOR_STATUS_QUERY_KEY,
} from './consts';
import { restartCoreSidecar } from './core-mutation';
import { queries } from './query-bindings';
import { invokeQuery } from './query-options';
import { RpcFailure } from './rpc-transport/rpc-failure';
import { detectRuntime } from './rpc-transport/runtime';

export const ClashCores = {
  // clash: 'Clash Premium',
  mihomo: 'Mihomo',
  // 'mihomo-alpha': 'Mihomo Alpha',
  'clash-rs': 'Clash Rust',
  'chimera-client': 'Chimera Client',
  'chimera-client-alpha': 'Chimera Client Alpha',
  'clash-rs-alpha': 'Clash Rust Alpha',
} satisfies Partial<Record<ClashCore_Serialize, string>>;

type SupportedClashCore = keyof typeof ClashCores;

export type ClashCoresInfo = Record<ClashCore_Serialize, ClashCoresDetail>;

export type ClashCoresDetail = {
  name: string;
  currentVersion: string;
  latestVersion?: string;
  versionReadError?: boolean;
};

export const useClashCores = () => {
  const queryClient = useQueryClient();
  const coreQueryKey = queries.getCoreVersion('mihomo').queryKey.slice(0, 1);
  const agentSkillsQueryKey = ['getCoreAgentSkills'];
  const agentSkillsSummaryQueryKey = ['rpc', 'getCoreAgentSkillsSummary'];

  // Both old two-state consumers and ref CoreActor readers need to observe
  // a completed (or uncertain) lifecycle mutation. Never fabricate Running
  // from the requested operation; ref CoreActor is the status authority.
  const refreshCoreStatus = () => {
    void queryClient.invalidateQueries({
      queryKey: [CORE_ACTOR_STATUS_QUERY_KEY],
    });
    void queryClient.invalidateQueries({
      queryKey: [CLASH_CORE_STATUS_QUERY_KEY],
    });
  };

  const query = useQuery({
    queryKey: coreQueryKey,
    // Reading a version runs that core's binary; versions change only through
    // the update and switch mutations, which refetch them.
    staleTime: Infinity,
    queryFn: async () => {
      // A host that offers no version reads (LuCI, headless) refuses every core.
      let versionsUnsupported = detectRuntime().bridge !== 'tauri';

      return await Object.keys(ClashCores).reduce(
        async (acc, key) => {
          const result = await acc;
          if (versionsUnsupported) {
            result[key as ClashCore_Serialize] = {
              name: ClashCores[key as SupportedClashCore],
              currentVersion: 'N/A',
            };
            return result;
          }
          try {
            const currentVersion =
              (await invokeQuery(
                queries.getCoreVersion(key as ClashCore_Deserialize),
              )) ?? 'N/A';

            result[key as ClashCore_Serialize] = {
              name: ClashCores[key as SupportedClashCore],
              currentVersion,
            };
          } catch (e) {
            if (e instanceof RpcFailure && e.envelope.kind === 'unsupported') {
              versionsUnsupported = true;
              result[key as ClashCore_Serialize] = {
                name: ClashCores[key as SupportedClashCore],
                currentVersion: 'N/A',
              };
              return result;
            }
            console.error('failed to fetch core version', e);
            result[key as ClashCore_Serialize] = {
              name: ClashCores[key as SupportedClashCore],
              currentVersion: 'N/A',
              versionReadError: true,
            };
          }
          return result;
        },
        Promise.resolve({} as ClashCoresInfo),
      );
    },
  });

  const fetchRemote = useMutation({
    mutationFn: async () => {
      const results = unwrapResult(await commands.fetchLatestCoreVersions());

      if (!results) {
        return;
      }

      const currentData = queryClient.getQueryData(
        coreQueryKey,
      ) as ClashCoresInfo;

      if (currentData && results) {
        const updatedData = { ...currentData };

        Object.entries(results).forEach(([_key, latestVersion]) => {
          const key = kebabCase(_key);

          if (updatedData[key as ClashCore_Serialize]) {
            updatedData[key as ClashCore_Serialize] = {
              ...updatedData[key as ClashCore_Serialize],
              latestVersion,
            };
          }
        });

        queryClient.setQueryData(coreQueryKey, updatedData);
      }
      return results;
    },
  });

  const updateCore = useMutation({
    mutationFn: async (core: ClashCore_Deserialize) => {
      return unwrapResult(await commands.updateCore(core));
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: coreQueryKey });
    },
  });

  const upsert = useMutation({
    mutationFn: async (core: ClashCore_Deserialize) => {
      return unwrapResult(await commands.changeClashCore(core));
    },
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: coreQueryKey });
      void queryClient.invalidateQueries({
        queryKey: [CHIMERA_SETTING_QUERY_KEY],
      });
      void queryClient.invalidateQueries({
        queryKey: ['getConfigFeatures'],
      });
      void queryClient.invalidateQueries({
        queryKey: [CLASH_VERSION_QUERY_KEY],
      });
    },
    // An error may occur after the CoreActor admits a mutation. Refresh the
    // authoritative state on both success and failure, not just on success.
    onSettled: refreshCoreStatus,
  });

  const restartSidecar = async (): Promise<void> => {
    // Unwrap the Tauri Result before notifying success. A rejected command
    // still invalidates both ref and legacy projections via onSettled.
    await restartCoreSidecar(commands, refreshCoreStatus);
  };

  // An update replaces the binary and the agent skills its archive ships after
  // `updateCore` resolves, so its caller refetches once the updater is done.
  const refetchVersions = () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: coreQueryKey }),
      queryClient.invalidateQueries({ queryKey: agentSkillsQueryKey }),
      queryClient.invalidateQueries({ queryKey: agentSkillsSummaryQueryKey }),
    ]);

  return {
    query,
    updateCore,
    upsert,
    restartSidecar,
    fetchRemote,
    refetchVersions,
  };
};

/** The installed version of one core, for views that show only that core. */
export const useClashCoreVersion = (core?: ClashCore_Serialize | null) => {
  const options = queries.getCoreVersion(core as ClashCore_Deserialize);
  return useQuery({
    queryKey: options.queryKey,
    queryFn: async () => (await invokeQuery(options)) ?? 'N/A',
    enabled: !!core && detectRuntime().bridge === 'tauri',
    // Shares the invalidation of `useClashCores`, whose key prefixes this one.
    staleTime: Infinity,
  });
};
