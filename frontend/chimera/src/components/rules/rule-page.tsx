import type { ClashRule } from '@chimera/interface';
import { useVirtualizer } from '@tanstack/react-virtual';
import { useCallback } from 'react';
import ContentDisplay from '@/components/base/content-display';
import { VirtualList } from '@/components/base/virtual-list';
import { useScrollMargin } from '@/pages/(main)/main/_modules/use-scroll-margin';
import * as m from '@/paraglide/messages';
import RuleItem from './rule-item';

interface RulePageProps {
  data: ClashRule[];
  viewportElement: HTMLElement | null;
  searchText?: string;
}

export const RulePage = ({
  data,
  viewportElement,
  searchText,
}: RulePageProps) => {
  const { ref: container, scrollMargin } = useScrollMargin(viewportElement);
  const getItemKey = useCallback(
    (index: number) => {
      const item = data[index];
      return `${item.type}-${item.payload}-${item.proxy}-${index}`;
    },
    [data],
  );
  const rowVirtualizer = useVirtualizer({
    count: data.length,
    scrollMargin,
    getScrollElement: () => viewportElement,
    getItemKey,
    estimateSize: () => 49,
    overscan: 10,
    useFlushSync: false,
    useAnimationFrameWithResizeObserver: true,
  });

  return data.length ? (
    <div className="h-full">
      <div className="sticky top-0 z-10 grid grid-cols-[5rem_10rem_minmax(0,1fr)_10rem] gap-4 border-b border-black/5 px-8 py-3 text-sm font-bold backdrop-blur-md dark:border-white/5">
        <div>{m.rules_column_index()}</div>
        <div>{m.rules_column_type()}</div>
        <div>{m.rules_column_payload()}</div>
        <div>{m.rules_column_proxy()}</div>
      </div>

      <VirtualList
        ref={container}
        label={m.navbar_label_rules()}
        virtualizer={rowVirtualizer}
      >
        {(index) => (
          <RuleItem index={index} value={data[index]} searchText={searchText} />
        )}
      </VirtualList>
    </div>
  ) : (
    <ContentDisplay className="absolute" message={m.rules_empty_message()} />
  );
};

export default RulePage;
