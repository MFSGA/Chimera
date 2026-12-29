import type { Virtualizer } from '@tanstack/react-virtual';
import type { ReactNode, Ref } from 'react';

// Legacy BasePage owns the scroll viewport. Its rows can wrap, so the
// browser's initial End target can move as the virtualizer measures them.
export function VirtualList({
  ref,
  label,
  virtualizer,
  children,
}: {
  ref?: Ref<HTMLDivElement>;
  label: string;
  virtualizer: Virtualizer<HTMLElement, Element>;
  children: (index: number) => ReactNode;
}) {
  return (
    <div
      ref={ref}
      role="region"
      aria-label={label}
      tabIndex={0}
      className="relative"
      style={{ height: virtualizer.getTotalSize() }}
      onKeyDown={(event) => {
        if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) {
          return;
        }
        if (event.key === 'End') {
          event.preventDefault();
          virtualizer.scrollToEnd();
        } else if (event.key === 'Home') {
          event.preventDefault();
          virtualizer.scrollToOffset(0);
        }
      }}
    >
      {virtualizer.getVirtualItems().map((item) => (
        <div
          key={item.key}
          ref={virtualizer.measureElement}
          data-index={item.index}
          className="absolute top-0 left-0 w-full"
          style={{
            transform: `translateY(${item.start - virtualizer.options.scrollMargin}px)`,
          }}
        >
          {children(item.index)}
        </div>
      ))}
    </div>
  );
}
