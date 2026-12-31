import type {
  ActionRequest_Deserialize,
  useActivityFeed,
} from '@chimera/interface';
import type { useToast } from '@chimera/ui/toast';
import { createContext, useContext } from 'react';
import type { ActivityState } from './types';

export type ActivityControls = {
  state: 'ready' | 'loading' | 'stale';
  readOnly: boolean;
  canDismiss?: boolean;
  canClear?: boolean;
  snackbar: ReturnType<typeof useToast>['snackbar'];
  refresh: () => void;
  clear: (snapshot: ActivityState) => void;
  run: (
    kind: 'cancel' | 'retry',
    request: ActionRequest_Deserialize,
  ) => Promise<void>;
  report:
    | Omit<NonNullable<ReturnType<typeof useActivityFeed>['report']>, 'session'>
    | undefined;
};
export const Controls = createContext<ActivityControls | null>(null);
export const useActivityControls = () => useContext(Controls);
