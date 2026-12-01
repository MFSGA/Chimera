import {
  mutations,
  queries,
  useSetting,
  type ReleaseChannel,
} from '@chimera/interface';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@chimera/ui/dropdown-menu';
import { useMutation, useQuery } from '@tanstack/react-query';
import ArrowForwardIosRounded from '~icons/material-symbols/arrow-forward-ios-rounded';
import { useChimeraUpdate } from '@/components/providers/chimera-update-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

export default function ReleaseChannelPreference() {
  const { isBusy, isSupported, isLoading, loadError } = useChimeraUpdate();
  const setting = useSetting('release_channel');
  const query = useQuery({
    ...queries.getReleaseChannel(),
    enabled: isSupported,
  });
  const mutation = useMutation(mutations.setReleaseChannel);
  const releaseChannel = query.data?.current;
  const isChannelLocked = query.data?.installed === 'nightly';
  const labels: Record<ReleaseChannel, string> = {
    stable: m.settings_about_update_channel_stable(),
    beta: m.settings_about_update_channel_beta(),
    nightly: m.settings_about_update_channel_nightly(),
  };
  const notices: Partial<Record<ReleaseChannel, string>> = {
    stable: m.release_channel_stable_notice(),
    nightly: m.settings_about_update_release_channel_nightly_locked(),
  };
  const handleChange = useLockFn(async (channel: ReleaseChannel) => {
    try {
      if (
        !isSupported ||
        Boolean(loadError) ||
        isBusy ||
        isLoading ||
        isChannelLocked ||
        !releaseChannel ||
        releaseChannel === channel
      ) {
        return;
      }
      await mutation.mutateAsync(channel);
      await Promise.all([setting.refetch(), query.refetch()]);
    } catch (error) {
      message(formatError(error), { kind: 'error' });
    }
  });

  return (
    <DropdownMenu align="end">
      <DropdownMenuTrigger asChild>
        <button
          data-slot="about-release-channel-preference"
          aria-label={m.settings_about_update_release_channel()}
          disabled={
            !isSupported ||
            Boolean(loadError) ||
            isLoading ||
            !releaseChannel ||
            isChannelLocked ||
            isBusy ||
            mutation.isPending
          }
          type="button"
          className="bg-surface-variant/30 dark:bg-surface-variant/10 hover:bg-surface-variant/50 flex h-16 w-full cursor-pointer items-center justify-between gap-2 rounded-[20px] p-4 text-left transition-colors disabled:cursor-not-allowed disabled:opacity-60"
        >
          <div className="flex min-w-0 flex-col gap-0.5">
            <span>{m.settings_about_channel_title()}</span>

            <span className="text-on-surface-variant truncate text-xs">
              {isChannelLocked
                ? notices.nightly
                : releaseChannel
                  ? labels[releaseChannel]
                  : null}
            </span>
          </div>

          <ArrowForwardIosRounded className="shrink-0" />
        </button>
      </DropdownMenuTrigger>

      <DropdownMenuContent>
        {(Object.keys(labels) as ReleaseChannel[]).map((channel) => (
          <DropdownMenuCheckboxItem
            key={channel}
            data-channel={channel}
            disabled={
              !isSupported ||
              Boolean(loadError) ||
              isBusy ||
              isLoading ||
              isChannelLocked ||
              mutation.isPending
            }
            checked={releaseChannel === channel}
            onSelect={() => handleChange(channel)}
          >
            <span className="flex flex-col gap-0.5">
              <span>{labels[channel]}</span>
              {notices[channel] && (
                <span className="text-on-surface-variant text-xs">
                  {notices[channel]}
                </span>
              )}
            </span>
          </DropdownMenuCheckboxItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
