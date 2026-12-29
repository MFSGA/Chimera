import { cn } from '@chimera/utils';
import { cva } from 'class-variance-authority';
import { motion, useReducedMotion } from 'motion/react';
import { Slot } from 'radix-ui';
import type { ComponentProps } from 'react';

export const menuItemVariants = cva(
  [
    'relative flex cursor-pointer items-center justify-start outline-hidden select-none',
    'data-[disabled]:pointer-events-none data-[disabled]:opacity-38',
  ],
  {
    variants: {
      variant: {
        default: [
          'rounded-medium gap-2.5 px-3 text-sm',
          'transition-colors duration-150 motion-reduce:transition-none',
          'hover:bg-on-surface/8 data-[highlighted]:bg-on-surface/8',
        ],
        launcher: [
          'min-h-12 gap-3 px-4 py-3 text-sm',
          'rounded-extra-large',
          'bg-surface-container-high text-on-surface border border-outline-variant/50',
          'shadow-sm shadow-shadow/15',
          'overflow-hidden',
          'after:pointer-events-none after:absolute after:inset-0 after:bg-current after:opacity-0',
          'after:transition-opacity after:duration-150 motion-reduce:after:transition-none',
          'hover:after:opacity-8 data-[highlighted]:after:opacity-8',
        ],
      },
      density: {
        comfortable: '',
        compact: '',
      },
      openHighlight: {
        true: '',
        false: '',
      },
      checkedHighlight: {
        true: '',
        false: '',
      },
    },
    compoundVariants: [
      {
        variant: 'default',
        density: 'comfortable',
        className: 'min-h-12 py-2.5',
      },
      {
        variant: 'default',
        density: 'compact',
        className: 'min-h-10 py-1.5',
      },
      {
        variant: 'default',
        openHighlight: true,
        className: 'data-[state=open]:bg-on-surface/8',
      },
      {
        variant: 'launcher',
        openHighlight: true,
        className: 'data-[state=open]:after:opacity-8',
      },
      {
        checkedHighlight: true,
        className: [
          'data-[state=checked]:bg-primary-container data-[state=checked]:text-on-primary-container',
          'data-[state=indeterminate]:bg-primary-container data-[state=indeterminate]:text-on-primary-container',
        ],
      },
    ],
    defaultVariants: {
      variant: 'default',
      density: 'comfortable',
      openHighlight: false,
      checkedHighlight: false,
    },
  },
);

const MotionSlot = motion.create(Slot.Root);

const menuSurfaceVariants = cva([
  'relative z-50 w-full overflow-auto rounded',
  'dark:text-on-surface',
  'bg-inverse-on-surface dark:bg-surface',
  'shadow-background shadow-sm',
  'border-outline-variant/50 dark:border-outline-variant/15 border',
]);

/** The shared popup surface and opening motion for project menus. */
export function MenuSurface({
  asChild,
  children,
  className,
  style,
  ...props
}: ComponentProps<typeof motion.div> & { asChild?: boolean }) {
  const reduceMotion = useReducedMotion();
  const Surface = asChild ? MotionSlot : motion.div;

  return (
    <Surface
      className={cn(menuSurfaceVariants(), className)}
      style={{
        ...style,
        maxHeight: 'var(--radix-popper-available-height)',
        transformOrigin:
          'var(--radix-menubar-content-transform-origin, ' +
          'var(--radix-dropdown-menu-content-transform-origin, ' +
          'var(--radix-dropdown-menu-sub-content-transform-origin, ' +
          'var(--radix-popper-transform-origin, top))))',
      }}
      initial={reduceMotion ? false : { opacity: 0, scaleY: 0.9 }}
      animate={{ opacity: 1, scaleY: 1 }}
      exit={{ opacity: 0, scaleY: 0.9 }}
      transition={
        reduceMotion
          ? { duration: 0 }
          : { type: 'spring', bounce: 0, duration: 0.35 }
      }
      {...props}
    >
      {children}
    </Surface>
  );
}
