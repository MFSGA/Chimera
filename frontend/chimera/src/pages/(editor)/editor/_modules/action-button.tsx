import { Button } from '@chimera/ui/button';
import { cn } from '@chimera/utils';
import { ComponentProps } from 'react';

export default function ActionButton({
  className,
  ...props
}: ComponentProps<typeof Button>) {
  return (
    <Button
      className={cn('h-8 shrink-0 px-3 whitespace-nowrap', className)}
      {...props}
    />
  );
}
