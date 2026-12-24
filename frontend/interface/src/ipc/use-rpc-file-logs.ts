import { useEffect, useRef, useState } from 'react';
import { useRpc } from '../provider/rpc-provider';
import type {
  Direction,
  Filter,
  Level,
  LogCursor,
  LogError,
  LogFileInfo,
  LogPage,
  LogPageSummary,
  LogRow,
  LogRowSummary,
  LogSource,
} from './bindings';
import { rpcDomainError } from './rpc-transport/rpc-failure';

export type RpcFileRow = LogRow | LogRowSummary;
export type RpcFilePage = LogPage | LogPageSummary;
type View = {
  files: LogFileInfo[];
  rows: RpcFileRow[];
  page: RpcFilePage | null;
  loading: boolean;
  loadingOlder: boolean;
  more: boolean;
  error: LogError | null;
};
const empty = (): View => ({
  files: [],
  rows: [],
  page: null,
  loading: true,
  loadingOlder: false,
  more: false,
  error: null,
});
const MAX_ROWS = 2000;
export function mergeRpcFileRows(
  previous: RpcFileRow[],
  incoming: RpcFileRow[],
  older: boolean,
): RpcFileRow[] {
  if (!incoming.length) return previous;
  const rows = new Map(previous.map((row) => [row.id, row]));
  for (const row of incoming) rows.set(row.id, row);
  const result = [...rows.values()].sort((a, b) => {
    const aPos = BigInt(a.id.slice(a.id.lastIndexOf(':') + 1));
    const bPos = BigInt(b.id.slice(b.id.lastIndexOf(':') + 1));
    return aPos < bPos ? -1 : aPos > bPos ? 1 : 0;
  });
  // Bound both rows and decoded text. Raw pages remain component-local and
  // must not let one browser session accumulate an unbounded diagnostics buffer.
  let used = 0;
  let count = 0;
  const MAX_BYTES = 4 * 1024 * 1024;
  while (count < result.length && count < MAX_ROWS) {
    const row = result[older ? count : result.length - count - 1];
    const size =
      256 +
      2 *
        (row.id.length +
          ('raw' in row
            ? row.raw.length + row.message.length + row.target.length
            : 0));
    if (used + size > MAX_BYTES) break;
    used += size;
    count += 1;
  }
  return older ? result.slice(0, count) : result.slice(result.length - count);
}
function errorKind(value: unknown): LogError {
  const domain = rpcDomainError(value) ?? value;
  const code = typeof domain === 'string' ? domain : undefined;
  return code &&
    [
      'unavailable',
      'unsupported',
      'session_expired',
      'cursor_reset',
      'file_gone',
      'limit',
      'invalid_request',
    ].includes(code)
    ? (code as LogError)
    : 'unavailable';
}
/** Browser-only, per-component log session. No React Query/persistent cache of raw log text. */
export function useRpcFileLogs(
  source: LogSource,
  file: string | null,
  filter: Filter,
  detailed: boolean,
) {
  const rpc = useRpc();
  const [view, setView] = useState<View>(empty);
  const [revision, setRevision] = useState(0);
  const controls = useRef({
    older: () => {},
    clear: () => {},
    latest: () => {},
  });
  const filterKey = JSON.stringify(filter);
  useEffect(() => {
    let disposed = false,
      session: string | null = null,
      tail: LogCursor | null = null,
      older: LogCursor | null = null,
      floor: LogCursor | null = null;
    let pendingOlder = false,
      busy = false,
      epoch = 0,
      failures = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let rows: RpcFileRow[] = [];
    const currentFilter: Filter = JSON.parse(filterKey) as Filter;
    const schedule = (delay: number) => {
      if (!disposed) timer = setTimeout(poll, delay);
    };
    setView(empty());
    async function poll() {
      if (disposed || busy) return;
      if (timer) clearTimeout(timer);
      busy = true;
      let nextDelay = 1000;
      try {
        if (document.hidden) {
          nextDelay = 1000;
          return;
        }
        if (!session) {
          const files = await rpc.listLogFiles(source);
          if (disposed) return;
          setView((v) => ({ ...v, files }));
          if (!files.length) {
            setView((v) => ({ ...v, loading: false, error: null }));
            return;
          }
          const opened = await rpc.openLogSession(source, {
            request_id: crypto.randomUUID(),
            file,
          });
          if (disposed) {
            void rpc.closeLogSession(source, opened.id).catch(() => {});
            return;
          }
          session = opened.id;
        }
        const direction: Direction =
          pendingOlder && older && !floor
            ? 'before'
            : tail
              ? 'after'
              : 'latest';
        const cursor = direction === 'before' ? older : tail;
        const started = epoch;
        const page = detailed
          ? await rpc.queryLogs(source, {
              session,
              filter: currentFilter,
              direction,
              cursor,
              limit: 200,
            })
          : await rpc.queryLogsSummary(source, {
              session,
              filter: {
                levels: currentFilter.levels,
                from_ms: currentFilter.from_ms,
                to_ms: currentFilter.to_ms,
              },
              direction,
              cursor,
              limit: 200,
            });
        if (disposed || started !== epoch) return;
        failures = 0;
        if (page.building) {
          setView((v) => ({ ...v, page, loading: true, error: null }));
          nextDelay = 150;
          return;
        }
        if (direction === 'latest') {
          older = page.cursor;
          tail = page.head;
        } else if (direction === 'before') {
          older = page.cursor;
          pendingOlder = false;
        } else tail = page.cursor;
        rows = mergeRpcFileRows(rows, page.rows, direction === 'before');
        if (floor) {
          rows = rows.filter(
            (row) =>
              !row.id.startsWith(floor!.generation + ':') ||
              BigInt(row.id.slice(row.id.lastIndexOf(':') + 1)) >=
                BigInt(floor!.offset),
          );
        }
        setView((v) => ({
          ...v,
          rows,
          page,
          loading: false,
          loadingOlder: false,
          more: floor ? false : direction === 'after' ? v.more : page.more,
          error: null,
        }));
        if (direction === 'after' && page.more) nextDelay = 50;
      } catch (error) {
        if (disposed) return;
        const kind = errorKind(error);
        if (kind === 'session_expired' || kind === 'cursor_reset') {
          if (kind === 'session_expired') {
            session = null;
          }
          rows = [];
          tail = null;
          older = null;
          floor = null;
          pendingOlder = false;
          setView((v) => ({
            ...v,
            rows,
            page: null,
            loading: true,
            loadingOlder: false,
            more: false,
            error: null,
          }));
          nextDelay = 200;
        } else {
          setView((v) => ({
            ...v,
            error: kind,
            loading: false,
            loadingOlder: false,
          }));
          nextDelay =
            kind === 'unsupported' ||
            kind === 'file_gone' ||
            kind === 'invalid_request'
              ? 0
              : Math.min(15000, 1000 * 2 ** Math.min(++failures, 4));
        }
      } finally {
        busy = false;
        if (nextDelay > 0) schedule(nextDelay);
      }
    }
    controls.current = {
      older: () => {
        if (!older || pendingOlder || floor) return;
        pendingOlder = true;
        setView((v) => ({ ...v, loadingOlder: true }));
        void poll();
      },
      clear: () => {
        if (!tail) return;
        floor = tail;
        rows = [];
        pendingOlder = false;
        setView((v) => ({ ...v, rows, more: false, loadingOlder: false }));
      },
      latest: () => {
        epoch++;
        rows = [];
        tail = null;
        older = null;
        pendingOlder = false;
        setView((v) => ({ ...v, rows, more: false }));
        void poll();
      },
    };
    const resume = () => {
      if (!document.hidden) void poll();
    };
    document.addEventListener('visibilitychange', resume);
    window.addEventListener('focus', resume);
    void poll();
    return () => {
      disposed = true;
      if (timer) clearTimeout(timer);
      document.removeEventListener('visibilitychange', resume);
      window.removeEventListener('focus', resume);
      if (session) void rpc.closeLogSession(source, session).catch(() => {});
      controls.current = { older: () => {}, clear: () => {}, latest: () => {} };
      // Discard raw rows on teardown; the component state is scoped to this viewer.
      rows = [];
    };
  }, [rpc, source, file, filterKey, detailed, revision]);
  return {
    ...view,
    loadOlder: () => controls.current.older(),
    clear: () => controls.current.clear(),
    latest: () => controls.current.latest(),
    retry: () => setRevision((v) => v + 1),
  };
}
