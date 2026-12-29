import { Button } from '@chimera/ui/button';
import Close from '~icons/material-symbols/close-rounded';
import * as m from '@/paraglide/messages';
import { ActivityAction } from './activity-action';
import { activityTime, sourceName, translate } from './activity-messages';
import { useActivity, usePublish } from './activity-provider';
import { selectHistory } from './activity-reducer';
import type { Notice } from './types';

function EventCard({ notice }: { notice: Notice }) {
  return (
    <article
      data-slot="activity-event"
      className="bg-surface-container flex items-center gap-3 rounded-xl p-3"
    >
      <div className="min-w-0 flex-1">
        <div className="text-on-surface-variant flex items-center justify-between gap-2 text-xs">
          <span>{sourceName(notice.source)}</span>
          <time dateTime={new Date(notice.updatedAt).toISOString()}>
            {activityTime(notice.updatedAt)}
          </time>
        </div>
        <p className="mt-1 line-clamp-3 text-sm wrap-anywhere">
          {translate(notice.title)}
        </p>
      </div>
      <ActivityAction notice={notice} />
    </article>
  );
}

// Only notices from the failed configuration bridge are installed in this
// window. Their archive, validity and expiry remain owned by the backend.
export function ActivityPanel() {
  const state = useActivity();
  const publish = usePublish();
  const history = selectHistory(state, Date.now()).filter(
    (item): item is Notice => 'candidate' in item && Boolean(item.candidate),
  );
  return (
    <section
      data-slot="activity-panel"
      className="bg-surface-container-low text-on-surface flex max-h-[min(640px,70dvh)] flex-col gap-2 rounded-3xl p-3 shadow-lg"
    >
      <div className="flex items-center justify-between px-1">
        <h2 className="text-base font-medium">{m.activity_title()}</h2>
        <Button
          icon
          className="h-8"
          variant="basic"
          aria-label={m.common_close()}
          onClick={() => publish({ type: 'panel', open: false })}
        >
          <Close className="size-5" />
        </Button>
      </div>
      <div
        className="min-h-0 space-y-2 overflow-auto"
        aria-label={m.activity_history()}
      >
        {history.map((notice) => (
          <EventCard key={notice.key} notice={notice} />
        ))}
      </div>
      <Button
        variant="basic"
        className="h-8"
        onClick={() => {
          publish({ type: 'panel', open: false });
          publish({ type: 'clear' });
        }}
      >
        {m.activity_clear({ count: history.length })}
      </Button>
    </section>
  );
}
