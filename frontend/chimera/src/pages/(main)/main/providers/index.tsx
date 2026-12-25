import {
  useClashProxiesProvider,
  useClashRulesProvider,
  useUpdateClashProxiesProvider,
  useUpdateClashRulesProvider,
  type ClashProxiesProviderQueryItem,
  type ClashRulesProviderQueryItem,
} from '@chimera/interface';
import { cn } from '@chimera/ui';
import { Button } from '@chimera/ui/button';
import { EmptyState } from '@chimera/ui/empty-state';
import { createFileRoute, Link } from '@tanstack/react-router';
import RefreshRounded from '~icons/material-symbols/refresh-rounded';
import type { PropsWithChildren } from 'react';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import {
  BatchSummary,
  ProviderCardFooter,
  useProviderBatch,
} from './_modules/provider-batch';
import {
  ProxyProviderSummary,
  RuleProviderSummary,
} from './_modules/provider-summary';
import { useProxiesProviderUpdate } from './_modules/use-proxies-provider-update';
import { useRulesProviderUpdate } from './_modules/use-rules-provider-update';

export const Route = createFileRoute('/(main)/main/providers/')({
  component: RouteComponent,
});

const ProviderCard = ({ children }: PropsWithChildren) => (
  <div className="bg-on-background/3 dark:bg-surface hover:bg-surface-variant/30 flex min-w-0 flex-col justify-between gap-2 rounded-2xl p-3 transition-colors motion-reduce:transition-none">
    {children}
  </div>
);

const Group = ({ children }: PropsWithChildren) => {
  return (
    <div className="flex flex-col gap-1" data-slot="providers-group">
      {children}
    </div>
  );
};

const GroupTitle = ({ children }: PropsWithChildren) => {
  return (
    <div
      className={cn(
        'sticky top-0 z-10 pl-1 text-lg font-semibold',
        'text-secondary bg-mixed-background flex h-16 items-center justify-between',
      )}
      data-slot="providers-group-title"
    >
      {children}
    </div>
  );
};

const GroupContent = ({ children }: PropsWithChildren) => {
  return (
    <div
      className="grid grid-cols-2 gap-2 sm:grid-cols-3 md:grid-cols-4"
      data-slot="providers-group-content"
    >
      {children}
    </div>
  );
};

const Proxies = ({
  data,
  batch,
}: {
  data: ClashProxiesProviderQueryItem;
  batch: ReturnType<typeof useProviderBatch>;
}) => {
  const blockTask = useProxiesProviderUpdate(data);

  const handleClick = useLockFn(async () => {
    try {
      await blockTask.execute();
    } catch {
      // The provider action already displayed its failure notification.
    }
  });

  return (
    <ProviderCard>
      <Link
        to="/main/providers/proxies/$key"
        params={{ key: data.name }}
        className="flex flex-1 flex-col gap-2"
      >
        <ProxyProviderSummary data={data} />
        <span
          className="bg-surface-variant text-secondary self-start rounded-full px-2 py-1 text-[10px]"
          data-slot="providers-proxy-count"
          data-provider-name={data.name}
        >
          {m.providers_proxies_proxy_count_label({ count: data.proxyCount })}
        </span>
      </Link>
      <ProviderCardFooter
        name={data.name}
        batch={batch}
        onRefresh={handleClick}
        loading={blockTask.isPending}
        error={blockTask.isError}
      />
    </ProviderCard>
  );
};

const Rules = ({
  data,
  batch,
}: {
  data: ClashRulesProviderQueryItem;
  batch: ReturnType<typeof useProviderBatch>;
}) => {
  const blockTask = useRulesProviderUpdate(data);

  const handleClick = useLockFn(async () => {
    try {
      await blockTask.execute();
    } catch {
      // The provider action already displayed its failure notification.
    }
  });

  return (
    <ProviderCard>
      <Link
        to="/main/providers/rules/$key"
        params={{ key: data.name }}
        className="flex flex-1 flex-col gap-2"
      >
        <RuleProviderSummary data={data} />
        <span
          className="bg-surface-variant text-secondary self-start rounded-full px-2 py-1 text-[10px]"
          data-slot="providers-rule-count"
          data-provider-name={data.name}
        >
          {m.providers_rules_rule_count_label({ count: data.ruleCount ?? 0 })}
        </span>
      </Link>
      <ProviderCardFooter
        name={data.name}
        batch={batch}
        onRefresh={handleClick}
        loading={blockTask.isPending}
        error={blockTask.isError}
      />
    </ProviderCard>
  );
};

function RouteComponent() {
  const proxiesProvider = useClashProxiesProvider();

  const proxies = proxiesProvider.data
    ? Object.entries(proxiesProvider.data)
    : null;

  const updateProxies = useUpdateClashProxiesProvider();

  const proxiesBatch = useProviderBatch(
    'retryProvider',
    proxies?.map(([, data]) => data.name) ?? [],
    (name) => updateProxies.mutateAsync(name),
  );

  const rulesProvider = useClashRulesProvider();

  const rules = rulesProvider.data ? Object.entries(rulesProvider.data) : null;

  const updateRules = useUpdateClashRulesProvider();

  const rulesBatch = useProviderBatch(
    'retryRule',
    rules?.map(([, data]) => data.name) ?? [],
    (name) => updateRules.mutateAsync(name),
  );

  return (
    <div
      className="flex flex-col gap-4 p-4 pt-0"
      data-slot="providers-sections"
    >
      <Group>
        <GroupTitle>
          <span>{m.providers_proxies_title()}</span>

          <Button
            icon
            onClick={() => proxiesBatch.execute()}
            disabled={proxiesBatch.busy}
            loading={proxiesBatch.pending}
            data-slot="providers-update-all-proxies"
            data-error={String(proxiesBatch.parent?.status === 'failed')}
            data-loading={String(proxiesBatch.pending)}
            aria-label={m.providers_proxies_title()}
          >
            <RefreshRounded />
          </Button>
        </GroupTitle>

        <BatchSummary batch={proxiesBatch} />
        {proxies && proxies.length ? (
          <GroupContent>
            {proxies.map(([key, data]) => (
              <Proxies key={key} data={data} batch={proxiesBatch} />
            ))}
          </GroupContent>
        ) : (
          <EmptyState
            className="min-h-40"
            message={m.providers_no_proxies_message()}
          />
        )}
      </Group>

      <Group>
        <GroupTitle>
          <span>{m.providers_rules_title()}</span>

          <Button
            icon
            onClick={() => rulesBatch.execute()}
            disabled={rulesBatch.busy}
            loading={rulesBatch.pending}
            data-slot="providers-update-all-rules"
            data-error={String(rulesBatch.parent?.status === 'failed')}
            data-loading={String(rulesBatch.pending)}
            aria-label={m.providers_rules_title()}
          >
            <RefreshRounded />
          </Button>
        </GroupTitle>

        <BatchSummary batch={rulesBatch} />
        {rules && rules.length ? (
          <GroupContent>
            {rules.map(([key, data]) => (
              <Rules key={key} data={data} batch={rulesBatch} />
            ))}
          </GroupContent>
        ) : (
          <EmptyState
            className="min-h-40"
            message={m.providers_no_rules_message()}
          />
        )}
      </Group>
    </div>
  );
}
