import { createFileRoute } from '@tanstack/react-router';
import { useCallback, useMemo } from 'react';
import { keepReturn } from '@/components/router/cross-navigation';
import { ReturnButton } from '@/components/router/return-button';
import {
  useCrossNavigate,
  useEntryFocus,
} from '@/components/router/use-cross-navigate';
import type { SearchFilter } from '../_modules/traffic-filters';
import ConnectionsContent, {
  type ConnectionsViewState,
} from './_modules/connections-content';
import type { ConnectionDetail } from './_modules/table-row';
import { Route as ConnectionsRoute } from './route';

const NO_FILTERS: SearchFilter[] = [];

export const Route = createFileRoute('/(main)/main/connections/')({
  component: RouteComponent,
});

function RouteComponent() {
  const params = ConnectionsRoute.useSearch();
  const navigate = ConnectionsRoute.useNavigate();
  const crossNavigate = useCrossNavigate();
  const entryFocus = useEntryFocus();
  const value = useMemo<ConnectionsViewState>(
    () => ({
      ...params,
      scope: params.scope ?? 'active',
      filters: params.filters ?? NO_FILTERS,
    }),
    [params],
  );

  const onChange = useCallback(
    (patch: Partial<ConnectionsViewState>) =>
      navigate({
        search: (previous) => ({
          ...previous,
          ...patch,
          filters: patch.filters?.length
            ? patch.filters
            : patch.filters === undefined
              ? previous.filters
              : undefined,
        }),
        replace: true,
        state: keepReturn,
      }),
    [navigate],
  );

  const onLocateRule = useCallback(
    (detail: ConnectionDetail) =>
      crossNavigate({
        from: 'connections',
        originFocus: detail.rowId,
        targetFocus: detail.ruleLabel,
        to: { to: '/main/rules', search: {} },
      }),
    [crossNavigate],
  );

  const onViewRuleUsage = useCallback(
    (detail: ConnectionDetail) =>
      crossNavigate({
        from: 'connections',
        originFocus: detail.rowId,
        to: {
          to: '/main/topology',
          search: { filters: [{ d: 'rule', v: detail.ruleLabel }] },
        },
      }),
    [crossNavigate],
  );

  return (
    <ConnectionsContent
      value={value}
      onChange={onChange}
      start={<ReturnButton />}
      onLocateRule={onLocateRule}
      onViewRuleUsage={onViewRuleUsage}
      entryFocus={entryFocus}
      referenceLayout
    />
  );
}
