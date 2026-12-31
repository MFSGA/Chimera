import {
  hasNewerCoreVersion,
  type ClashCore_Serialize as ClashCore,
  type ClashCoresDetail,
} from '@chimera/interface';
import { Skeleton } from '@chimera/ui/skeleton';
import { cn } from '@chimera/utils';
import ArrowForwardRounded from '~icons/material-symbols/arrow-forward-rounded';
import { m } from '@/paraglide/messages';
import { coreBlockMessage } from '@/utils/core-compatibility';

export function CoreVersion({
  core,
  item,
  isLoading,
  updaterStateLabel,
  skeletonClassName,
}: {
  core?: ClashCore | null;
  item?: ClashCoresDetail | null;
  isLoading: boolean;
  updaterStateLabel: string | null;
  skeletonClassName: string;
}) {
  if (updaterStateLabel) {
    return <span className="text-ok font-medium">{updaterStateLabel}</span>;
  }

  if (isLoading) {
    return (
      <>
        <Skeleton
          variant="rounded"
          className={cn('inline-block h-4', skeletonClassName)}
          data-slot="core-manager-skeleton"
        />
        <span className="sr-only">
          {m.settings_clash_core_manager_card_loading()}
        </span>
      </>
    );
  }

  if (
    item?.slot?.source === 'invalid' ||
    (!item?.slot && item?.versionReadError)
  ) {
    return (
      <span className="text-error">
        {m.settings_clash_core_manager_card_version_read_error()}
      </span>
    );
  }

  if (item?.slot?.blocked) {
    return (
      <span className="text-error">
        {item.slot.version} {coreBlockMessage(item.slot.blocked)}
      </span>
    );
  }

  const source =
    item?.slot?.source === 'managed'
      ? m.settings_clash_core_manager_managed()
      : item?.slot?.source === 'bundled'
        ? m.settings_clash_core_manager_bundled()
        : item?.slot?.source === 'external'
          ? m.settings_clash_core_manager_external()
          : null;
  const version = (
    <span>
      {item?.slot?.version ?? item?.currentVersion}
      {source && <span className="ml-1 text-xs opacity-70">{source}</span>}
    </span>
  );

  if (
    hasNewerCoreVersion(
      core ?? undefined,
      item?.slot?.version ?? item?.currentVersion,
      item?.latestVersion,
    )
  ) {
    return (
      <span className="inline-flex flex-wrap items-center gap-x-1.5 gap-y-0.5 tabular-nums">
        {version}

        <ArrowForwardRounded
          className="size-3.5 shrink-0 opacity-70"
          aria-hidden
        />

        <span className="text-ok font-semibold">{item?.latestVersion}</span>
      </span>
    );
  }

  return version;
}
