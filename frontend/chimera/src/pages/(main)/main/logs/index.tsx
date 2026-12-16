import { useCoreLogs } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { ContextMenuItem } from '@chimera/ui/context-menu';
import { ScrollArea } from '@chimera/ui/scroll-area';
import { createFileRoute } from '@tanstack/react-router';
import DeleteForeverOutlineRounded from '~icons/material-symbols/delete-forever-outline-rounded';
import { useEffect, useState } from 'react';
import {
  RegisterContextMenu,
  RegisterContextMenuContent,
  RegisterContextMenuTrigger,
} from '@/components/providers/context-menu-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { CoreLogViewer } from './_modules/core-log-viewer';
import FileLogs from './_modules/file-logs';
import {
  LogClearButton,
  LogFollowButton,
  logPanelVariants,
  LogSearch,
  useSlowLoading,
} from './_modules/log-viewer';
import { LogsLayout } from './_modules/logs-layout';
import { Route as IndexRoute } from './route';

export const Route = createFileRoute('/(main)/main/logs/')({
  component: RouteComponent,
});

function RouteComponent() {
  const { source = 'core' } = IndexRoute.useSearch();
  if (source === 'app' || source === 'service') {
    return <FileLogs key={source} source={source} />;
  }
  return <KernelLogs />;
}

function KernelLogs() {
  const { level } = IndexRoute.useSearch();
  const [following, setFollowing] = useState(true);
  const [search, setSearch] = useState('');
  const [debounced, setDebounced] = useState(search);
  useEffect(() => {
    const timer = setTimeout(() => setDebounced(search), 250);
    return () => clearTimeout(timer);
  }, [search]);
  useEffect(() => setFollowing(true), [level, debounced]);

  const logs = useCoreLogs(level ?? null, debounced, following);
  const clear = useLockFn(async () => {
    await logs.clean.mutateAsync();
  });
  const canClear = Boolean(logs.status?.head);
  const error = logs.error || logs.status?.error;
  const slowLoading = useSlowLoading(logs.isLoading);

  return (
    <LogsLayout
      source="core"
      search={
        <LogSearch
          value={search}
          onChange={setSearch}
          placeholder={m.logs_search_placeholder()}
        />
      }
      actions={
        <LogClearButton
          disabled={!canClear}
          onClick={clear}
          label={m.logs_core_clear_history()}
        />
      }
    >
      <div className={logPanelVariants()} data-slot="core-logs">
        {(slowLoading ||
          logs.loadingOlder ||
          error ||
          Boolean(logs.status?.discarded)) && (
          <div
            className="text-on-surface-variant flex flex-wrap items-center gap-2 px-4 py-2 text-xs"
            role="status"
          >
            {slowLoading && <span>{m.logs_loading()}</span>}
            {logs.loadingOlder && <span>{m.logs_load_older()}…</span>}
            {error && (
              <>
                <span
                  className="text-error"
                  title={
                    typeof error === 'string'
                      ? error
                      : error.kind === 'unavailable'
                        ? error.message
                        : error.kind
                  }
                >
                  {m.logs_source_unavailable()}
                </span>
                <Button
                  data-slot="logs-retry"
                  variant="flat"
                  onClick={() => logs.retry()}
                >
                  {m.logs_retry()}
                </Button>
              </>
            )}
            {Boolean(logs.status?.discarded) && (
              <span>
                {m.logs_core_discarded({
                  count: String(logs.status?.discarded),
                })}
              </span>
            )}
          </div>
        )}
        <RegisterContextMenu>
          <RegisterContextMenuTrigger asChild>
            <ScrollArea className="min-h-0 flex-1" data-slot="logs-scroll-area">
              <CoreLogViewer
                key={`${level}:${debounced}`}
                logs={logs}
                search={search}
                following={following}
                setFollowing={setFollowing}
              />
            </ScrollArea>
          </RegisterContextMenuTrigger>
          <RegisterContextMenuContent>
            <ContextMenuItem disabled={!canClear} onClick={clear}>
              <DeleteForeverOutlineRounded className="size-4" />
              <span>{m.logs_core_clear_history()}</span>
            </ContextMenuItem>
          </RegisterContextMenuContent>
        </RegisterContextMenu>
        {!following && <LogFollowButton onClick={() => setFollowing(true)} />}
      </div>
    </LogsLayout>
  );
}
