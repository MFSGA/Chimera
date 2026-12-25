import type { Change, TaskData } from '../types';

export type Kind = 'retryProvider' | 'retryRule';
type Publish = (change: Change) => void;
export async function updateChild(
  kind: Kind,
  name: string,
  update: (name: string) => Promise<unknown>,
  publish: Publish,
) {
  const task: TaskData = {
    parentId: 'provider.update_all:' + kind,
    id: 'provider.update:' + kind + ':' + name,
    title: { text: name },
    status: 'running',
    source: 'provider',
  };
  publish({ type: 'task', task });
  try {
    await update(name);
    publish({ type: 'task', task: { ...task, status: 'succeeded' } });
  } catch (error) {
    publish({
      type: 'task',
      task: {
        ...task,
        status: 'failed',
        action: { kind, id: name },
        detail: String(error),
      },
    });
    throw error;
  }
}
export async function updateProviders(
  kind: Kind,
  names: string[],
  update: (name: string) => Promise<unknown>,
  publish: Publish,
) {
  if (!names.length) return;
  const id = 'provider.update_all:' + kind;
  const title =
    kind === 'retryProvider' ? 'activity_batch_proxy' : 'activity_batch_rule';
  publish({
    type: 'task',
    task: {
      id,
      title: { key: title },
      source: 'provider',
      status: 'running',
      progress: { done: 0, total: names.length },
    },
  });
  const results = await Promise.allSettled(
    names.map((name) => updateChild(kind, name, update, publish)),
  );
  if (results.some((r) => r.status === 'rejected')) {
    publish({
      type: 'upsert',
      notice: {
        key: id,
        source: 'provider',
        severity: 'warning',
        title: { key: 'activity_partial' },
        actions: [{ kind: 'tasks' }],
      },
    });
  } else publish({ type: 'remove', key: id });
  // Chimera also exposes the outcome through the existing BlockTask viewer.
  return results;
}
