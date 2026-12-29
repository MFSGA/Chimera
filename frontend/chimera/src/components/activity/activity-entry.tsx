import { cn } from '@chimera/ui';
import { ActivityEntryButton } from '@chimera/ui/activity-entry-button';
import {
  Drawer,
  DrawerContent,
  DrawerHandle,
  DrawerTitle,
} from '@chimera/ui/drawer';
import { Popover, PopoverContent, PopoverTrigger } from '@chimera/ui/popover';
import { cva } from 'class-variance-authority';
import { useEffect, useState } from 'react';
import useIsMobile from '@/hooks/use-is-moblie';
import * as m from '@/paraglide/messages';
import { ActivityPanel } from './activity-panel';
import { useActivity, usePublish } from './activity-provider';
import {
  pending,
  selectAttentionCount,
  selectRunningTasks,
} from './activity-reducer';

/** Transparent outer shell matching `menuContentVariants({ variant: 'launcher' })` — no enclosing shade card. */
const shadeShellVariants = cva([
  'overflow-visible rounded-none border-0 bg-transparent shadow-none backdrop-blur-none',
  'supports-[backdrop-filter]:bg-transparent supports-[backdrop-filter]:backdrop-blur-none',
  '[@media(prefers-reduced-transparency:reduce)]:bg-transparent',
  'contrast-more:border-0 contrast-more:bg-transparent',
]);

export function useRunningTasks() {
  const state = useActivity();
  const [, tick] = useState(0);
  useEffect(() => {
    const now = Date.now();
    const deadlines = state.tasks
      .flatMap((t) => [t.startedAt + 1000, t.updatedAt + 2000])
      .filter((time) => time > now);
    if (!deadlines.length) return;
    const timer = setTimeout(
      () => tick((n) => n + 1),
      Math.min(...deadlines) - now,
    );
    return () => clearTimeout(timer);
  });
  return selectRunningTasks(state, Date.now());
}

// This port installs only the session's configuration feedback bridge.
// Other activities continue to use their existing, scoped providers.
export function ActivityEntry() {
  const { notices } = useActivity();
  return notices.some((notice) => notice.candidate) ? (
    <ConfigurationActivity />
  ) : null;
}

function ConfigurationActivity() {
  const state = useActivity();
  const publish = usePublish();
  const mobile = useIsMobile();
  const running = useRunningTasks();
  const progress = running.length === 1 ? running[0].progress : undefined;
  const count = selectAttentionCount(state);
  const unread =
    state.notices.some((n) => n.seenRevision < n.revision) ||
    state.tasks.some((t) => !pending(t) && !t.seen);
  const setOpen = (open: boolean) => publish({ type: 'panel', open });
  const entry = (
    <ActivityEntryButton
      label={m.activity_entry({ attention: count, running: running.length })}
      expanded={state.open}
      count={count}
      unread={unread}
      running={running.length > 0}
      value={
        progress?.total ? (100 * progress.done) / progress.total : undefined
      }
      className={cn(
        'hover:bg-primary-container dark:hover:bg-on-primary size-8',
        state.open &&
          'bg-on-primary-container/20 text-on-primary-container hover:bg-on-primary-container/20',
      )}
      onClick={mobile ? () => setOpen(true) : undefined}
    />
  );
  const panel = <ActivityPanel />;
  if (mobile) {
    return (
      <>
        {entry}
        <Drawer open={state.open} onOpenChange={setOpen}>
          <DrawerContent
            aria-describedby={undefined}
            className="bg-surface-container-low dark:bg-surface-container max-h-[82dvh]"
          >
            <DrawerHandle aria-label={m.common_close()} />
            <DrawerTitle className="sr-only">{m.activity_title()}</DrawerTitle>
            {panel}
          </DrawerContent>
        </Drawer>
      </>
    );
  }
  return (
    <Popover open={state.open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>{entry}</PopoverTrigger>
      <PopoverContent
        align="end"
        className={cn(
          'h-auto max-h-[min(640px,calc(100dvh-56px))] w-100 max-w-[calc(100vw-24px)] p-0',
          shadeShellVariants(),
        )}
        aria-label={m.activity_title()}
      >
        {panel}
      </PopoverContent>
    </Popover>
  );
}
