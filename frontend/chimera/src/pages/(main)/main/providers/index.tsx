import { useLockFn } from '@chimera/hooks';
import {
  useClashProxiesProvider,
  useClashRulesProvider,
  useUpdateClashProxiesProvider,
  useUpdateClashRulesProvider,
  type ClashProxiesProviderQueryItem,
  type ClashRulesProviderQueryItem,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { Card, CardContent, CardFooter } from '@chimera/ui/card';
import { EmptyState } from '@chimera/ui/empty-state';
import { LinearProgress } from '@chimera/ui/progress';
import TextMarquee from '@chimera/ui/text-marquee';
import { cn } from '@chimera/utils';
import { createFileRoute, Link } from '@tanstack/react-router';
import RefreshRounded from '~icons/material-symbols/refresh-rounded';
import { cva } from 'class-variance-authority';
import type { ComponentProps, PropsWithChildren } from 'react';
import * as m from '@/paraglide/messages';
import { getLocale } from '@/paraglide/runtime';
import { formatRelativeTime } from '@/utils/date';
import { formatBytes } from '@/utils/format-bytes';
import { BatchSummary, useProviderBatch } from './_modules/provider-batch';
import { useProxiesProviderUpdate } from './_modules/use-proxies-provider-update';
import { useProxiesSubscription } from './_modules/use-proxies-subscription';
import { useRulesProviderUpdate } from './_modules/use-rules-provider-update';

export const Route = createFileRoute('/(main)/main/providers/')({
  component: RouteComponent,
});

const providerCardVariants = cva([
  'flex min-w-0 flex-col justify-between',
  'transition-colors duration-200 motion-reduce:transition-none',
  'bg-surface-container-high dark:bg-surface-container-high rounded-extra-large [box-shadow:none]',
  'hover:bg-surface-container-highest dark:hover:bg-surface-container-highest',
]);

const providerCardLinkVariants = cva([
  'flex-1 pb-0 outline-none',
  'focus-visible:outline-primary focus-visible:outline-2 focus-visible:-outline-offset-2',
]);

const ProviderCard = ({ className, ...props }: ComponentProps<typeof Card>) => {
  return (
    <Card
      variant="raised"
      className={cn(providerCardVariants(), className)}
      data-slot="providers-card"
      {...props}
    />
  );
};

const ProviderCardHeader = ({ name, type }: { name: string; type: string }) => {
  return (
    <div className="flex flex-col">
      <TextMarquee className="text-base font-semibold">{name}</TextMarquee>

      <div className="text-on-surface-variant text-xs">{type}</div>
    </div>
  );
};

const ProviderCardCount = ({ children }: PropsWithChildren) => {
  return (
    <div
      className="text-2xl font-bold tracking-tight"
      data-slot="providers-card-count"
    >
      {children}
    </div>
  );
};

const ProviderCardFooter = ({
  name,
  updatedAt,
  batch,
  onRefresh,
  loading,
  error,
}: {
  name: string;
  updatedAt: Parameters<typeof formatRelativeTime>[0];
  batch: ReturnType<typeof useProviderBatch>;
  onRefresh: () => void;
  loading: boolean;
  error: boolean;
}) => {
  const result = batch.child(name);
  const retry = result?.status === 'failed';
  // Error strings can include subscription URLs. Only display the HTTP code.
  const status = result?.detail?.match(
    /\bHTTP(?:\/\d(?:\.\d)?)?\s+([45]\d{2})\b/i,
  )?.[1];
  const action = {
    'aria-label':
      (retry ? m.activity_retry() : m.providers_update_provider()) + ' ' + name,
    'data-provider-name': name,
    'data-error': String(error),
    'data-loading': String(loading),
    loading,
    disabled: batch.pending || (!!result && batch.busy),
    onClick: () => (result ? batch.execute(name) : onRefresh()),
  };
  return (
    // Keep the timestamp outside the detail link and batch recovery beside the action.
    <CardFooter className="flex-wrap justify-between gap-2 pt-2 pl-4">
      <div className="flex flex-wrap items-center justify-end gap-2">
        {result && (
          <span
            data-slot="providers-update-result"
            data-provider-name={name}
            className={
              retry
                ? 'text-error text-xs font-medium'
                : 'text-on-surface-variant text-xs'
            }
          >
            {retry
              ? m.activity_failed()
              : result.status === 'succeeded'
                ? m.activity_done()
                : m.activity_running()}
          </span>
        )}
        {retry && status && (
          <span className="text-error text-xs">HTTP {status}</span>
        )}
        {retry ? (
          <Button
            {...action}
            variant="stroked"
            className="h-8 px-3 text-xs"
            data-slot="providers-item-retry"
          >
            {m.activity_retry()}
          </Button>
        ) : (
          <Button
            {...action}
            variant="tonal"
            icon
            data-slot="providers-item-update"
          >
            <RefreshRounded />
          </Button>
        )}
      </div>
      <div className="text-on-surface-variant text-xs">
        {formatRelativeTime(updatedAt, Date.now(), getLocale())}
      </div>
    </CardFooter>
  );
};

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
      className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,16rem),1fr))] gap-2"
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
  const { progress, total, used, hasSubscriptionInfo } =
    useProxiesSubscription(data);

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
      <CardContent className={providerCardLinkVariants()} asChild>
        <Link
          to="/main/providers/proxies/$key"
          params={{
            key: data.name,
          }}
        >
          <ProviderCardHeader
            name={data.name}
            type={`${data.vehicleType}/${data.type}`}
          />

          <ProviderCardCount>
            <span
              data-slot="providers-proxy-count"
              data-provider-name={data.name}
            >
              {m.providers_proxies_proxy_count_label({
                count: data.proxyCount.toLocaleString(getLocale()),
              })}
            </span>
          </ProviderCardCount>

          {hasSubscriptionInfo && (
            <div className="text-on-surface-variant flex flex-col gap-2 text-xs">
              <LinearProgress value={progress} />

              <TextMarquee>
                <div className="flex items-center justify-between gap-2 text-xs font-bold">
                  <div>{progress.toFixed(2)}%</div>

                  <div>
                    {formatBytes(used)} / {formatBytes(total)}
                  </div>
                </div>
              </TextMarquee>
            </div>
          )}
        </Link>
      </CardContent>

      <ProviderCardFooter
        name={data.name}
        updatedAt={data.updatedAt}
        batch={batch}
        error={blockTask.isError}
        loading={blockTask.isPending}
        onRefresh={handleClick}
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
      <CardContent className={providerCardLinkVariants()} asChild>
        <Link
          to="/main/providers/rules/$key"
          params={{
            key: data.name,
          }}
        >
          <ProviderCardHeader
            name={data.name}
            type={`${data.vehicleType}/${data.type}`}
          />

          <ProviderCardCount>
            <span
              data-slot="providers-rule-count"
              data-provider-name={data.name}
            >
              {m.providers_rules_rule_count_label({
                count: (data.ruleCount ?? 0).toLocaleString(getLocale()),
              })}
            </span>
          </ProviderCardCount>
        </Link>
      </CardContent>

      <ProviderCardFooter
        name={data.name}
        updatedAt={data.updatedAt}
        batch={batch}
        error={blockTask.isError}
        loading={blockTask.isPending}
        onRefresh={handleClick}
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
            variant="tonal"
            onClick={() => proxiesBatch.execute()}
            disabled={proxiesBatch.busy}
            loading={proxiesBatch.pending}
            data-slot="providers-update-all-proxies"
            data-error={String(proxiesBatch.parent?.status === 'failed')}
            data-loading={String(proxiesBatch.pending)}
            aria-label={
              m.providers_update_provider() + ' ' + m.providers_proxies_title()
            }
          >
            {m.providers_update_provider()}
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
            variant="tonal"
            onClick={() => rulesBatch.execute()}
            disabled={rulesBatch.busy}
            loading={rulesBatch.pending}
            data-slot="providers-update-all-rules"
            data-error={String(rulesBatch.parent?.status === 'failed')}
            data-loading={String(rulesBatch.pending)}
            aria-label={
              m.providers_update_provider() + ' ' + m.providers_rules_title()
            }
          >
            {m.providers_update_provider()}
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
