import { useProfile, type ProfileQueryResultItem } from '@chimera/interface';
import { ask } from '@tauri-apps/plugin-dialog';
import { useBlockTask } from '@/components/providers/block-task-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { profileMessage, reportProfileError } from '@/utils/profile-message';

export const useDeleteProfile = (
  profile: ProfileQueryResultItem,
  options?: {
    description?: string;
    onSuccess?: () => void | Promise<void>;
  },
) => {
  const { query, drop } = useProfile();

  const blockTask = useBlockTask(`delete-profile-${profile.uid}`, () =>
    drop.mutateAsync(profile.uid),
  );

  const handleClick = useLockFn(async () => {
    const answer = await ask(
      options?.description ?? m.profile_delete_description(),
      { title: m.profile_delete_title(), kind: 'warning' },
    ).catch(async (error: unknown) => {
      await profileMessage(formatError(error), {
        title: m.profile_delete_title(),
        kind: 'error',
      });
      return false;
    });
    if (!answer) return;
    try {
      await blockTask.execute();
    } catch (error) {
      await reportProfileError(
        error,
        `${m.profile_delete_failed()}\n${formatError(error)}`,
        query.refetch,
      );
      return;
    }

    // Navigation can fail after the delete has already committed.
    try {
      await options?.onSuccess?.();
    } catch (error) {
      await profileMessage(
        m.profile_deleted_navigation_failed({ error: formatError(error) }),
        {
          title: m.profile_delete_title(),
          kind: 'warning',
        },
      );
    }
  });

  return { handleClick, isPending: blockTask.isPending };
};
