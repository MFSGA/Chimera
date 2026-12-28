import type { ClashProxiesProviderQueryItem } from '@chimera/interface';
import { Card, CardContent, CardHeader } from '@chimera/ui/card';
import { ItemGroup } from '@chimera/ui/item-group';
import { LinearProgress } from '@chimera/ui/progress';
import { subscriptionExpiryTimestamp } from '@/components/widgets/dashboard-daily-utils';
import * as m from '@/paraglide/messages';
import { getLocale } from '@/paraglide/runtime';
import { formatDate, formatRelativeTime } from '@/utils/date';
import { formatBytes } from '@/utils/format-bytes';
import { InfoItem } from '../../_modules/info-item';
import { useProxiesSubscription } from '../../_modules/use-proxies-subscription';

export const SubscriptionCard = ({
  data,
}: {
  data: ClashProxiesProviderQueryItem;
}) => {
  const {
    progress,
    total,
    used,
    upload,
    download,
    expire,
    hasSubscriptionInfo,
  } = useProxiesSubscription(data);

  if (!hasSubscriptionInfo) {
    return null;
  }

  const expiry = subscriptionExpiryTimestamp(expire);

  return (
    <Card
      variant="raised"
      className="bg-surface-container-high dark:bg-surface-container-high rounded-extra-large [box-shadow:none]"
      data-slot="providers-subscription-card"
    >
      <CardHeader className="pb-2">
        {m.providers_subscription_title()}
      </CardHeader>

      <CardContent className="py-2 last:pb-4">
        <div className="text-4xl font-bold tracking-tight">
          {progress.toFixed(2)}%
        </div>

        <div className="flex flex-col gap-2">
          <LinearProgress value={progress} />

          <div className="flex items-center justify-between text-sm font-semibold">
            <div>{formatBytes(used)}</div>

            <div className="text-on-surface-variant">{formatBytes(total)}</div>
          </div>
        </div>

        <ItemGroup>
          <InfoItem label={m.providers_subscription_upload_label()}>
            {formatBytes(upload)}
          </InfoItem>

          <InfoItem label={m.providers_subscription_download_label()}>
            {formatBytes(download)}
          </InfoItem>

          <InfoItem label={m.providers_subscription_expire_label()}>
            {expiry
              ? `${formatDate(expiry).slice(0, 10)} · ${formatRelativeTime(
                  expiry,
                  Date.now(),
                  getLocale(),
                )}`
              : m.dashboard_widget_subscription_quota_expiry_unknown()}
          </InfoItem>
        </ItemGroup>
      </CardContent>
    </Card>
  );
};
