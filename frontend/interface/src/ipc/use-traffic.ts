import {
  useInfiniteQuery,
  useQueries,
  useQuery,
  type UseQueryOptions,
} from '@tanstack/react-query';
import { useRpc } from '../provider/rpc-provider';
import { unwrapResult } from '../utils';
import {
  commands,
  type ClosedPage,
  type Dimension,
  type Metric,
  type ReportRequest,
  type TrafficFilter,
  type TrafficQuery,
  type TrafficRange,
  type TrafficReport,
  type TrafficSummary,
  type UsageCursor,
  type UsageGroup,
  type UsagePage,
} from './bindings';
import type { RpcClient } from './rpc-transport/client';

const TRAFFIC_SUMMARY_QUERY_KEY = 'traffic-summary';

export function useTrafficSummary() {
  const rpc = useRpc();
  return useQuery({
    queryKey: [TRAFFIC_SUMMARY_QUERY_KEY],
    queryFn: rpc.getTrafficSummary,
    refetchInterval: 5_000,
  });
}

export function trafficReportQueryOptions(
  request: ReportRequest,
  options?: { enabled?: boolean; refetchInterval?: number | false },
  rpc?: Pick<RpcClient, 'queryTrafficReport'>,
) {
  const paused = options?.refetchInterval === false;

  return {
    queryKey: ['traffic-report', request],
    queryFn: async () =>
      rpc
        ? rpc.queryTrafficReport(request)
        : unwrapResult(await commands.queryTrafficReport(request)),
    ...options,
    refetchOnWindowFocus: !paused,
    refetchOnReconnect: !paused,
    ...(options?.refetchInterval === undefined ? {} : { retry: false }),
  };
}

/** Share QueryClient cache entries for identical report requests. */
export function useTrafficReports(
  requests: ReportRequest[],
  options?: { enabled?: boolean; refetchInterval?: number | false },
) {
  const rpc = useRpc();
  return useQueries({
    queries: requests.map((request) =>
      trafficReportQueryOptions(request, options, rpc),
    ),
  });
}

export function useTrafficReport(
  request: ReportRequest,
  options?: { enabled?: boolean; refetchInterval?: number | false },
) {
  const rpc = useRpc();
  return useQuery(trafficReportQueryOptions(request, options, rpc));
}

export function useTrafficActiveConnectionIds(
  filters: TrafficFilter[],
  options?: Pick<UseQueryOptions<string[], Error>, 'enabled'>,
) {
  const rpc = useRpc();
  return useQuery({
    queryKey: ['traffic-active-connection-ids', filters],
    queryFn: async () => rpc.queryTrafficActiveConnectionIds(filters),
    ...options,
  });
}

export function useTrafficClosedConnections({
  range,
  filters,
  limit = 100,
  enabled = true,
}: {
  range: TrafficRange;
  filters: TrafficFilter[];
  limit?: number;
  enabled?: boolean;
}) {
  const rpc = useRpc();
  return useInfiniteQuery({
    queryKey: ['traffic-closed-connections', range, filters, limit],
    enabled,
    initialPageParam: null as ClosedPage['next'],
    queryFn: async ({ pageParam }) =>
      rpc.queryTrafficClosedConnections(range, filters, pageParam, limit),
    getNextPageParam: (page) => page.next,
  });
}

export function useTrafficUsage(
  query: TrafficQuery,
  dimension: Dimension,
  metric: Metric,
  limit = 50,
) {
  const rpc = useRpc();
  return useInfiniteQuery({
    queryKey: ['traffic-usage', query, dimension, metric, limit],
    initialPageParam: null as UsageCursor | null,
    queryFn: async ({ pageParam }) =>
      rpc.queryTrafficUsage(query, dimension, metric, pageParam, limit),
    getNextPageParam: (page: UsagePage) => page.next,
    retry: false,
  });
}

export function useTrafficUsageByKeys(
  query: TrafficQuery,
  dimension: Dimension,
  keys: string[],
  options?: { refetchInterval?: number | false },
) {
  const rpc = useRpc();
  return useQuery<UsageGroup[]>({
    queryKey: ['traffic-usage-by-keys', query, dimension, keys],
    queryFn: async () => rpc.queryTrafficUsageByKeys(query, dimension, keys),
    ...options,
  });
}
