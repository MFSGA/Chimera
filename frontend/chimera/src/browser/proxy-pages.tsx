import {
  useClashProxiesProvider,
  useClashRules,
  useClashRulesProvider,
  useHealthcheckClashProxiesProvider,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { Card, CardContent } from '@chimera/ui/card';
import { SearchField } from '@chimera/ui/search-field';
import { useVirtualizer } from '@tanstack/react-virtual';
import { useDeferredValue, useMemo, useRef, useState } from 'react';
import { useCapabilities } from '@/components/auth/capabilities';
import {
  ProxyProviderSummary,
  RuleProviderSummary,
} from '@/pages/(main)/main/providers/_modules/provider-summary';
import {
  ProviderRules,
  ProviderRulesList,
  ProviderRulesSearch,
} from '@/pages/(main)/main/providers/rules/_modules/provider-rules-section';
import { ruleEntries } from '@/pages/(main)/main/rules/_modules/rule-entries';
import {
  RULE_ROW_HEIGHT,
  RuleRow,
} from '@/pages/(main)/main/rules/_modules/rule-row';
import * as m from '@/paraglide/messages';
import { BrowserMessage, QueryValue } from './pages';

const EMPTY_RULES: NonNullable<
  ReturnType<typeof useClashRules>['data']
>['rules'] = [];
/** Share the desktop rule rows, filtering and order; keep the scroll owner local to this route. */
export function RulesPage() {
  const { canCall } = useCapabilities();
  const query = useClashRules({ enabled: canCall('clash_api_get_rules') });
  const [search, setSearch] = useState('');
  const term = useDeferredValue(search);
  const entries = useMemo(
    () => ruleEntries(query.data?.rules ?? EMPTY_RULES, term),
    [query.data, term],
  );
  const viewport = useRef<HTMLDivElement>(null);
  const virtualizer = useVirtualizer({
    count: entries.length,
    estimateSize: () => RULE_ROW_HEIGHT,
    getScrollElement: () => viewport.current,
    getItemKey: (index) => entries[index].index,
    overscan: 10,
  });
  return (
    <div className="space-y-3">
      <SearchField
        variant="glass"
        value={search}
        onValueChange={setSearch}
        placeholder={m.rules_search_placeholder()}
        clearLabel={m.common_clear()}
      />
      <QueryValue query={query}>
        {() => (
          <Card>
            <CardContent className="p-0">
              <div className="overflow-x-auto">
                <div className="min-w-[600px]">
                  <div className="border-outline-variant text-on-surface-variant grid grid-cols-[2.5rem_minmax(0,1fr)_7rem_7rem_7rem] gap-x-3 border-b px-4 py-3 text-xs font-medium">
                    <span className="text-right">#</span>
                    <span>{m.rules_column_rule()}</span>
                    <span className="text-right">
                      {m.rules_column_connections()}
                    </span>
                    <span className="text-right">{m.rules_column_speed()}</span>
                    <span className="text-right">{m.rules_column_total()}</span>
                  </div>
                  <div
                    ref={viewport}
                    className="h-[min(64vh,640px)] overflow-y-auto"
                    data-slot="browser-rules-scroll"
                  >
                    <div
                      className="relative w-full"
                      style={{ height: virtualizer.getTotalSize() }}
                    >
                      {virtualizer.getVirtualItems().map((row) => {
                        const entry = entries[row.index];
                        return (
                          <div
                            key={row.key}
                            className="absolute inset-x-0 top-0"
                            style={{ transform: `translateY(${row.start}px)` }}
                          >
                            <RuleRow
                              index={entry.index}
                              rule={entry.rule}
                              label={entry.label}
                              search={term}
                            />
                          </div>
                        );
                      })}
                    </div>
                    {entries.length === 0 && (
                      <BrowserMessage>{m.webui_no_rules()}</BrowserMessage>
                    )}
                  </div>
                </div>
              </div>
            </CardContent>
          </Card>
        )}
      </QueryValue>
    </div>
  );
}
export function ProvidersPage() {
  const { canCall } = useCapabilities();
  const [expandedProvider, setExpandedProvider] = useState<string | null>(null);
  const canReadContent = canCall('clash_api_get_rule_provider_content');
  const proxies = useClashProxiesProvider({
    enabled: canCall('clash_api_get_providers_proxies'),
  });
  const rules = useClashRulesProvider({
    enabled: canCall('clash_api_get_providers_rules'),
  });
  const check = useHealthcheckClashProxiesProvider();
  return (
    <div className="space-y-6">
      {canCall('clash_api_get_providers_proxies') && (
        <section className="space-y-3">
          <h3 className="text-base font-medium">
            {m.providers_proxies_title()}
          </h3>
          {check.isError && (
            <BrowserMessage>
              {m.providers_healthcheck_failed_message({
                name: check.variables ?? '',
              })}
            </BrowserMessage>
          )}
          <QueryValue query={proxies}>
            {(data) =>
              Object.keys(data).length === 0 ? (
                <BrowserMessage>{m.webui_no_groups()}</BrowserMessage>
              ) : (
                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                  {Object.entries(data).map(([key, provider]) => (
                    <Card key={key}>
                      <CardContent className="flex flex-col gap-2">
                        <ProxyProviderSummary data={provider} />
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <span className="bg-surface-variant rounded-full px-2 py-1 text-xs">
                            {m.providers_proxies_proxy_count_label({
                              count: provider.proxyCount,
                            })}
                          </span>
                          {canCall('clash_api_healthcheck_proxy_provider') && (
                            <Button
                              variant="flat"
                              disabled={check.isPending}
                              onClick={() => check.mutate(provider.name)}
                            >
                              {m.providers_healthcheck_provider()}
                            </Button>
                          )}
                        </div>
                      </CardContent>
                    </Card>
                  ))}
                </div>
              )
            }
          </QueryValue>
        </section>
      )}
      {canCall('clash_api_get_providers_rules') && (
        <section className="space-y-3">
          <h3 className="text-base font-medium">{m.providers_rules_title()}</h3>
          <QueryValue query={rules}>
            {(data) =>
              Object.keys(data).length === 0 ? (
                <BrowserMessage>{m.webui_no_rules()}</BrowserMessage>
              ) : (
                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                  {Object.entries(data).map(([key, provider]) => (
                    <Card
                      key={key}
                      className={
                        canReadContent && expandedProvider === key
                          ? 'col-span-full'
                          : undefined
                      }
                    >
                      <CardContent className="flex flex-col gap-2">
                        <RuleProviderSummary data={provider} />
                        <span className="bg-surface-variant self-start rounded-full px-2 py-1 text-xs">
                          {provider.ruleCount == null
                            ? '—'
                            : m.providers_rules_rule_count_label({
                                count: provider.ruleCount,
                              })}
                        </span>
                        {canReadContent && (
                          <Button
                            variant="tonal"
                            aria-label={`${m.providers_rules_contents_title()} · ${key}`}
                            aria-expanded={expandedProvider === key}
                            onClick={() =>
                              setExpandedProvider(
                                expandedProvider === key ? null : key,
                              )
                            }
                          >
                            {m.providers_rules_contents_title()}
                          </Button>
                        )}
                        {canReadContent && expandedProvider === key && (
                          <ProviderRules provider={key}>
                            <div className="flex h-[min(60dvh,36rem)] min-w-0 flex-col gap-2">
                              <ProviderRulesSearch />
                              <ProviderRulesList layout="pane" />
                            </div>
                          </ProviderRules>
                        )}
                      </CardContent>
                    </Card>
                  ))}
                </div>
              )
            }
          </QueryValue>
        </section>
      )}
    </div>
  );
}
