import { useIsMutating } from '@tanstack/react-query';

// The desktop settings patch shares its operation lock with service controls.
// Only the mode switch moves the core as part of saving the preference.
export const serviceOperationMutationKey = [
  'system-service-operation',
] as const;
export const serviceModeMutationKey = [
  ...serviceOperationMutationKey,
  'mode',
] as const;

/** Whether this client is saving service mode and refreshing the core host. */
export function useServiceModeSwitching() {
  return useIsMutating({ mutationKey: serviceModeMutationKey }) > 0;
}
