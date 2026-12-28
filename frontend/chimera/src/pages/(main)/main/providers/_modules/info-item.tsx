import {
  Item,
  ItemContent,
  ItemTitle,
  ItemValue,
} from '@chimera/ui/item-group';
import type { PropsWithChildren } from 'react';

/** One labelled fact about a provider, such as its type or last update. */
export const InfoItem = ({
  label,
  children,
}: PropsWithChildren<{ label: string }>) => {
  return (
    <Item className="min-h-14 py-3">
      <ItemContent>
        <ItemTitle className="text-sm">{label}</ItemTitle>
      </ItemContent>

      <ItemValue className="text-on-surface max-w-[60%] text-right font-semibold wrap-anywhere whitespace-normal">
        {children}
      </ItemValue>
    </Item>
  );
};
