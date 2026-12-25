import { useCurrentProfileUid } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import RefreshRounded from '~icons/material-symbols/refresh-rounded';
import type { PropsWithChildren } from 'react';
import {
  ActivityProvider,
  useActivity,
  usePublish,
} from '@/components/activity/activity-provider';
import {
  updateChild,
  updateProviders,
  type Kind,
} from '@/components/activity/bridges/block-tasks';
import {
  useBlockTask,
  useBlockTaskContext,
} from '@/components/providers/block-task-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';

export function ProviderActivity({ children }: PropsWithChildren) {
  const profile = useCurrentProfileUid();
  return <ActivityProvider key={profile}>{children}</ActivityProvider>;
}

export function useProviderGroup(kind: Kind) {
  const group = kind === 'retryProvider' ? 'proxies' : 'rules';
  const key = 'update-' + group + '-provider';
  const id = 'provider.update_all:' + kind;
  const { tasks } = useActivity();
  const publish = usePublish();
  const parent = tasks.find((task) => task.id === id);
  const children = new Map(
    tasks.filter((task) => task.parentId === id).map((task) => [task.id, task]),
  );
  const child = (name: string) =>
    children.get('provider.update:' + kind + ':' + name);
  const task = useBlockTask(key, (work: () => Promise<void>) => work());

  // A refresh from the detail card also settles the corresponding list item.
  // The debug viewer must keep the group failed until its last error clears.
  const updateMember = async (name: string, update: () => Promise<unknown>) => {
    const member = child(name);
    if (!member) return update();
    await task.execute(async () => {
      await updateChild(kind, name, update, publish);
      if (
        [...children.values()].some(
          (other) => other !== member && other.status === 'failed',
        )
      ) {
        throw new Error(m.activity_partial());
      }
    });
  };
  return { group, key, parent, child, updateMember, task };
}

export function useProviderBatch(
  kind: Kind,
  names: string[],
  update: (name: string) => Promise<unknown>,
) {
  const { group, key, parent, child, updateMember, task } =
    useProviderGroup(kind);
  const publish = usePublish();
  const { run, getTask } = useBlockTaskContext();
  const busy = names.some(
    (name) => getTask(key + '-' + name)?.status === 'pending',
  );
  const updateOne = (name: string) => run(key + '-' + name, () => update(name));
  const execute = useLockFn(async (name?: string) => {
    if (busy || task.isPending || names.length === 0) return;
    try {
      if (name !== undefined) {
        await updateMember(name, () => updateOne(name));
        return;
      }
      await task.execute(async () => {
        const results = await updateProviders(kind, names, updateOne, publish);
        const failure = results?.find((result) => result.status === 'rejected');
        if (failure) throw failure.reason;
      });
    } catch {
      // The failed child and the group summary remain visible for retry.
    }
  });
  return { group, parent, child, execute, busy, pending: task.isPending };
}

type Batch = ReturnType<typeof useProviderBatch>;

export function BatchSummary({ batch }: { batch: Batch }) {
  const progress = batch.parent?.progress;
  if (!progress) return null;
  const failed = batch.parent?.status === 'failed';
  return (
    <div
      role="status"
      data-slot="providers-update-summary"
      data-provider-kind={batch.group}
      className="text-on-surface-variant flex flex-wrap items-center gap-x-3 gap-y-1 px-1 pb-2 text-sm"
    >
      <span>
        {m.activity_completed({ done: progress.done, total: progress.total })}
      </span>
      {!!progress.failed && (
        <span className="text-error">
          {m.activity_failed()} {progress.failed}
        </span>
      )}
      {failed && progress.done > 0 && (
        <span className="text-error font-medium">{m.activity_partial()}</span>
      )}
    </div>
  );
}

export function ProviderCardFooter({
  name,
  batch,
  onRefresh,
  loading,
  error,
}: {
  name: string;
  batch: Batch;
  onRefresh: () => void;
  loading: boolean;
  error: boolean;
}) {
  const result = batch.child(name);
  const retry = result?.status === 'failed';
  // Error strings can include subscription URLs. Only display the HTTP code.
  const status = result?.detail?.match(
    /\bHTTP(?:\/\d(?:\.\d)?)?\s+([45]\d{2})\b/i,
  )?.[1];
  const action = {
    'aria-label': retry ? m.activity_retry() + ' ' + name : name,
    'data-provider-name': name,
    'data-error': String(error),
    'data-loading': String(loading),
    loading,
    disabled: batch.pending || (!!result && batch.busy),
    onClick: () => (result ? batch.execute(name) : onRefresh()),
  };
  return (
    <div className="flex flex-wrap items-center justify-end gap-2">
      {result && (
        <span
          data-slot="providers-update-result"
          data-provider-name={name}
          className={
            retry
              ? 'text-error text-xs font-medium'
              : 'text-on-surface-variant text-xs'
          }
        >
          {retry
            ? m.activity_failed()
            : result.status === 'succeeded'
              ? m.activity_done()
              : m.activity_running()}
        </span>
      )}
      {retry && status && (
        <span className="text-error text-xs">HTTP {status}</span>
      )}
      {retry ? (
        <Button
          {...action}
          variant="stroked"
          className="h-8 px-3 text-xs"
          data-slot="providers-item-retry"
        >
          {m.activity_retry()}
        </Button>
      ) : (
        <Button
          {...action}
          variant="basic"
          icon
          className="size-6"
          data-slot="providers-item-update"
        >
          <RefreshRounded />
        </Button>
      )}
    </div>
  );
}
