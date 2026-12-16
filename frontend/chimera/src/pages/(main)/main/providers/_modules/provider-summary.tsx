import type {
  ClashProxiesProviderQueryItem,
  ClashRulesProviderQueryItem,
} from '@chimera/interface';
import { LinearProgress } from '@chimera/ui/progress';
import TextMarquee from '@chimera/ui/text-marquee';
import { getLocale } from '@/paraglide/runtime';
import { formatRelativeTime } from '@/utils/date';
import { formatBytes } from '@/utils/format-bytes';
import { useProxiesSubscription } from './use-proxies-subscription';

export function ProxyProviderSummary({
  data,
}: {
  data: ClashProxiesProviderQueryItem;
}) {
  const { progress, total, used, hasSubscriptionInfo } =
    useProxiesSubscription(data);
  return (
    <>
      <div className="flex items-center justify-between gap-2">
        <TextMarquee className="text-sm font-medium">{data.name}</TextMarquee>

        <div className="text-xs text-nowrap text-zinc-700 dark:text-zinc-300">
          {formatRelativeTime(data.updatedAt, Date.now(), getLocale())}
        </div>
      </div>

      <div className="text-xs text-zinc-500">
        {data.vehicleType}/{data.type}
      </div>

      <div className="flex flex-1 flex-col gap-2 text-xs text-zinc-500">
        {hasSubscriptionInfo && (
          <>
            <LinearProgress value={progress} />

            <TextMarquee>
              <div className="flex items-center justify-between gap-2 text-xs font-bold">
                <div>{progress.toFixed(2)}%</div>

                <div>
                  {formatBytes(used)} / {formatBytes(total)}
                </div>
              </div>
            </TextMarquee>
          </>
        )}
      </div>
    </>
  );
}
export function RuleProviderSummary({
  data,
}: {
  data: ClashRulesProviderQueryItem;
}) {
  return (
    <>
      <div className="flex items-center justify-between gap-2">
        <TextMarquee className="text-sm font-medium">{data.name}</TextMarquee>

        <div className="text-xs text-nowrap text-zinc-700 dark:text-zinc-300">
          {formatRelativeTime(data.updatedAt, Date.now(), getLocale())}
        </div>
      </div>

      <div className="text-xs text-zinc-500">
        {data.vehicleType}/{data.type}
      </div>
    </>
  );
}
