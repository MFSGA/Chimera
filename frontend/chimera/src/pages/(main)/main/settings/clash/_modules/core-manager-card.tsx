import {
  canUpdateCoreVersion,
  hasNewerCoreVersion,
  useClashConnections,
  useClashCores,
  useCoreActorStatus,
  useSetting,
  type ClashCore_Serialize,
  type ClashCoresDetail,
  type UpdaterSummary,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { CircularProgress } from '@chimera/ui/progress';
import { Skeleton } from '@chimera/ui/skeleton';
import TextMarquee from '@chimera/ui/text-marquee';
import { Tooltip, TooltipContent, TooltipTrigger } from '@chimera/ui/tooltip';
import { cn } from '@chimera/utils';
import ArrowRightAltRounded from '~icons/material-symbols/arrow-right-alt-rounded';
import DeployedCodeUpdateOutlineRounded from '~icons/material-symbols/deployed-code-update-outline-rounded';
import RestartAltRounded from '~icons/material-symbols/restart-alt-rounded';
import { AnimatePresence, motion } from 'motion/react';
import { useState } from 'react';
import {
  run,
  useCoreUpdateProgress,
} from '@/components/activity/bridges/core-download';
import {
  useBlockTask,
  useBlockTaskContext,
} from '@/components/providers/block-task-provider';
import {
  SettingsCard,
  SettingsCardContent,
  SettingsCardFooter,
} from '@/components/settings/settings-card';
import { OS } from '@/consts';
import {
  getRoutedCoreStatusMessage,
  isCoreLifecycleTransitioning,
} from '@/features/dashboard/core-service-status';
import useCoreIcon from '@/hooks/use-core-icon';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

function useCoreUpdateTask(
  core?: ClashCore_Serialize | null,
  item?: ClashCoresDetail | null,
) {
  const api = useClashCores();
  const [updater, setUpdater] = useState<UpdaterSummary>();

  const task = useBlockTask(`core-manager-update-${core}`, async () => {
    try {
      if (!core) return;
      setUpdater(undefined);
      await run({ core, api }, setUpdater);

      message(m.settings_clash_core_update_success() + (item?.name ?? ''), {
        kind: 'info',
        title: m.common_success(),
      });
    } catch (error) {
      message(`${m.settings_clash_core_update_failed()}${formatError(error)}`, {
        kind: 'error',
        title: m.common_error(),
      });
    }
  });

  const { progress, stateLabel } = useCoreUpdateProgress(
    updater,
    task.isPending,
  );

  return { task, progress, stateLabel };
}

function UpdateProgressBar({
  isPending,
  progress,
}: {
  isPending: boolean;
  progress: number;
}) {
  if (!isPending) {
    return null;
  }

  return (
    <motion.div
      className="bg-primary/10 absolute inset-0 origin-left"
      data-slot="core-manager-update-progress"
      initial={{ scaleX: 0 }}
      animate={{ scaleX: progress / 100 }}
      transition={{ duration: 0.3, ease: 'easeOut' }}
    />
  );
}

const CoreVersion = ({
  core,
  item,
  isLoading,
  updaterStateLabel,
  skeletonClassName,
}: {
  core?: ClashCore_Serialize | null;
  item?: ClashCoresDetail | null;
  isLoading: boolean;
  updaterStateLabel: string | null;
  skeletonClassName: string;
}) => {
  if (updaterStateLabel) {
    return <span className="text-ok">{updaterStateLabel}</span>;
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

  if (item?.versionReadError) {
    return (
      <span className="text-error">
        {m.settings_clash_core_manager_card_version_read_error()}
      </span>
    );
  }

  if (
    hasNewerCoreVersion(
      core ?? undefined,
      item?.currentVersion,
      item?.latestVersion,
    )
  ) {
    return (
      <span className="inline-flex flex-wrap items-center gap-x-1">
        <span>{item?.currentVersion}</span>
        <ArrowRightAltRounded />
        <span className="text-ok">{item?.latestVersion}</span>
      </span>
    );
  }

  return item?.currentVersion;
};

function CoreItem({
  core,
  item,
  onClick,
  disabled,
  isLoading,
}: {
  core: ClashCore_Serialize;
  item: ClashCoresDetail;
  onClick: (core: ClashCore_Serialize) => void;
  disabled: boolean;
  isLoading: boolean;
}) {
  const { value: currentCore } = useSetting('core');
  const icon = useCoreIcon(core);
  const isSelected = core === currentCore;
  // The current core is updated from the current-core panel above the list.
  const canUpdate =
    !isSelected &&
    canUpdateCoreVersion(
      core,
      item.currentVersion,
      item.latestVersion,
      item.versionReadError,
    );
  const updateActionLabel = item.versionReadError
    ? m.settings_clash_core_manager_card_reinstall_core()
    : m.settings_clash_core_manager_card_click_to_update();

  const {
    task: updateCoreTask,
    progress,
    stateLabel: updaterStateLabel,
  } = useCoreUpdateTask(core, item);

  return (
    <Button
      variant={isSelected ? 'raised' : 'basic'}
      data-selected={isSelected}
      data-downloading={updateCoreTask.isPending}
      data-slot="core-manager-item"
      disabled={disabled}
      className={cn(
        'relative h-auto w-full min-w-0 overflow-hidden rounded-2xl p-2 text-left',
        'flex items-center gap-2',
      )}
      onClick={() => {
        if (!disabled && !updateCoreTask.isPending) {
          onClick(core);
        }
      }}
    >
      <UpdateProgressBar
        isPending={updateCoreTask.isPending}
        progress={progress}
      />

      <div className="relative size-12 shrink-0">
        <img className="size-full" src={icon} alt={item.name} />
      </div>

      <div className="relative flex min-w-0 flex-1 flex-col gap-1">
        <TextMarquee>{item.name}</TextMarquee>

        <TextMarquee className="text-sm">
          <CoreVersion
            core={core}
            item={item}
            isLoading={isLoading}
            updaterStateLabel={updaterStateLabel}
            skeletonClassName="w-24"
          />
        </TextMarquee>
      </div>

      {canUpdate && (
        <div className="m-2">
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                className="size-8"
                variant="stroked"
                icon
                aria-label={updateActionLabel}
                onClick={(event) => {
                  event.preventDefault();
                  event.stopPropagation();
                  void updateCoreTask.execute();
                }}
                loading={updateCoreTask.isPending}
                disabled={disabled}
                asChild
              >
                <span>
                  <DeployedCodeUpdateOutlineRounded />
                </span>
              </Button>
            </TooltipTrigger>

            <TooltipContent>{updateActionLabel}</TooltipContent>
          </Tooltip>
        </div>
      )}
    </Button>
  );
}

export default function CoreManagerCard() {
  const {
    query: clashCores,
    upsert: switchCore,
    restartSidecar,
    fetchRemote,
  } = useClashCores();
  const { deleteConnections } = useClashConnections();
  const coreActorStatus = useCoreActorStatus();
  const actorTransition = isCoreLifecycleTransitioning(coreActorStatus.data);
  const { value: currentCoreKey } = useSetting('core');
  const currentCoreIcon = useCoreIcon(currentCoreKey);
  const currentCore = currentCoreKey && clashCores.data?.[currentCoreKey];

  const switchCoreTask = useBlockTask(
    'core-manager-switch',
    async (core: ClashCore_Serialize) => {
      try {
        try {
          await deleteConnections.mutateAsync(undefined);
        } catch (error) {
          console.error(error);
        }

        await switchCore.mutateAsync(core);

        message(m.settings_clash_core_manager_card_loading_success(), {
          kind: 'info',
          title: m.common_success(),
        });
      } catch (error) {
        message(
          `${m.settings_clash_core_manager_card_loading_error()}\n${formatError(error)}`,
          {
            kind: 'error',
            title: m.common_error(),
          },
        );
      }
    },
  );

  const restartSidecarTask = useBlockTask(
    'core-manager-restart-sidecar',
    async () => {
      try {
        await restartSidecar();
        message(m.settings_clash_core_manager_card_restart_sidecar_success(), {
          kind: 'info',
          title: m.common_success(),
        });
      } catch (error) {
        message(
          `${m.settings_clash_core_manager_card_restart_sidecar_error()}\n${formatError(error)}`,
          {
            kind: 'error',
            title: m.common_error(),
          },
        );
      }
    },
  );

  const handleFetchRemote = useLockFn(async () => {
    try {
      await fetchRemote.mutateAsync();
    } catch (error) {
      message(
        `${m.settings_clash_core_fetch_failed()}\n${formatError(error)}`,
        {
          kind: 'error',
          title: m.common_error(),
        },
      );
    }
  });

  const { tasks } = useBlockTaskContext();
  const isOperating = Object.values(tasks).some(
    (task) => task.status === 'pending' && task.id.startsWith('core-manager-'),
  );
  const isLocked =
    isOperating ||
    clashCores.isPending ||
    fetchRemote.isPending ||
    actorTransition;
  const isLoading =
    clashCores.isPending ||
    clashCores.isFetching ||
    fetchRemote.isPending ||
    switchCoreTask.isPending ||
    restartSidecarTask.isPending ||
    actorTransition;
  const canUpdate = canUpdateCoreVersion(
    currentCoreKey,
    currentCore?.currentVersion,
    currentCore?.latestVersion,
    currentCore?.versionReadError,
  );
  const updateActionLabel = currentCore?.versionReadError
    ? m.settings_clash_core_manager_card_reinstall_core()
    : m.settings_clash_core_manager_card_click_to_update();

  const currentCoreUpdate = useCoreUpdateTask(currentCoreKey, currentCore);

  return (
    <SettingsCard
      data-slot="core-manager-card"
      className="relative"
      aria-busy={isLocked}
    >
      <AnimatePresence initial={false}>
        {actorTransition && (
          <motion.div
            data-slot="core-manager-card-mask"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className={cn(
              'bg-primary/10 absolute inset-0 z-50 backdrop-blur-3xl',
              'flex flex-col items-center justify-center gap-4',
            )}
          >
            <CircularProgress className="size-12" indeterminate />
            <p>
              {actorTransition && coreActorStatus.data
                ? getRoutedCoreStatusMessage(coreActorStatus.data)
                : m.settings_clash_core_manager_card_loading()}
            </p>
          </motion.div>
        )}
      </AnimatePresence>

      <SettingsCardContent data-slot="core-manager-card-content">
        <div
          className={cn(
            'bg-surface-variant relative flex items-center gap-3 overflow-hidden rounded-2xl p-4',
          )}
          data-slot="core-manager-current"
        >
          <UpdateProgressBar
            isPending={currentCoreUpdate.task.isPending}
            progress={currentCoreUpdate.progress}
          />

          <div className="relative size-12 shrink-0">
            <img
              src={currentCoreIcon}
              alt={currentCore?.name ?? ''}
              className="size-full"
            />
          </div>

          <div className="relative min-w-0 flex-1">
            <p className="truncate font-medium">{currentCore?.name ?? '-'}</p>

            <p className="flex items-center gap-1 text-sm">
              <CoreVersion
                core={currentCoreKey}
                item={currentCore}
                isLoading={isLoading}
                updaterStateLabel={currentCoreUpdate.stateLabel}
                skeletonClassName="w-16"
              />
            </p>
          </div>

          <div className="relative mr-2 flex items-center gap-3">
            {canUpdate && (
              <Tooltip>
                <TooltipTrigger asChild>
                  <Button
                    variant="stroked"
                    icon
                    disabled={isLocked}
                    aria-label={updateActionLabel}
                    onClick={() => void currentCoreUpdate.task.execute()}
                    loading={currentCoreUpdate.task.isPending}
                  >
                    <DeployedCodeUpdateOutlineRounded className="size-5" />
                  </Button>
                </TooltipTrigger>

                <TooltipContent>{updateActionLabel}</TooltipContent>
              </Tooltip>
            )}

            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  icon
                  variant="stroked"
                  onClick={() => void restartSidecarTask.execute()}
                  loading={restartSidecarTask.isPending}
                  disabled={isLocked}
                  aria-label={m.settings_clash_core_manager_card_restart_sidecar()}
                >
                  <RestartAltRounded className="size-5" />
                </Button>
              </TooltipTrigger>

              <TooltipContent>
                {m.settings_clash_core_manager_card_restart_sidecar()}
              </TooltipContent>
            </Tooltip>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
          {Object.entries(clashCores.data ?? {}).map(([core, item]) => {
            if (core === currentCoreKey) {
              return null;
            }

            return (
              <CoreItem
                key={item.name}
                core={core as ClashCore_Serialize}
                item={item}
                disabled={isLocked}
                isLoading={isLoading}
                onClick={(nextCore) => void switchCoreTask.execute(nextCore)}
              />
            );
          })}
        </div>
      </SettingsCardContent>

      {OS !== 'linux' && (
        <SettingsCardFooter className="gap-2">
          <Button
            variant="flat"
            disabled={isLocked}
            onClick={handleFetchRemote}
            loading={fetchRemote.isPending}
          >
            {m.settings_clash_core_manager_card_fetch_remote()}
          </Button>
        </SettingsCardFooter>
      )}
    </SettingsCard>
  );
}
