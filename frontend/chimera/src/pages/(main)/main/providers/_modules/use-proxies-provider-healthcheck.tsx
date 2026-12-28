/** Provider-wide Clash healthcheck through the instance-bound Service/Local API. */
import {
  currentProfileUid,
  useCurrentProfileUidQuery,
  useHealthcheckClashProxiesProvider,
  type ClashProxiesProviderQueryItem,
} from '@chimera/interface';
import { useQueryClient } from '@tanstack/react-query';
import { useBlockTask } from '@/components/providers/block-task-provider';
import * as m from '@/paraglide/messages';
import { message } from '@/utils/notification';
import { runProviderAction } from './provider-action';

export const useProxiesProviderHealthcheck = (
  data: ClashProxiesProviderQueryItem,
) => {
  const healthcheck = useHealthcheckClashProxiesProvider();
  const queryClient = useQueryClient();
  const profile = useCurrentProfileUidQuery();
  const identity = JSON.stringify([profile.data, data.name]);
  const task = useBlockTask(`healthcheck-proxies-provider-${identity}`, () =>
    runProviderAction(
      () => healthcheck.mutateAsync(data.name),
      async (error) => {
        // Keep the original task failed, but never show its dialog in a new profile.
        if (currentProfileUid(queryClient) !== profile.data) return;
        console.error('Failed to healthcheck proxies provider', error);
        await message(
          m.providers_healthcheck_failed_message({ name: data.name }),
          {
            title: 'Error',
            kind: 'error',
          },
        );
      },
    ),
  );
  return { ...task, profile };
};
