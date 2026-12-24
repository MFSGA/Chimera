import {
  MAX_TRAFFIC_HISTORY,
  useClashWSHistory,
  useClashWSStatus,
  useQueryApi,
  useRpcConfigurationStatusSummary,
  useRpcCoreStatusSummary,
  useRpcProxies,
  type Mode,
  type SharedUnitMutationOutcome,
} from '@chimera/interface';
import { Card, CardContent } from '@chimera/ui/card';
import { Sparkline } from '@chimera/ui/sparkline';
import { useQuery } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { useCapabilities } from '@/components/auth/capabilities';
import { trafficSamples } from '@/components/widgets/widget-sparkline-model';
import * as m from '@/paraglide/messages';

export function BrowserMessage({ children }: { children: ReactNode }) {
  return (
    <p
      role="status"
      className="border-outline-variant text-on-surface-variant rounded-lg border p-3 text-sm"
    >
      {children}
    </p>
  );
}
export function Section({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <Card>
      <CardContent>
        <h2 className="mb-3 text-base font-semibold">{title}</h2>
        {children}
      </CardContent>
    </Card>
  );
}
export function QueryValue<T>({
  query,
  children,
}: {
  query: {
    data: T | undefined;
    isError: boolean;
    isPending: boolean;
    refetch: () => unknown;
  };
  children: (data: T) => ReactNode;
}) {
  if (query.isError) {
    return (
      <BrowserMessage>
        {m.common_error()}{' '}
        <button
          type="button"
          className="underline"
          onClick={() => void query.refetch()}
        >
          {m.webui_retry()}
        </button>
      </BrowserMessage>
    );
  }
  if (query.isPending || query.data === undefined) {
    return <BrowserMessage>{m.common_loading()}</BrowserMessage>;
  }
  return <>{children(query.data)}</>;
}
export function Values({ entries }: { entries: Array<[string, ReactNode]> }) {
  return (
    <dl className="grid grid-cols-[1fr_auto] gap-x-6 gap-y-2 text-sm">
      {entries.map(([name, value]) => (
        <div key={name} className="contents">
          <dt className="text-on-surface-variant">{name}</dt>
          <dd className="text-right font-medium break-all">{value ?? '—'}</dd>
        </div>
      ))}
    </dl>
  );
}
export function MutationFeedback({
  mutation,
}: {
  mutation: { isError: boolean; data: SharedUnitMutationOutcome | undefined };
}) {
  if (mutation.isError) {
    return (
      <BrowserMessage>
        {m.common_error()} — {m.webui_mutation_unconfirmed()}
      </BrowserMessage>
    );
  }
  if (mutation.data?.status === 'committed_degraded') {
    return <BrowserMessage>{m.mutation_degraded_title()}</BrowserMessage>;
  }
  return null;
}
function LiveTraffic() {
  const traffic = useClashWSHistory('traffic');
  const { connectorState, isLoading, error } = useClashWSStatus();
  const sample = traffic.at(-1);
  return (
    <Section title={m.webui_live_traffic()}>
      {isLoading ? (
        <BrowserMessage>{m.common_loading()}</BrowserMessage>
      ) : error ? (
        <BrowserMessage>{m.common_error()}</BrowserMessage>
      ) : (
        <>
          <div
            className="relative h-20 overflow-hidden rounded-md"
            aria-label={m.webui_download()}
          >
            <Sparkline
              data={trafficSamples(traffic, 'down', MAX_TRAFFIC_HISTORY)}
              className="absolute inset-0"
            />
          </div>
          <Values
            entries={[
              [m.webui_connection(), connectorState],
              [
                m.webui_upload(),
                sample ? `${sample.up.toLocaleString()} B/s` : '—',
              ],
              [
                m.webui_download(),
                sample ? `${sample.down.toLocaleString()} B/s` : '—',
              ],
            ]}
          />
        </>
      )}
    </Section>
  );
}
export function DashboardPage() {
  const { canCall } = useCapabilities();
  const api = useQueryApi();
  const core = useRpcCoreStatusSummary(canCall('get_core_status_summary'));
  const config = useRpcConfigurationStatusSummary(
    canCall('get_configuration_status_summary'),
  );
  const traffic = useQuery({
    ...api.queries.getTrafficSummary(),
    enabled: canCall('get_traffic_summary'),
    refetchInterval: 5000,
  });
  return (
    <div className="grid gap-4 md:grid-cols-2">
      {canCall('get_core_status_summary') && (
        <Section title={m.dashboard_widget_core_status()}>
          <QueryValue query={core}>
            {(data) => (
              <Values
                entries={[
                  [
                    m.webui_status(),
                    data.state ? Object.keys(data.state)[0] : '—',
                  ],
                  [
                    m.webui_healthy(),
                    data.healthy === null ? '—' : String(data.healthy),
                  ],
                  [m.webui_generation(), data.generation],
                ]}
              />
            )}
          </QueryValue>
        </Section>
      )}
      {canCall('get_configuration_status_summary') && (
        <Section title={m.webui_configuration()}>
          <QueryValue query={config}>
            {(data) => (
              <Values
                entries={[
                  [m.webui_status(), data.runtime.health],
                  [m.webui_maintenance(), String(data.maintenance_active)],
                  [m.webui_revision(), data.event_seq],
                ]}
              />
            )}
          </QueryValue>
        </Section>
      )}
      {canCall('get_traffic_summary') && (
        <Section title={m.webui_traffic()}>
          <QueryValue query={traffic}>
            {(data) => (
              <Values
                entries={[
                  [m.webui_active_connections(), data.active_connections],
                  [m.webui_closed_connections(), data.closed_connections],
                  [
                    m.webui_upload(),
                    data.current_rate
                      ? `${data.current_rate.upload.toLocaleString()} B/s`
                      : '—',
                  ],
                  [
                    m.webui_download(),
                    data.current_rate
                      ? `${data.current_rate.download.toLocaleString()} B/s`
                      : '—',
                  ],
                ]}
              />
            )}
          </QueryValue>
        </Section>
      )}
      {canCall('get_clash_ws_snapshot') && <LiveTraffic />}
    </div>
  );
}
export function ProxiesPage() {
  const { canCall } = useCapabilities();
  const api = useQueryApi();
  const { query, select, clearFixed, mode, mutate } = useRpcProxies(
    canCall('get_proxies'),
  );
  const runtime = useQuery({
    ...api.queries.clashApiGetSettings(),
    enabled: canCall('clash_api_get_settings'),
  });
  const locked =
    select.isPending ||
    clearFixed.isPending ||
    mode.isPending ||
    mutate.isPending;
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-3">
        {canCall('clash_api_get_settings') && (
          <span>
            {m.webui_mode()}: {runtime.data?.mode ?? '—'}
          </span>
        )}
        {canCall('set_proxy_mode') &&
          (['rule', 'global', 'direct'] as Mode[]).map((value) => (
            <button
              key={value}
              disabled={locked}
              type="button"
              className="border-outline rounded-lg border px-3 py-2 disabled:opacity-50"
              onClick={() => mode.mutate(value)}
            >
              {value}
            </button>
          ))}
        {canCall('mutate_proxies') && (
          <button
            type="button"
            disabled={locked}
            className="border-outline rounded-lg border px-3 py-2 disabled:opacity-50"
            onClick={() => mutate.mutate()}
          >
            {m.webui_refresh()}
          </button>
        )}
      </div>
      <MutationFeedback mutation={mode} />
      <MutationFeedback mutation={select} />
      <MutationFeedback mutation={clearFixed} />
      {mutate.isError && <BrowserMessage>{m.common_error()}</BrowserMessage>}
      <QueryValue query={query}>
        {(graph) =>
          graph.groups.length === 0 ? (
            <BrowserMessage>{m.webui_no_groups()}</BrowserMessage>
          ) : (
            <div className="grid gap-4 lg:grid-cols-2">
              {graph.groups.map((group) => (
                <Section key={group.name} title={group.name}>
                  <p className="text-on-surface-variant mb-2 text-sm">
                    {group.type} · {group.now ?? '—'}
                  </p>
                  {canCall('select_proxy') && group.capabilities.select ? (
                    <select
                      aria-label={group.name}
                      className="border-outline bg-surface w-full rounded border p-2"
                      value={group.now ?? ''}
                      disabled={locked}
                      onChange={(e) =>
                        select.mutate({
                          group: group.name,
                          name: e.currentTarget.value,
                        })
                      }
                    >
                      <option value="" disabled>
                        —
                      </option>
                      {group.all.map((name) => (
                        <option key={name} value={name}>
                          {name}
                        </option>
                      ))}
                    </select>
                  ) : (
                    <ul className="max-h-48 overflow-auto text-sm">
                      {group.all.map((name) => (
                        <li key={name} className="py-1">
                          {name}
                        </li>
                      ))}
                    </ul>
                  )}
                  {canCall('clear_proxy_fixed') &&
                    group.capabilities.clearFixed &&
                    group.fixed !== null && (
                      <button
                        type="button"
                        disabled={locked}
                        className="mt-2 underline disabled:opacity-50"
                        onClick={() => clearFixed.mutate(group.name)}
                      >
                        {m.webui_automatic()}
                      </button>
                    )}
                </Section>
              ))}
            </div>
          )
        }
      </QueryValue>
    </div>
  );
}
