import { useQuery } from '@tanstack/react-query';
import { useRpc } from '../provider/rpc-provider';
import type { Proxies_Serialize } from './bindings.js';
import {
  collectDelayKeys,
  type DelayKeyedProxies,
} from './native-proxy-delay.js';
import { queries } from './query-bindings.js';

/** The native wire graph keeps a single node record even if groups share it. */
export const selectVisibleNativeProxies = (
  graph: Proxies_Serialize,
): DelayKeyedProxies => {
  const visibleGroups = graph.groups.filter((group) => !group.hidden);
  return visibleGroups.length === graph.groups.length
    ? graph
    : {
        ...graph,
        groups: visibleGroups,
        // Preserve hidden groups' source keys for nested member resolution.
        delayKeys: collectDelayKeys(graph),
      };
};

/**
 * Normalized graph for new main-UI consumers. Query data contains no action
 * closures; legacy main/legacy components still use their existing hook until
 * their group/node actions are migrated alongside the backend API contract.
 * Hidden groups stay in the underlying cache but are omitted from this view.
 */
export const useNativeProxies = () => {
  const rpc = useRpc();
  const native = queries.getNativeProxies();
  return useQuery({
    queryKey: native.queryKey,
    queryFn: rpc.getProxies,
    select: selectVisibleNativeProxies,
  });
};
