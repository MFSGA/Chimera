import { cn } from '@chimera/ui';
import { observeElementRect, useVirtualizer } from '@tanstack/react-virtual';
import { useCallback, useDeferredValue, useEffect } from 'react';
import ContentDisplay from '@/components/base/content-display';
import { VirtualList } from '@/components/base/virtual-list';
import * as m from '@/paraglide/messages';
import LogItem from './log-item';
import { useLogContext } from './log-provider';

export const LogList = ({
  viewportElement,
}: {
  viewportElement: HTMLElement | null;
}) => {
  const { logs } = useLogContext();
  const rows = useDeferredValue(logs);
  const count = rows?.length ?? 0;
  const getItemKey = useCallback(
    (index: number) => rows?.[index].id ?? index,
    [rows],
  );
  const rowVirtualizer = useVirtualizer({
    count,
    getScrollElement: () => viewportElement,
    getItemKey,
    estimateSize: () => 110,
    overscan: 5,
    useFlushSync: false,
    useAnimationFrameWithResizeObserver: true,
    anchorTo: 'end',
    followOnAppend: true,
    observeElementRect: (instance, notify) =>
      observeElementRect(instance, (rect) => {
        // A shorter viewport can move the tail out of view without a scroll.
        const previous = instance.scrollRect;
        const following =
          previous &&
          instance.getTotalSize() - (instance.scrollOffset ?? 0) <=
            previous.height + 1;
        notify(rect);
        if (following && rect.height < previous.height) instance.scrollToEnd();
      }),
  });

  // The log window drops old rows as new ones arrive. Don't retain their
  // measurements for the entire lifetime of the page.
  useEffect(() => {
    const sizes = rowVirtualizer.itemSizeCache;
    if (sizes.size <= count) return;
    const retained = new Set(rows?.map((row) => row.id));
    for (const key of sizes.keys()) {
      if (!retained.has(String(key))) sizes.delete(key);
    }
  }, [rows, count, rowVirtualizer]);

  // Start at the tail on mount or after clearing. Subsequent appends only
  // follow if the reader is still at the bottom.
  const hasRows = count > 0;
  useEffect(() => {
    if (!viewportElement || !hasRows) return;
    const frame = requestAnimationFrame(() => rowVirtualizer.scrollToEnd());
    return () => cancelAnimationFrame(frame);
  }, [viewportElement, hasRows, rowVirtualizer]);

  return rows?.length ? (
    <VirtualList label={m.navbar_label_logs()} virtualizer={rowVirtualizer}>
      {(index) => (
        <LogItem
          className={cn(index !== 0 && 'border-t border-zinc-500')}
          value={rows[index]}
        />
      )}
    </VirtualList>
  ) : (
    <ContentDisplay className="absolute" message={m.logs_empty_message()} />
  );
};
