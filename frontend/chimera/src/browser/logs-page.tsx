import {
  createBrowserAdapter,
  useCoreLogs,
  useQueryApi,
  useRpc,
  type CoreLogCursor,
  type CoreLogLevel,
  type LogSource,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { ScrollArea } from '@chimera/ui/scroll-area';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { useCapabilities } from '@/components/auth/capabilities';
import { CoreLogViewer } from '@/pages/(main)/main/logs/_modules/core-log-viewer';
import LogLevelBadge from '@/pages/(main)/main/logs/_modules/log-level-badge';
import { LogSearch } from '@/pages/(main)/main/logs/_modules/log-viewer';
import * as m from '@/paraglide/messages';
import { BrowserFileLogs } from './file-logs-page';
import {
  canReadFileLogBodies,
  canReadFileLogs,
  canReadLogBodies,
} from './logs-policy';
import { BrowserMessage, QueryValue, Section, Values } from './pages';

const levels: CoreLogLevel[] = [
  'trace',
  'debug',
  'info',
  'warn',
  'error',
  'silent',
  'unknown',
];
function LevelSelect({
  level,
  setLevel,
}: {
  level: CoreLogLevel | null;
  setLevel: (value: CoreLogLevel | null) => void;
}) {
  return (
    <select
      aria-label={m.logs_level_sidebar()}
      className="border-outline-variant bg-surface rounded border p-2 text-sm"
      value={level ?? ''}
      onChange={(e) =>
        setLevel((e.currentTarget.value as CoreLogLevel) || null)
      }
    >
      <option value="">{m.logs_all_levels()}</option>
      {levels.map((v) => (
        <option key={v}>{v}</option>
      ))}
    </select>
  );
}
function DetailedLogs() {
  const { canCall } = useCapabilities();
  const [level, setLevel] = useState<CoreLogLevel | null>(null);
  const [search, setSearch] = useState('');
  const [keyword, setKeyword] = useState('');
  const [following, setFollowing] = useState(true);
  const [clearing, setClearing] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setKeyword(search), 250);
    return () => clearTimeout(timer);
  }, [search]);
  const logs = useCoreLogs(level, keyword, following, true);
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <LevelSelect level={level} setLevel={setLevel} />
        <LogSearch
          value={search}
          onChange={setSearch}
          placeholder={m.logs_search_placeholder()}
        />
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={following}
            onChange={(e) => setFollowing(e.currentTarget.checked)}
          />
          {m.logs_follow_latest()}
        </label>
        {canCall('clear_core_logs') && (
          <Button
            variant="stroked"
            disabled={clearing || !logs.status?.head}
            onClick={() => {
              if (!window.confirm(m.logs_core_clear_history() + '?')) return;
              setClearing(true);
              void logs.clean
                .mutateAsync()
                .catch(() => {})
                .finally(() => setClearing(false));
            }}
          >
            {m.logs_core_clear_history()}
          </Button>
        )}
      </div>
      {(logs.error || logs.status?.error) && (
        <BrowserMessage>
          {m.logs_source_unavailable()}{' '}
          <Button onClick={logs.retry}>{m.logs_retry()}</Button>
        </BrowserMessage>
      )}
      {logs.isLoading && <BrowserMessage>{m.logs_loading()}</BrowserMessage>}
      {logs.status?.discarded ? (
        <BrowserMessage>
          {m.logs_core_discarded({ count: String(logs.status.discarded) })}
        </BrowserMessage>
      ) : null}
      <ScrollArea className="border-outline-variant h-[min(70vh,760px)] rounded-xl border">
        <CoreLogViewer
          key={String(level) + ':' + keyword}
          logs={logs}
          search={keyword}
          following={following}
          setFollowing={setFollowing}
        />
      </ScrollArea>
      {logs.more && (
        <Button
          disabled={logs.loadingOlder}
          onClick={() => {
            setFollowing(false);
            logs.loadOlder();
          }}
        >
          {m.logs_load_older()}
        </Button>
      )}
    </div>
  );
}
function SummaryLogs() {
  const { canCall } = useCapabilities();
  const api = useQueryApi();
  const rpc = useRpc();
  const cache = useQueryClient();
  const [level, setLevel] = useState<CoreLogLevel | null>(null);
  const [cursor, setCursor] = useState<CoreLogCursor | null>(null);
  const [following, setFollowing] = useState(true);
  const status = useQuery({
    ...api.queries.getCoreLogStatusSummary(),
    enabled: canCall('get_core_log_status_summary'),
    refetchInterval: 10000,
  });
  const page = useQuery({
    ...api.queries.queryCoreLogsSummary({
      direction: cursor ? 'before' : 'latest',
      cursor,
      level,
      limit: 100,
    }),
    enabled: canCall('query_core_logs_summary'),
    gcTime: 0,
    refetchInterval: following && !cursor ? 5000 : false,
    retry: false,
  });
  useEffect(() => {
    if (cursor && status.data && status.data.generation !== cursor.generation) {
      setCursor(null);
    }
  }, [cursor, status.data]);
  const clear = useMutation({
    mutationFn: rpc.clearCoreLogs,
    retry: false,
    onSettled: () => {
      setCursor(null);
      void cache.invalidateQueries({
        queryKey: ['rpc', 'getCoreLogStatusSummary'],
      });
      void cache.invalidateQueries({
        queryKey: ['rpc', 'queryCoreLogsSummary'],
      });
    },
  });
  return (
    <Section title={m.webui_logs()}>
      {canCall('get_core_log_status_summary') && (
        <QueryValue query={status}>
          {(data) => (
            <Values
              entries={[
                [m.webui_revision(), data.version],
                [m.webui_log_bytes(), data.bytes],
                [m.webui_discarded(), data.discarded],
                [m.common_error(), String(data.has_error)],
              ]}
            />
          )}
        </QueryValue>
      )}
      <div className="my-3 flex flex-wrap items-center gap-2">
        {canCall('query_core_logs_summary') && (
          <>
            <LevelSelect
              level={level}
              setLevel={(v) => {
                setLevel(v);
                setCursor(null);
              }}
            />
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={following}
                onChange={(e) => setFollowing(e.currentTarget.checked)}
              />
              {m.logs_follow_latest()}
            </label>
            <Button
              variant="basic"
              onClick={() => {
                setCursor(null);
                void cache.invalidateQueries({
                  queryKey: ['rpc', 'queryCoreLogsSummary'],
                });
              }}
            >
              {m.webui_refresh()}
            </Button>
          </>
        )}
        {canCall('clear_core_logs') && (
          <Button
            variant="stroked"
            disabled={clear.isPending}
            onClick={() => {
              if (window.confirm(m.logs_core_clear_history() + '?')) {
                clear.mutate();
              }
            }}
          >
            {m.logs_core_clear_history()}
          </Button>
        )}
      </div>
      {clear.isError && (
        <BrowserMessage>{m.webui_mutation_unconfirmed()}</BrowserMessage>
      )}
      {canCall('query_core_logs_summary') && (
        <QueryValue query={page}>
          {(data) => (
            <>
              <ul className="divide-outline-variant max-h-[60vh] divide-y overflow-auto text-sm">
                {data.rows.map((row) => (
                  <li
                    key={row.id.generation + ':' + row.id.sequence}
                    className="flex justify-between gap-4 py-2"
                  >
                    <time>{new Date(row.received_at).toLocaleString()}</time>
                    <LogLevelBadge>{row.level}</LogLevelBadge>
                  </li>
                ))}
              </ul>
              {data.rows.length === 0 && (
                <BrowserMessage>{m.logs_empty_message()}</BrowserMessage>
              )}
              {data.more && data.cursor && (
                <Button
                  variant="basic"
                  disabled={page.isFetching}
                  onClick={() => {
                    setFollowing(false);
                    setCursor(data.cursor);
                  }}
                >
                  {m.logs_load_older()}
                </Button>
              )}
            </>
          )}
        </QueryValue>
      )}
    </Section>
  );
}
export function LogsPage() {
  const { canCall, hasPermissions } = useCapabilities();
  const coreAllowed = [
    'get_core_log_status_summary',
    'query_core_logs_summary',
    'get_core_log_status',
    'query_core_logs',
  ].some(canCall);
  const fileAllowed = canReadFileLogs(canCall);
  const [requested, setRequested] = useState<'core' | LogSource>('core');
  const selected =
    requested === 'core' && !coreAllowed && fileAllowed
      ? 'app'
      : requested !== 'core' && !fileAllowed && coreAllowed
        ? 'core'
        : requested;
  return (
    <div className="space-y-3">
      <nav className="flex flex-wrap gap-2" aria-label={m.logs_source_label()}>
        {coreAllowed && (
          <Button
            variant={selected === 'core' ? 'flat' : 'basic'}
            onClick={() => setRequested('core')}
          >
            {m.logs_source_core()}
          </Button>
        )}
        {fileAllowed &&
          (['app', 'service'] as const).map((source) => (
            <Button
              key={source}
              variant={selected === source ? 'flat' : 'basic'}
              onClick={() => setRequested(source)}
            >
              {source === 'app' ? m.logs_source_app() : m.logs_source_service()}
            </Button>
          ))}
        {hasPermissions(['logs:read', 'logs:write']) && (
          <Button
            className="ml-auto"
            variant="basic"
            onClick={() =>
              createBrowserAdapter()?.download('/bridge/logs/archive')
            }
          >
            {m.header_help_action_collect_logs()}
          </Button>
        )}
      </nav>
      {selected === 'core' && coreAllowed ? (
        canReadLogBodies(canCall) ? (
          <DetailedLogs />
        ) : (
          <SummaryLogs />
        )
      ) : selected !== 'core' && fileAllowed ? (
        <BrowserFileLogs
          key={selected}
          source={selected}
          detailed={canReadFileLogBodies(canCall)}
        />
      ) : (
        <BrowserMessage>{m.webui_page_denied()}</BrowserMessage>
      )}
    </div>
  );
}
