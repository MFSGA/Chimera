import type { TrafficScope } from '@chimera/interface';

/** Active details are a traffic:read stream; the shared snapshot discovers its domain. */
export function connectionScopes(
  canCall: (command: string) => boolean,
  trafficRead: boolean,
): TrafficScope[] {
  const active = trafficRead && canCall('get_clash_ws_snapshot');
  const closed = canCall('query_traffic_closed_connections');
  return [
    ...(active && closed ? ['all' as const] : []),
    ...(active ? ['active' as const] : []),
    ...(closed ? ['closed' as const] : []),
  ];
}
