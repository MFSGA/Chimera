import {
  useRpcFileLogs,
  type Filter,
  type Level,
  type LogRow,
  type LogRowSummary,
  type LogSource,
  type RpcFileRow,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { useVirtualizer } from '@tanstack/react-virtual';
import { useDeferredValue, useMemo, useRef, useState } from 'react';
import LogLevelBadge from '@/pages/(main)/main/logs/_modules/log-level-badge';
import {
  LogRecord,
  LogSearch,
} from '@/pages/(main)/main/logs/_modules/log-viewer';
import * as m from '@/paraglide/messages';
import { BrowserMessage } from './pages';

const levels: Level[] = [
  'trace',
  'debug',
  'info',
  'warn',
  'error',
  'fatal',
  'unknown',
];
function BrowserFileLogRows({
  rows,
  detailed,
  keyword,
}: {
  rows: RpcFileRow[];
  detailed: boolean;
  keyword: string;
}) {
  const viewport = useRef<HTMLDivElement>(null);
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => viewport.current,
    estimateSize: () => (detailed ? 110 : 50),
    overscan: 8,
    getItemKey: (i) => rows[i].id,
  });
  return (
    <div
      ref={viewport}
      className="border-outline-variant h-[min(65vh,680px)] overflow-auto rounded-lg border"
      data-slot="browser-file-log-list"
    >
      <div
        className="relative w-full"
        style={{ height: virtualizer.getTotalSize() }}
      >
        {virtualizer.getVirtualItems().map((item) => {
          const row = rows[item.index];
          const time = row.timestamp
            ? new Date(Number(row.timestamp)).toLocaleString()
            : '—';
          return (
            <div
              key={row.id}
              className="absolute top-0 left-0 w-full"
              data-index={item.index}
              ref={virtualizer.measureElement}
              style={{ transform: `translateY(${item.start}px)` }}
            >
              {detailed ? (
                (() => {
                  const full = row as LogRow;
                  return (
                    <LogRecord
                      time={time}
                      level={full.level}
                      target={full.target}
                      message={full.message}
                      raw={full.raw}
                      search={keyword}
                      incomplete={full.unparsed || full.truncated}
                    />
                  );
                })()
              ) : (
                <div className="border-outline-variant/50 flex min-h-12 flex-wrap items-center gap-3 border-b px-3 py-2 text-sm">
                  <time className="font-mono text-xs">{time}</time>
                  <LogLevelBadge>{row.level}</LogLevelBadge>
                  {(row as LogRowSummary).has_target && (
                    <span className="text-on-surface-variant text-xs">
                      {m.webui_log_has_target()}
                    </span>
                  )}
                  {(row.unparsed || row.truncated) && (
                    <span className="text-on-surface-variant text-xs">
                      {m.logs_partial_coverage()}
                    </span>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
/** UI lifetime owns a single bounded server log session; no persistent raw log cache. */
export function BrowserFileLogs({
  source,
  detailed,
}: {
  source: LogSource;
  detailed: boolean;
}) {
  const [file, setFile] = useState<string | null>(null);
  const [level, setLevel] = useState<Level | null>(null);
  const [search, setSearch] = useState('');
  const [following, setFollowing] = useState(true);
  const keyword = useDeferredValue(search);
  const filter = useMemo<Filter>(
    () => ({
      levels: level ? [level] : [],
      target: null,
      text: detailed ? keyword || null : null,
      from_ms: null,
      to_ms: null,
    }),
    [level, detailed, keyword],
  );
  const logs = useRpcFileLogs(source, file, filter, detailed);
  const error = logs.error;
  return (
    <div className="space-y-3" data-slot={`browser-${source}-logs`}>
      <div className="flex flex-wrap items-center gap-2">
        <label className="text-sm">
          {m.logs_file_label()}{' '}
          <select
            className="border-outline-variant bg-surface max-w-64 rounded border p-2"
            value={file ?? ''}
            onChange={(event) => {
              setFile(event.currentTarget.value || null);
              setFollowing(true);
            }}
          >
            <option value="">{m.logs_current_file()}</option>
            {logs.files.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </label>
        <label className="text-sm">
          {m.logs_level_sidebar()}{' '}
          <select
            className="border-outline-variant bg-surface rounded border p-2"
            value={level ?? ''}
            onChange={(event) => {
              setLevel((event.currentTarget.value as Level) || null);
              setFollowing(true);
            }}
          >
            <option value="">{m.logs_all_levels()}</option>
            {levels.map((value) => (
              <option key={value} value={value}>
                {value}
              </option>
            ))}
          </select>
        </label>
        {detailed && (
          <LogSearch
            value={search}
            onChange={setSearch}
            placeholder={m.logs_filter_placeholder()}
          />
        )}
        <Button
          variant="basic"
          onClick={() => {
            setFollowing(true);
            logs.latest();
          }}
        >
          {m.webui_refresh()}
        </Button>
        <Button
          variant="basic"
          disabled={!logs.rows.length}
          onClick={logs.clear}
        >
          {m.logs_clear_display()}
        </Button>
      </div>
      {!detailed && (
        <BrowserMessage>{m.webui_log_summary_notice()}</BrowserMessage>
      )}
      {error && (
        <BrowserMessage>
          {error === 'unsupported'
            ? m.logs_service_unsupported()
            : error === 'limit'
              ? m.logs_resource_limit()
              : error === 'file_gone'
                ? m.logs_file_gone()
                : m.logs_source_unavailable()}{' '}
          <Button variant="basic" onClick={logs.retry}>
            {m.logs_retry()}
          </Button>
        </BrowserMessage>
      )}
      {logs.loading && <BrowserMessage>{m.logs_loading()}</BrowserMessage>}
      {logs.page?.partial && (
        <BrowserMessage>{m.logs_partial_coverage()}</BrowserMessage>
      )}
      {!logs.loading && !error && logs.rows.length === 0 && (
        <BrowserMessage>{m.logs_empty_message()}</BrowserMessage>
      )}
      <BrowserFileLogRows
        rows={logs.rows}
        detailed={detailed}
        keyword={detailed ? keyword : ''}
      />
      {logs.more && (
        <Button
          variant="basic"
          disabled={logs.loadingOlder}
          onClick={() => {
            setFollowing(false);
            logs.loadOlder();
          }}
        >
          {m.logs_load_older()}
        </Button>
      )}
      {!following && (
        <Button
          variant="flat"
          onClick={() => {
            setFollowing(true);
            logs.latest();
          }}
        >
          {m.logs_follow_latest()}
        </Button>
      )}
    </div>
  );
}
