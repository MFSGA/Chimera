import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useRpc } from '../provider/rpc-provider';
import { unwrapResult } from '../utils';
import {
  commands,
  events,
  type CoreLogCursor,
  type CoreLogError,
  type CoreLogQuery,
  type CoreLogRow,
  type CoreLogStatus,
} from './bindings';
import { mergeCoreLogRows } from './core-log-viewer-state';
import { rpcDomainError } from './rpc-transport/rpc-failure';

type View = {
  data: CoreLogRow[];
  status: CoreLogStatus | null;
  error: CoreLogError | null;
  isLoading: boolean;
  loadingOlder: boolean;
  more: boolean;
};
const empty = (): View => ({
  data: [],
  status: null,
  error: null,
  isLoading: true,
  loadingOlder: false,
  more: false,
});
const failure = (error: unknown): CoreLogError => {
  error = rpcDomainError(error) ?? error;
  return typeof error === 'object' && error !== null && 'kind' in error
    ? (error as CoreLogError)
    : { kind: 'unavailable', message: String(error) };
};

/** Page-local previews. Neither the query cache nor the global WS provider owns bodies. */
export function useCoreLogs(
  level: string | null = null,
  keyword = '',
  following = true,
  shared = false,
) {
  const rpc = useRpc();
  const api = useMemo(
    () =>
      shared
        ? {
            status: rpc.getCoreLogStatus,
            query: rpc.queryCoreLogs,
            detail: rpc.getCoreLog,
            clear: rpc.clearCoreLogs,
            listen: (handler: (status: CoreLogStatus) => void) =>
              rpc.events.listen<{ status: CoreLogStatus }>(
                'core-logs-changed',
                ({ payload }) => handler(payload.status),
              ),
            resync: rpc.events.listenResync,
          }
        : {
            status: async () => unwrapResult(await commands.getCoreLogStatus()),
            query: async (query: CoreLogQuery) =>
              unwrapResult(await commands.queryCoreLogs(query)),
            detail: async (cursor: CoreLogCursor) =>
              unwrapResult(await commands.getCoreLog(cursor)),
            clear: async () => unwrapResult(await commands.clearCoreLogs()),
            listen: (handler: (status: CoreLogStatus) => void) =>
              events.coreLogsChangedEvent.listen(({ payload }) =>
                handler(payload),
              ),
            resync: (_handler: () => void) => () => {},
          },
    [rpc, shared],
  );
  const [view, setView] = useState<View>(empty);
  const controls = useRef({
    older: () => {},
    clear: async () => {},
    retry: () => {},
  });
  const live = useRef(following);
  live.current = following;

  useEffect(() => {
    let disposed = false;
    let ready = false;
    let busy = false;
    let wake = false;
    let epoch = 0;
    let loaded = false;
    let needsStatus = true;
    let status: CoreLogStatus | null = null;
    let tail: CoreLogCursor | null = null;
    let older: CoreLogCursor | null = null;
    let requestOlder = false;
    let more = false;
    let rows: CoreLogRow[] = [];
    let unlisten: (() => void) | undefined;
    setView(empty());

    const reset = () => {
      rows = [];
      tail = null;
      older = null;
      more = false;
      requestOlder = false;
      loaded = false;
    };
    const publish = (error: CoreLogError | null = null) => {
      const next = {
        data: rows,
        status,
        error,
        isLoading: !loaded,
        loadingOlder: requestOlder,
        more,
      };
      setView((value) =>
        value.data === next.data &&
        value.status === next.status &&
        value.error === next.error &&
        value.isLoading === next.isLoading &&
        value.loadingOlder === next.loadingOlder &&
        value.more === next.more
          ? value
          : next,
      );
    };
    const acceptStatus = (next: CoreLogStatus) => {
      if (status && next.version <= status.version) return false;
      if (status?.generation !== next.generation || !next.head) {
        reset();
        loaded = next.head === null;
      }
      status = next;
      rows = mergeCoreLogRows(rows, [], next);
      return true;
    };
    const sync = async () => {
      if (disposed || !ready) return;
      if (busy) {
        wake = true;
        return;
      }
      busy = true;
      const requestEpoch = epoch;
      try {
        if (needsStatus) {
          needsStatus = false;
          const next = await api.status();
          if (disposed || epoch !== requestEpoch) return;
          acceptStatus(next);
          publish();
        }
        if (document.hidden) return;
        const hasNew =
          status?.head && (!tail || status.head.sequence > tail.sequence);
        if (loaded && !requestOlder && (!live.current || !hasNew)) return;
        const direction =
          requestOlder && older ? 'before' : tail ? 'after' : 'latest';
        const page = await api.query({
          direction,
          cursor: direction === 'before' ? older : tail,
          level,
          keyword,
          limit: 200,
        });
        if (disposed || epoch !== requestEpoch) return;
        acceptStatus(page.status);
        // A clear event can arrive while the old generation's page is in flight.
        if (page.status.generation !== status!.generation) {
          wake = true;
          return;
        }
        if (direction === 'latest') {
          tail = page.status.head;
          older = page.cursor;
          more = page.more;
        } else if (direction === 'before') {
          older = page.cursor;
          more = page.more;
          requestOlder = false;
        } else {
          tail = page.more ? page.cursor : page.status.head;
          if (page.more) wake = true;
        }
        rows = mergeCoreLogRows(
          rows,
          page.rows,
          status!,
          direction === 'before',
        );
        loaded = true;
        publish();
      } catch (error) {
        if (disposed || epoch !== requestEpoch) return;
        const problem = failure(error);
        requestOlder = false;
        if (problem.kind === 'cursor_expired') {
          reset();
          wake = true;
        } else {
          loaded = true;
        }
        publish(problem.kind === 'cursor_expired' ? null : problem);
      } finally {
        busy = false;
        if (wake && !disposed) {
          wake = false;
          sync();
        }
      }
    };
    const subscribe = async () => {
      try {
        const stop = await api.listen((payload) => {
          if (disposed || !acceptStatus(payload)) return;
          publish();
          sync();
        });
        if (disposed) {
          stop();
          return;
        }
        unlisten = stop;
        ready = true;
        sync();
      } catch (error) {
        if (!disposed) {
          loaded = true;
          publish(failure(error));
          if (shared) {
            ready = true;
            sync();
          }
        }
      }
    };
    controls.current = {
      older: () => {
        if (!older || !more || requestOlder) return;
        requestOlder = true;
        publish();
        sync();
      },
      clear: async () => {
        epoch += 1;
        try {
          await api.clear();
          if (disposed) return;
          reset();
          needsStatus = true;
          publish();
          sync();
        } catch (error) {
          if (!disposed) publish(failure(error));
          throw error;
        }
      },
      retry: () => {
        epoch += 1;
        reset();
        publish();
        needsStatus = true;
        if (ready) sync();
        else subscribe();
      },
    };
    const resync = () => {
      needsStatus = true;
      sync();
    };
    const resume = () => {
      if (!document.hidden) resync();
    };
    const stopResync = api.resync(resync);
    // A disconnected event stream must not leave the browser permanently stale.
    const timer = shared ? setInterval(resume, 10000) : undefined;
    window.addEventListener('focus', resume);
    document.addEventListener('visibilitychange', resume);
    subscribe();

    return () => {
      disposed = true;
      unlisten?.();
      stopResync();
      if (timer !== undefined) clearInterval(timer);
      window.removeEventListener('focus', resume);
      document.removeEventListener('visibilitychange', resume);
      controls.current = {
        older: () => {},
        clear: async () => {},
        retry: () => {},
      };
    };
  }, [level, keyword, api, shared]);

  const wasFollowing = useRef(following);
  useEffect(() => {
    if (following && !wasFollowing.current) controls.current.retry();
    wasFollowing.current = following;
  }, [following]);

  const detailBusy = useRef(false);
  const detail = useCallback(
    async (cursor: CoreLogCursor) => {
      if (detailBusy.current) {
        throw new Error('A Core log detail request is already running');
      }
      detailBusy.current = true;
      try {
        return await api.detail(cursor);
      } finally {
        detailBusy.current = false;
      }
    },
    [api],
  );
  const clean = useMemo(
    () => ({ mutateAsync: () => controls.current.clear() }),
    [],
  );
  const loadOlder = useCallback(() => controls.current.older(), []);
  const retry = useCallback(() => controls.current.retry(), []);

  return { ...view, clean, loadOlder, retry, detail };
}
