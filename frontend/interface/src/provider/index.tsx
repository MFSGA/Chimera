import {
  MutationCache,
  QueryClient,
  QueryClientProvider,
} from '@tanstack/react-query';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { useEffect, type PropsWithChildren } from 'react';
import type { Degradation } from '../ipc/bindings';
import {
  CHIMERA_SETTING_QUERY_KEY,
  CHIMERA_SETTING_UPDATED_EVENT,
} from '../ipc/consts';
import {
  createDefaultRpcTransport,
  createRpcClient,
} from '../ipc/rpc-transport';
import {
  ClashConnectionDetailsProvider,
  useClashConnectionDetails,
} from './clash-connection-details-provider';
import {
  ClashWSProvider,
  useClashWSContext,
  useClashWSStatus,
} from './clash-ws-provider';
import { KvStorageProvider } from './kv-storage-provider';
import { MutationProvider } from './mutation-provider';
import { RpcProvider } from './rpc-provider';

export {
  clearKvStorageLocalCache,
  KvStorageProvider,
  type KvStoragePersistence,
} from './kv-storage-provider';

export {
  RpcProvider,
  useRpc,
  useQueryBindings,
  useQueryApi,
} from './rpc-provider';

export { ClashWSFreezeBoundary } from './clash-ws-provider';
export {
  ClashConnectionDetailsProvider,
  ClashConnectionDetailsFreezeBoundary,
} from './clash-connection-details-provider';

let mutationDegradationHandler: ((degradations: Degradation[]) => void) | null =
  null;

export const setMutationDegradationHandler = (
  handler: (degradations: Degradation[]) => void,
) => {
  mutationDegradationHandler = handler;
  return () => {
    if (mutationDegradationHandler === handler) {
      mutationDegradationHandler = null;
    }
  };
};

const queryClient = new QueryClient({
  mutationCache: new MutationCache({
    onSuccess: (data) => {
      if (
        !data ||
        typeof data !== 'object' ||
        !('status' in data) ||
        (data as { status?: unknown }).status !== 'committed_degraded'
      ) {
        return;
      }

      const degradations = (data as { degradations?: unknown }).degradations;
      if (Array.isArray(degradations)) {
        mutationDegradationHandler?.(degradations as Degradation[]);
      }
    },
  }),
});

const SettingSyncProvider = ({ children }: PropsWithChildren) => {
  useEffect(() => {
    let disposed = false;
    let unlisten: UnlistenFn | undefined;

    listen(CHIMERA_SETTING_UPDATED_EVENT, () => {
      void queryClient.invalidateQueries({
        queryKey: [CHIMERA_SETTING_QUERY_KEY],
      });
    })
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch((error) => {
        console.error('[settings] failed to listen for config updates', error);
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return children;
};

// The existing desktop page has one application lifetime. Its original providers
// keep their native adapters until each domain has been migrated.
const desktopRpc = createRpcClient(createDefaultRpcTransport());

export const RootProvider: any = ({ children }: PropsWithChildren) => {
  return (
    <QueryClientProvider client={queryClient}>
      <RpcProvider rpc={desktopRpc}>
        <KvStorageProvider>
          <SettingSyncProvider>
            <MutationProvider>
              <ClashWSProvider>
                <ConnectionDetailsBridge>{children}</ConnectionDetailsBridge>
              </ClashWSProvider>
            </MutationProvider>
          </SettingSyncProvider>
        </KvStorageProvider>
      </RpcProvider>
    </QueryClientProvider>
  );
};

const ConnectionDetailsBridge = ({ children }: PropsWithChildren) => {
  const { connectorState } = useClashWSStatus();
  return (
    <ClashConnectionDetailsProvider connectorState={connectorState}>
      {children}
    </ClashConnectionDetailsProvider>
  );
};

export { useClashWSContext, useClashConnectionDetails };
export {
  ClashWSProvider,
  useClashWSHistory,
  useClashWSStatus,
} from './clash-ws-provider';

export {
  ConfigurationStatusProvider,
  useConfigurationStatus,
  CONFIGURATION_STATUS_QUERY_KEY,
} from './configuration-status-provider';

export * from './activity-provider';
