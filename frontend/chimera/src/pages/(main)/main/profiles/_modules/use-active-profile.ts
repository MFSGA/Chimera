import {
  useCurrentProfileUid,
  useDeleteClashConnections,
  useProfile,
  type ProfileQueryResultItem,
} from '@chimera/interface';
import { useBlockTask } from '@/components/providers/block-task-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { profileMessage, reportProfileError } from '@/utils/profile-message';

export const useActiveProfile = (profile: ProfileQueryResultItem) => {
  const { query, activate } = useProfile();
  const isActive = useCurrentProfileUid() === profile.uid;
  const deleteConnections = useDeleteClashConnections();

  const blockTask = useBlockTask(`active-profile-${profile.uid}`, async () => {
    const outcome = await activate.mutateAsync(profile.uid);

    // Ref behavior: a failed connection cleanup must not report the
    // successful profile activation as a failed activation.
    try {
      await deleteConnections.mutateAsync(null);
    } catch (error) {
      console.warn('[active-profile] failed to delete connections:', error);
    }
    return outcome.status;
  });

  const handleClick = useLockFn(async () => {
    if (isActive) {
      await profileMessage(m.profile_is_active_description(), {
        title: m.profile_active_title(),
        kind: 'info',
      });
      return;
    }

    try {
      // The global mutation handler already reports degraded effects.
      if ((await blockTask.execute()) !== 'committed') return;
    } catch (error) {
      await reportProfileError(
        error,
        `${m.profile_active_title_error({ name: profile.name })}\n${formatError(error)}`,
        query.refetch,
      );
      return;
    }

    await profileMessage(
      m.profile_active_title_success({ name: profile.name }),
      {
        title: m.profile_active_title(),
        kind: 'info',
      },
    );
  });

  return { isActive, handleClick, isPending: blockTask.isPending };
};
