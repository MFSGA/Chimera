import {
  ClashConnectionDetailsProvider,
  useClashWSStatus,
  useDeleteClashConnections,
  useTrafficReport,
  type ReportRequest,
  type TrafficScope,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { Card } from '@chimera/ui/card';
import { ScrollArea } from '@chimera/ui/scroll-area';
import { SearchField } from '@chimera/ui/search-field';
import { useDeferredValue, useMemo, useState } from 'react';
import { useCapabilities } from '@/components/auth/capabilities';
import ContextMenuProvider from '@/components/providers/context-menu-provider';
import {
  rangeName,
  RANGES,
  type SearchFilter,
} from '@/pages/(main)/main/_modules/traffic-filters';
import ActiveViewer from '@/pages/(main)/main/connections/_modules/active-viewer';
import AllViewer from '@/pages/(main)/main/connections/_modules/all-viewer';
import ClosedViewer from '@/pages/(main)/main/connections/_modules/closed-viewer';
import RankingCard from '@/pages/(main)/main/topology/_modules/ranking-card';
import {
  DEFAULT_TEMPLATE,
  LAYER_TEMPLATES,
  pollInterval,
  TEMPLATES,
  toQuery,
  toTopologyRequest,
  trafficSearchSchema,
  type TrafficSearch,
} from '@/pages/(main)/main/topology/_modules/search';
import StatCards from '@/pages/(main)/main/topology/_modules/stat-cards';
import {
  RANKINGS,
  TrafficPageContext,
} from '@/pages/(main)/main/topology/_modules/traffic-context';
import { Sankey } from '@/pages/(main)/main/topology/flow/_modules/sankey';
import * as m from '@/paraglide/messages';
import { dimensionName, usageLabel } from '@/utils/traffic-usage';
import { BrowserMessage, QueryValue } from './pages';
import { connectionScopes } from './traffic-policy';

const NO_FILTERS: SearchFilter[] = [];
const scopeLabels = {
  all: m.connections_tab_all,
  active: m.connections_tab_active,
  closed: m.connections_tab_closed,
};
const selectClass =
  'rounded-lg border border-outline-variant bg-surface px-3 py-2 text-sm';
export function ConnectionsPage() {
  const { canCall, hasPermission } = useCapabilities();
  const { connectorState } = useClashWSStatus();
  const allowed = connectionScopes(canCall, hasPermission('traffic:read'));
  const [selected, setSelected] = useState<TrafficScope>('active');
  const scope = allowed.includes(selected) ? selected : allowed[0];
  const [range, setRange] = useState<TrafficSearch['range']>('last_hour');
  const [search, setSearch] = useState('');
  const term = useDeferredValue(search);
  const selection = useMemo(() => ({ range, filters: NO_FILTERS }), [range]);
  const canClose = canCall('clash_api_delete_connections');
  const closeAll = useDeleteClashConnections();
  if (!scope) return <BrowserMessage>{m.webui_page_denied()}</BrowserMessage>;
  return (
    <ClashConnectionDetailsProvider
      connectorState={connectorState}
      enabled={
        scope !== 'closed' &&
        hasPermission('traffic:read') &&
        canCall('get_clash_ws_snapshot')
      }
    >
      <ContextMenuProvider nativeClipboard={false}>
        <div className="flex min-w-0 flex-col gap-3">
          <div className="flex flex-wrap items-center gap-2">
            {allowed.map((value) => (
              <Button
                key={value}
                variant={scope === value ? 'flat' : 'basic'}
                onClick={() => setSelected(value)}
              >
                {scopeLabels[value]()}
              </Button>
            ))}
            {scope !== 'active' && (
              <select
                className={selectClass}
                aria-label={m.traffic_range_label()}
                value={range}
                onChange={(e) =>
                  setRange(e.currentTarget.value as TrafficSearch['range'])
                }
              >
                {RANGES.map((value) => (
                  <option key={value} value={value}>
                    {rangeName(value)}
                  </option>
                ))}
              </select>
            )}
            <SearchField
              className="min-w-36 flex-1"
              variant="glass"
              value={search}
              onValueChange={setSearch}
              placeholder={m.connections_search_placeholder()}
              clearLabel={m.common_clear()}
            />
            {scope !== 'closed' && canClose && (
              <Button
                disabled={closeAll.isPending}
                variant="basic"
                onClick={() => {
                  void closeAll.mutateAsync(null).catch(() => {});
                }}
              >
                {m.connections_close_all_connections()}
              </Button>
            )}
          </div>
          {!!closeAll.error && (
            <BrowserMessage>{m.webui_mutation_unconfirmed()}</BrowserMessage>
          )}
          <ScrollArea
            key={scope}
            className="border-outline-variant h-[min(66vh,720px)] min-h-48 rounded-xl border"
            scrollbars="both"
            type="hover"
          >
            {scope === 'active' ? (
              <ActiveViewer
                search={term}
                filters={NO_FILTERS}
                canClose={canClose}
                openDetailsOnClick
              />
            ) : scope === 'closed' ? (
              <ClosedViewer
                search={term}
                selection={selection}
                openDetailsOnClick
              />
            ) : (
              <AllViewer
                search={term}
                selection={selection}
                canClose={canClose}
                openDetailsOnClick
              />
            )}
          </ScrollArea>
        </div>
      </ContextMenuProvider>
    </ClashConnectionDetailsProvider>
  );
}

export function TopologyPage() {
  const { canCall } = useCapabilities();
  const [search, setSearch] = useState<TrafficSearch>(() =>
    trafficSearchSchema.parse({ view: 'overview' }),
  );
  const [paused, setPaused] = useState(false);
  const onSearchChange = (patch: Partial<TrafficSearch>) =>
    setSearch((previous) => ({ ...previous, ...patch }));
  const query = useMemo(() => toQuery(search), [search]);
  const request = useMemo<ReportRequest>(
    () => ({
      query,
      metric: search.metric,
      rankings: RANKINGS.map(({ dimension }) => dimension),
      ranking_limit: 5,
      topology: toTopologyRequest(search),
    }),
    [query, search],
  );
  const result = useTrafficReport(request, {
    enabled: canCall('query_traffic_report'),
    refetchInterval: paused ? false : pollInterval(search.range),
  });
  const report = result.data;
  const empty =
    !!report &&
    report.total.connections === 0 &&
    report.total.bytes.upload + report.total.bytes.download === 0;
  const layers = LAYER_TEMPLATES[search.layers ?? DEFAULT_TEMPLATE];
  return (
    <TrafficPageContext.Provider
      value={{
        search,
        query,
        report,
        labelOf: usageLabel,
        onSearchChange,
        empty,
        paused,
        onPausedChange: setPaused,
      }}
    >
      <div className="@container space-y-4">
        <div className="flex flex-wrap items-center gap-2">
          <select
            className={selectClass}
            aria-label={m.traffic_range_label()}
            value={search.range}
            onChange={(e) =>
              onSearchChange({
                range: e.currentTarget.value as TrafficSearch['range'],
              })
            }
          >
            {RANGES.map((value) => (
              <option key={value} value={value}>
                {rangeName(value)}
              </option>
            ))}
          </select>
          <select
            className={selectClass}
            aria-label={m.traffic_scope_label()}
            value={search.scope}
            onChange={(e) =>
              onSearchChange({ scope: e.currentTarget.value as TrafficScope })
            }
          >
            {(['all', 'active', 'closed'] as const).map((value) => (
              <option key={value} value={value}>
                {scopeLabels[value]()}
              </option>
            ))}
          </select>
          <select
            className={selectClass}
            aria-label={m.traffic_metric_label()}
            value={search.metric}
            onChange={(e) =>
              onSearchChange({
                metric: e.currentTarget.value as TrafficSearch['metric'],
              })
            }
          >
            <option value="bytes">{m.traffic_metric_bytes()}</option>
            <option value="connections">
              {m.traffic_metric_connections()}
            </option>
          </select>
          <Button
            variant={search.view === 'overview' ? 'flat' : 'basic'}
            onClick={() => onSearchChange({ view: 'overview' })}
          >
            {m.traffic_overview()}
          </Button>
          <Button
            variant={search.view === 'flow' ? 'flat' : 'basic'}
            onClick={() => onSearchChange({ view: 'flow' })}
          >
            {m.topology_flow()}
          </Button>
          <Button variant="basic" onClick={() => void result.refetch()}>
            {m.webui_refresh()}
          </Button>
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={paused}
              onChange={(e) => setPaused(e.currentTarget.checked)}
            />
            {m.webui_pause_refresh()}
          </label>
        </div>
        {search.filters.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {search.filters.map((filter) => (
              <Button
                key={filter.d}
                variant="basic"
                onClick={() =>
                  onSearchChange({
                    filters: search.filters.filter(
                      (item) => item.d !== filter.d,
                    ),
                  })
                }
              >
                {dimensionName(filter.d)}: {usageLabel(filter.d, filter.v).text}{' '}
                ×
              </Button>
            ))}
            <Button
              variant="basic"
              onClick={() => onSearchChange({ filters: [] })}
            >
              {m.common_clear()}
            </Button>
          </div>
        )}
        <QueryValue query={result}>
          {(data) => (
            <>
              <StatCards report={data} />
              {empty ? (
                <BrowserMessage>{m.traffic_empty()}</BrowserMessage>
              ) : (
                <>
                  {search.view === 'flow' && (
                    <Card className="space-y-3 overflow-hidden p-3">
                      <select
                        aria-label={m.topology_flow()}
                        className={selectClass}
                        value={search.layers ?? DEFAULT_TEMPLATE}
                        onChange={(e) =>
                          onSearchChange({
                            layers: e.currentTarget
                              .value as TrafficSearch['layers'],
                          })
                        }
                      >
                        {TEMPLATES.map((value) => (
                          <option key={value} value={value}>
                            {LAYER_TEMPLATES[value]
                              .map(dimensionName)
                              .join(' → ')}
                          </option>
                        ))}
                      </select>
                      {data.topology && (
                        <div className="h-[min(55vh,600px)] min-h-80 overflow-auto">
                          <Sankey layers={layers} topology={data.topology} />
                        </div>
                      )}
                    </Card>
                  )}
                  <div className="grid grid-cols-1 gap-3 @2xl:grid-cols-2 @5xl:grid-cols-3">
                    {RANKINGS.map(({ dimension, icon, title }) => {
                      const ranking = data.rankings.find(
                        (item) => item.dimension === dimension,
                      );
                      return ranking ? (
                        <RankingCard
                          key={dimension}
                          icon={icon}
                          title={title()}
                          ranking={ranking}
                          allowViewAll={canCall('query_traffic_usage')}
                        />
                      ) : null;
                    })}
                  </div>
                </>
              )}
            </>
          )}
        </QueryValue>
      </div>
    </TrafficPageContext.Provider>
  );
}
