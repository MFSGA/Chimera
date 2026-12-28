import {
  CHIMERA_SETTING_QUERY_KEY,
  CLASH_CORE_STATUS_QUERY_KEY,
  CORE_ACTOR_STATUS_QUERY_KEY,
  serviceModeMutationKey,
  serviceOperationMutationKey,
  systemServiceQueryOptions,
} from '@chimera/interface';
import {
  useIsMutating,
  useMutation,
  useQueryClient,
} from '@tanstack/react-query';

const serviceOperations = { mutationKey: serviceOperationMutationKey };

// The service card and the mode switch share one pending state and refresh
// both authorities, even if a command failed after a partial transition.
export function useServiceOperation<T>(
  operation: (input: T) => Promise<void>,
  kind: 'service' | 'mode' = 'service',
) {
  const client = useQueryClient();
  const pending = useIsMutating(serviceOperations) > 0;
  const mutation = useMutation({
    mutationKey:
      kind === 'mode' ? serviceModeMutationKey : serviceOperationMutationKey,
    mutationFn: operation,
    onSettled: async () => {
      await Promise.all([
        client.invalidateQueries({
          queryKey: systemServiceQueryOptions.queryKey,
        }),
        client.invalidateQueries({ queryKey: [CORE_ACTOR_STATUS_QUERY_KEY] }),
        client.invalidateQueries({ queryKey: [CLASH_CORE_STATUS_QUERY_KEY] }),
        client.invalidateQueries({ queryKey: [CHIMERA_SETTING_QUERY_KEY] }),
      ]);
    },
  });

  return {
    pending,
    refreshSettings: () =>
      client.refetchQueries({ queryKey: [CHIMERA_SETTING_QUERY_KEY] }),
    current: mutation.isPending ? mutation.variables : undefined,
    run: (input: T) => {
      if (!client.isMutating(serviceOperations)) mutation.mutate(input);
    },
  };
}
