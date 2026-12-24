import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { useQueryApi } from '../provider/rpc-provider';
import { NATIVE_PROXIES_QUERY_KEY } from './consts';
import { selectVisibleNativeProxies } from './use-native-proxies';

/** Shared invalidation stream; polling/reconnect reads remain authoritative. */
function useStateInvalidations(keys: readonly string[], enabled: boolean) {
  const api = useQueryApi();
  const client = useQueryClient();
  // The caller passes a stable module-level key list.
  useEffect(() => {
    if (!enabled) return;
    let disposed = false;
    let release: (() => void) | undefined;
    const invalidate = () => {
      if (disposed) return;
      for (const key of keys) {
        void client.invalidateQueries({ queryKey: ['rpc', key] });
      }
      if (keys.includes('getProxies')) {
        void client.invalidateQueries({ queryKey: [NATIVE_PROXIES_QUERY_KEY] });
      }
    };
    api.events
      .listen('state-changed-event', invalidate)
      .then((stop) => {
        if (disposed) stop();
        else {
          release = stop;
          invalidate();
        }
      })
      .catch((error) => {
        if (!disposed) {
          console.error('Shared invalidation listener failed', error);
        }
      });
    const stopResync = api.events.listenResync(invalidate);
    return () => {
      disposed = true;
      release?.();
      stopResync();
    };
  }, [api, client, keys, enabled]);
}
const settingsKeys = [
  'getAppSettings',
  'getClashSettings',
  'clashApiGetSettings',
  'getConfigFeatures',
] as const;
const proxyKeys = [
  'getProxies',
  'clashApiGetSettings',
  'getClashSettings',
] as const;

/** Only the secret-free settings DTOs. The caller controls enablement using rpc_describe. */
export function useRpcSettings(enabled = true) {
  const api = useQueryApi();
  const client = useQueryClient();
  const app = useQuery({ ...api.queries.getAppSettings(), enabled });
  const clash = useQuery({ ...api.queries.getClashSettings(), enabled });
  const runtime = useQuery({ ...api.queries.clashApiGetSettings(), enabled });
  useStateInvalidations(settingsKeys, enabled);
  const refresh = () =>
    Promise.all(
      settingsKeys.map((key) =>
        client.invalidateQueries({ queryKey: ['rpc', key] }),
      ),
    );
  const patchApp = useMutation({
    ...api.mutations.patchAppPreferences(),
    onSettled: refresh,
  });
  const patchClash = useMutation({
    ...api.mutations.patchClashSettings(),
    onSettled: refresh,
  });
  const patchRuntime = useMutation({
    ...api.mutations.patchRuntimeOverrides(),
    onSettled: refresh,
  });
  return { app, clash, runtime, patchApp, patchClash, patchRuntime };
}

/** Normalized proxy graph and explicit mutations; never retry a lost mutation reply. */
export function useRpcProxies(enabled = true) {
  const api = useQueryApi();
  const client = useQueryClient();
  const query = useQuery({
    ...api.queries.getProxies(),
    enabled,
    select: selectVisibleNativeProxies,
  });
  useStateInvalidations(proxyKeys, enabled);
  const refresh = () =>
    Promise.all(
      proxyKeys.map((key) =>
        client.invalidateQueries({ queryKey: ['rpc', key] }),
      ),
    );
  const select = useMutation({
    ...api.mutations.selectProxy(),
    onSettled: refresh,
  });
  const clearFixed = useMutation({
    ...api.mutations.clearProxyFixed(),
    onSettled: refresh,
  });
  const mode = useMutation({
    ...api.mutations.setProxyMode(),
    onSettled: refresh,
  });
  const mutate = useMutation({
    ...api.mutations.mutateProxies(),
    onSettled: refresh,
  });
  return { query, select, clearFixed, mode, mutate };
}
