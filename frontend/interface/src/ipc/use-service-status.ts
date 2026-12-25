import { useQuery } from '@tanstack/react-query';
import type { ServiceStatusInfo, ServiceStatusSummary } from './bindings';
import { systemServiceQueryOptions } from './use-system-service';

// The desktop projection also checks which installation owns the runtime.
// Keep this adapter until the RPC summary carries the same phase.
export const toServiceStatusSummary = (
  status: ServiceStatusInfo,
): ServiceStatusSummary => ({
  name: status.name,
  version: status.version,
  status: status.status,
  server_reported: status.server !== null,
  phase: status.phase,
  compat:
    status.compat.kind === 'unparsable'
      ? { kind: 'unparsable' }
      : status.compat,
  restart_attempts: status.restart_attempts,
});

export const useServiceStatus = () =>
  useQuery({
    ...systemServiceQueryOptions,
    select: toServiceStatusSummary,
    // Read the cached projection while settings are visible. No daemon probe.
    refetchInterval: 15_000,
    refetchOnWindowFocus: true,
  });
