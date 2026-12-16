import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { useQueryApi } from '../provider/rpc-provider';
import type {
  ConfigurationStatusSummary,
  CoreLogStatusSummary,
  CoreLogSummaryQuery,
  CoreStatusSummary,
} from './bindings';
import { acceptConfigurationStatus } from './configuration-status';

/** A public configuration-health view, without diagnostic strings or native effects. */
export function useRpcConfigurationStatusSummary(enabled = true) {
  const api = useQueryApi();
  const client = useQueryClient();
  const options = api.queries.getConfigurationStatusSummary();
  const query = useQuery({
    ...options,
    enabled,
    refetchInterval: enabled ? 10000 : false,
    structuralSharing: (previous, next) =>
      acceptConfigurationStatus(
        previous as ConfigurationStatusSummary | undefined,
        next as ConfigurationStatusSummary,
      ),
  });
  useEffect(() => {
    if (!enabled) return;
    let disposed = false;
    let release: (() => void) | undefined;
    const invalidate = () => {
      if (!disposed) {
        void client.invalidateQueries({
          queryKey: ['rpc', 'getConfigurationStatusSummary'],
        });
      }
    };
    api.events
      .listen<ConfigurationStatusSummary>(
        'configuration-status-summary-changed',
        ({ payload }) => {
          if (!disposed) {
            client.setQueryData<ConfigurationStatusSummary>(
              ['rpc', 'getConfigurationStatusSummary'],
              (previous) => acceptConfigurationStatus(previous, payload),
            );
          }
        },
      )
      .then((stop) => {
        if (disposed) stop();
        else {
          release = stop;
          invalidate();
        }
      })
      .catch((error) => {
        if (!disposed) {
          console.error('Configuration summary subscription failed', error);
        }
      });
    const stopResync = api.events.listenResync(invalidate);
    return () => {
      disposed = true;
      release?.();
      stopResync();
    };
  }, [api, client, enabled]);
  return query;
}

/** Safe summary-only log observation: bodies and private storage errors stay in the detailed desktop viewer. */
export function useRpcCoreLogSummary(
  query: CoreLogSummaryQuery,
  enabled = true,
) {
  const api = useQueryApi();
  const client = useQueryClient();
  const status = useQuery({
    ...api.queries.getCoreLogStatusSummary(),
    enabled,
    refetchInterval: enabled ? 10000 : false,
    structuralSharing: (previous, next) => {
      const old = previous as CoreLogStatusSummary | undefined;
      const value = next as CoreLogStatusSummary;
      return old && old.version >= value.version ? old : value;
    },
  });
  const page = useQuery({
    ...api.queries.queryCoreLogsSummary(query),
    enabled,
    refetchInterval: enabled ? 10000 : false,
  });
  useEffect(() => {
    if (!enabled) return;
    let disposed = false;
    let release: (() => void) | undefined;
    const invalidate = () => {
      if (!disposed) {
        void client.invalidateQueries({
          queryKey: ['rpc', 'getCoreLogStatusSummary'],
        });
        void client.invalidateQueries({
          queryKey: ['rpc', 'queryCoreLogsSummary'],
        });
      }
    };
    api.events
      .listen<{ status: CoreLogStatusSummary }>(
        'core-logs-summary-changed',
        ({ payload }) => {
          if (disposed) return;
          client.setQueryData<CoreLogStatusSummary>(
            ['rpc', 'getCoreLogStatusSummary'],
            (previous) =>
              previous && previous.version >= payload.status.version
                ? previous
                : payload.status,
          );
          // Keep page refreshes bounded by user action / polling, not each log sample.
        },
      )
      .then((stop) => {
        if (disposed) stop();
        else {
          release = stop;
          invalidate();
        }
      })
      .catch((error) => {
        if (!disposed) {
          console.error('Core log summary subscription failed', error);
        }
      });
    const stopResync = api.events.listenResync(invalidate);
    return () => {
      disposed = true;
      release?.();
      stopResync();
    };
  }, [api, client, enabled]);
  return { status, page };
}

export function useRpcCoreStatusSummary(enabled = true) {
  const api = useQueryApi();
  const client = useQueryClient();
  const result = useQuery({
    ...api.queries.getCoreStatusSummary(),
    enabled,
    refetchInterval: enabled ? 10000 : false,
  });
  useEffect(() => {
    if (!enabled) return;
    let disposed = false;
    let release: (() => void) | undefined;
    const invalidate = () => {
      if (!disposed) {
        void client.invalidateQueries({
          queryKey: ['rpc', 'getCoreStatusSummary'],
        });
      }
    };
    // Refetch rather than accepting a potentially delayed observation as the current state.
    api.events
      .listen<CoreStatusSummary>(
        'core-status-summary-changed-event',
        invalidate,
      )
      .then((stop) => {
        if (disposed) stop();
        else {
          release = stop;
          invalidate();
        }
      })
      .catch((error) => {
        if (!disposed) {
          console.error('Core status summary subscription failed', error);
        }
      });
    const stopResync = api.events.listenResync(invalidate);
    return () => {
      disposed = true;
      release?.();
      stopResync();
    };
  }, [api, client, enabled]);
  return result;
}
