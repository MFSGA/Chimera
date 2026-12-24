import {
  type CoreLogCursor,
  type CoreLogRecord,
  type CoreLogRow,
  type useCoreLogs,
} from '@chimera/interface';
import { EmptyState } from '@chimera/ui/empty-state';
import {
  useScrollArea,
  useScrollAreaViewport,
  useScrollAreaViewportElement,
} from '@chimera/ui/scroll-area';
import { useVirtualizer } from '@tanstack/react-virtual';
import { useReducedMotion } from 'motion/react';
import {
  memo,
  useCallback,
  useDeferredValue,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import * as m from '@/paraglide/messages';
import { useDataPageBottomInset } from '../../_modules/data-page';
import { LogRecord, LogVirtualItem, useEnteringRows } from './log-viewer';

type CoreLogs = ReturnType<typeof useCoreLogs>;

const coreLogRowKey = (row: CoreLogRow) =>
  `${row.id.generation}:${row.id.sequence}`;

const neverAdjust = () => false;

const CoreRecord = memo(function CoreRecord({
  row,
  detail,
  expanded,
  onInspect,
  search,
}: {
  row: CoreLogRow;
  detail: (cursor: CoreLogCursor) => Promise<CoreLogRecord>;
  expanded: boolean;
  onInspect: (key: string) => void;
  search: string;
}) {
  const loadRaw = useCallback(() => detail(row.id), [detail, row.id]);
  const inspect = useCallback(
    () => onInspect(`${row.id.generation}:${row.id.sequence}`),
    [onInspect, row.id],
  );
  const timeTitle = useMemo(
    () => new Date(row.record.received_at).toLocaleString(),
    [row.record.received_at],
  );

  return (
    <LogRecord
      time={row.record.time || ''}
      timeTitle={timeTitle}
      level={row.record.type}
      message={row.record.payload}
      raw={row.record}
      loadRaw={loadRaw}
      expanded={expanded}
      incomplete={row.truncated}
      incompleteTitle={m.logs_core_preview_truncated()}
      search={search}
      onInspect={inspect}
    />
  );
});

export function CoreLogViewer({
  logs,
  search,
  following,
  setFollowing,
}: {
  logs: CoreLogs;
  search: string;
  following: boolean;
  setFollowing: (value: boolean) => void;
}) {
  const { loadOlder } = logs;
  const rows = useDeferredValue(logs.data);
  const deferredSearch = useDeferredValue(search);
  const bottomInset = useDataPageBottomInset();
  const reducedMotion = useReducedMotion();
  const followScrollBehavior = useRef<ScrollBehavior>('auto');
  const [inspected, setInspected] = useState<string | null>(null);
  const inspect = useCallback(
    (key: string) => {
      setFollowing(false);
      setInspected((current) => (current === key ? null : key));
    },
    [setFollowing],
  );
  const { isBottom, scrollDirection, isTop } = useScrollArea();
  const { viewportRef } = useScrollAreaViewport();
  const viewportElement = useScrollAreaViewportElement();
  const anchor = useRef<{
    id: CoreLogCursor;
    delta: number;
    firstId: CoreLogCursor | undefined;
  } | null>(null);
  const rowVirtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => viewportElement,
    getItemKey: (index) => coreLogRowKey(rows[index]),
    estimateSize: () => 110,
    paddingEnd: bottomInset,
    scrollPaddingEnd: bottomInset,
    overscan: 5,
    useFlushSync: false,
    useAnimationFrameWithResizeObserver: true,
  });
  // Following, the list scrolls to the newest row once its rows are measured.
  // Keeping the scroll position for each row measured above it would write
  // it between their measurements, so every row would lay out the page.
  rowVirtualizer.shouldAdjustScrollPositionOnItemSizeChange = following
    ? neverAdjust
    : undefined;
  const totalSize = rowVirtualizer.getTotalSize();
  const showRows = useDeferredValue(true, false);
  const isEntering = useEnteringRows(rows, coreLogRowKey);

  useEffect(() => {
    rowVirtualizer.measure();
  }, [rowVirtualizer]);
  useEffect(() => {
    if (scrollDirection === 'up' && !isBottom) setFollowing(false);
  }, [scrollDirection, isBottom, setFollowing]);
  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      // Start instantly; resuming follow mode animates, including size corrections.
      if (!following) followScrollBehavior.current = 'smooth';
      if (following) anchor.current = null;
      if (anchor.current) {
        if (rows !== logs.data) return;
        if (rows[0]?.id === anchor.current.firstId && logs.more) return;
        const index = rows.findIndex(
          (row) =>
            row.id.generation === anchor.current?.id.generation &&
            row.id.sequence === anchor.current?.id.sequence,
        );
        if (index >= 0) {
          const offset = rowVirtualizer.getOffsetForIndex(index, 'start');
          if (offset) {
            rowVirtualizer.scrollToOffset(offset[0] + anchor.current.delta);
          }
        }
        anchor.current = null;
      } else if (following && rows.length) {
        rowVirtualizer.scrollToIndex(rows.length - 1, {
          align: 'end',
          behavior: reducedMotion ? 'auto' : followScrollBehavior.current,
        });
      }
    });
    return () => cancelAnimationFrame(frame);
  }, [
    rows,
    logs.data,
    logs.more,
    following,
    rowVirtualizer,
    totalSize,
    reducedMotion,
  ]);
  useEffect(() => {
    if (
      logs.isLoading ||
      logs.loadingOlder ||
      logs.error ||
      logs.status?.error ||
      !logs.more ||
      rows !== logs.data
    ) {
      return;
    }
    const viewport = viewportRef.current;
    const fitsViewport =
      viewport && viewport.scrollHeight <= viewport.clientHeight;
    if (
      rows.length &&
      !fitsViewport &&
      (following || !isTop || (viewport?.scrollTop ?? 0) > 0)
    ) {
      return;
    }

    // Continue short or empty filtered pages even without a scrollbar.
    const timer = setTimeout(() => {
      const first = rowVirtualizer
        .getVirtualItems()
        .find((item) => item.end > (viewportRef.current?.scrollTop ?? 0));
      const row = first && rows[first.index];
      if (row && first) {
        anchor.current = {
          id: row.id,
          delta: (viewportRef.current?.scrollTop ?? 0) - first.start,
          firstId: rows[0]?.id,
        };
      }
      setFollowing(false);
      loadOlder();
    }, 100);
    return () => clearTimeout(timer);
  }, [
    logs.isLoading,
    logs.loadingOlder,
    logs.error,
    logs.status?.error,
    logs.more,
    logs.data,
    loadOlder,
    rows,
    following,
    isTop,
    rowVirtualizer,
    viewportRef,
    setFollowing,
  ]);

  return (
    <div data-slot="core-logs-viewer">
      {/* The deferred rows lag behind the loaded ones. */}
      {!logs.data.length && !logs.isLoading && (
        <EmptyState
          className="py-16"
          data-slot="logs-no-logs"
          message={
            logs.more ? m.logs_search_incomplete() : m.logs_empty_message()
          }
        />
      )}
      <div
        className="relative"
        data-slot="logs-virtual-list"
        style={{ height: totalSize }}
      >
        {showRows &&
          rowVirtualizer.getVirtualItems().map((item) => {
            const row = rows[item.index];
            if (!row) return null;
            const key = String(item.key);
            return (
              <LogVirtualItem
                key={item.key}
                ref={rowVirtualizer.measureElement}
                data-index={item.index}
                entering={isEntering(row)}
                style={{ transform: `translateY(${item.start}px)` }}
              >
                <CoreRecord
                  row={row}
                  detail={logs.detail}
                  expanded={inspected === key}
                  search={deferredSearch}
                  onInspect={inspect}
                />
              </LogVirtualItem>
            );
          })}
      </div>
    </div>
  );
}
