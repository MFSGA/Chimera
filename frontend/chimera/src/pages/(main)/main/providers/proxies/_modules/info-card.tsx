import { useLockFn } from '@chimera/hooks';
import type { ClashProxiesProviderQueryItem } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { Card, CardContent, CardFooter, CardHeader } from '@chimera/ui/card';
import { ItemGroup } from '@chimera/ui/item-group';
import * as m from '@/paraglide/messages';
import { getLocale } from '@/paraglide/runtime';
import { formatRelativeTime } from '@/utils/date';
import { InfoItem } from '../../_modules/info-item';
import { useProviderGroup } from '../../_modules/provider-batch';
import { useProxiesProviderHealthcheck } from '../../_modules/use-proxies-provider-healthcheck';
import { useProxiesProviderUpdate } from '../../_modules/use-proxies-provider-update';

export const InfoCard = ({ data }: { data: ClashProxiesProviderQueryItem }) => {
  const group = useProviderGroup('retryProvider');
  const blockTask = useProxiesProviderUpdate(data);
  const healthcheckTask = useProxiesProviderHealthcheck(data);

  const handleRefreshClick = useLockFn(async () => {
    try {
      await group.updateMember(data.name, blockTask.execute);
    } catch {
      // Single-item errors use the native dialog. Sibling errors stay on the list.
    }
  });
  const handleHealthcheckClick = useLockFn(async () => {
    try {
      await healthcheckTask.execute();
    } catch {
      // A failed native health check must not be misreported as successful.
    }
  });

  return (
    <Card
      variant="raised"
      className="bg-surface-container-high dark:bg-surface-container-high rounded-extra-large [box-shadow:none]"
      data-slot="providers-proxy-info-card"
    >
      <CardHeader className="pb-2">{m.providers_info_title()}</CardHeader>

      <CardContent className="py-2 last:pb-4">
        <div
          className="text-4xl font-bold tracking-tight"
          data-slot="providers-proxy-count"
          data-provider-name={data.name}
        >
          {m.providers_proxies_proxy_count_label({
            count: data.proxyCount.toLocaleString(getLocale()),
          })}
        </div>

        <ItemGroup>
          <InfoItem label={m.providers_info_type_label()}>
            {data.vehicleType}/{data.type}
          </InfoItem>

          <InfoItem label={m.providers_info_updated_label()}>
            <span data-slot="providers-detail-updated-at">
              {formatRelativeTime(data.updatedAt, Date.now(), getLocale())}
            </span>
          </InfoItem>
        </ItemGroup>
        {healthcheckTask.profile.isError && (
          <div role="alert">
            <p>{m.dashboard_widget_subscription_quota_load_failed()}</p>
            <button
              type="button"
              className="underline"
              onClick={() => void healthcheckTask.profile.refetch()}
            >
              {m.webui_retry()}
            </button>
          </div>
        )}
        {healthcheckTask.isError && (
          <p data-slot="provider-health-error" className="text-error text-sm">
            {m.providers_healthcheck_failed_message({ name: data.name })}
          </p>
        )}
      </CardContent>

      {/* The footer lays its children out in reverse, so the main action is first. */}
      <CardFooter className="gap-2 pt-2">
        <Button
          variant="flat"
          onClick={handleRefreshClick}
          loading={blockTask.isPending}
          disabled={healthcheckTask.isPending || group.task.isPending}
          data-slot="providers-detail-update"
          data-error={String(blockTask.isError)}
        >
          {m.providers_update_provider()}
        </Button>

        <Button
          variant="tonal"
          data-slot="providers-detail-healthcheck"
          disabled={
            blockTask.isPending ||
            !healthcheckTask.profile.isSuccess ||
            healthcheckTask.profile.isFetching
          }
          data-error={String(healthcheckTask.isError)}
          onClick={handleHealthcheckClick}
          loading={healthcheckTask.isPending}
        >
          {m.providers_healthcheck_provider()}
        </Button>
      </CardFooter>
    </Card>
  );
};
