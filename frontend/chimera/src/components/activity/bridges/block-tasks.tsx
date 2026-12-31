import type { Change, TaskData } from '../types';

export type Kind = 'retryProvider' | 'retryRule';
export const providerGroupId = (kind: Kind, profile: string) =>
  'provider.update_all:' + kind + ':' + encodeURIComponent(profile);
export const providerChildId = (kind: Kind, profile: string, name: string) =>
  'provider.update:' + kind + ':' + encodeURIComponent(profile) + ':' + name;
type Publish = (change: Change) => void;
export async function updateChild(
  kind: Kind,
  name: string,
  update: (name: string) => Promise<unknown>,
  publish: Publish,
  profile: string,
) {
  const task: TaskData = {
    parentId: providerGroupId(kind, profile),
    id: providerChildId(kind, profile, name),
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
        action: { kind, id: name, profile },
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
  profile: string,
) {
  if (!names.length) return;
  const id = providerGroupId(kind, profile);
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
    names.map((name) => updateChild(kind, name, update, publish, profile)),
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
