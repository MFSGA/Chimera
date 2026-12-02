import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createBlockTaskStore } from '../src/components/providers/block-task-store';

test('unrelated tasks preserve the identity of a keyed snapshot', async () => {
  const store = createBlockTaskStore();
  await store.run('a', async () => 12);
  const a = store.getTasks().a;
  const previous = store.getTasks();
  await store.run('b', async () => 34);
  assert.equal(store.getTasks().a, a);
  assert.notEqual(store.getTasks(), previous);
  assert.equal(previous.b, undefined);
  assert.equal(store.getTasks().b.data, 34);
});

test('pending task cannot be cleared or overlapped by another caller', async () => {
  const store = createBlockTaskStore();
  let resolve!: (value: number) => void;
  const result = store.run(
    'same',
    () =>
      new Promise<number>((done) => {
        resolve = done;
      }),
  );
  assert.equal(store.getTasks().same.status, 'pending');
  store.clearTask('same');
  assert.equal(store.getTasks().same.status, 'pending');
  await assert.rejects(
    store.run('same', async () => 99),
    /already pending/,
  );
  resolve(42);
  assert.equal(await result, 42);
  assert.equal(store.getTasks().same.status, 'success');
  assert.equal(store.getTasks().same.data, 42);
  store.clearTask('same');
  assert.equal(store.getTasks().same, undefined);
});

test('failure is observable and the same key can be retried; unsubscribe is respected', async () => {
  const store = createBlockTaskStore();
  let notifications = 0;
  const unsubscribe = store.subscribe(() => {
    notifications++;
  });
  await assert.rejects(
    store.run('failure', async () => {
      throw new Error('failed');
    }),
    /failed/,
  );
  assert.equal(store.getTasks().failure.status, 'error');
  assert.equal(store.getTasks().failure.error?.message, 'failed');
  assert.equal(notifications, 2);
  unsubscribe();
  await store.run('failure', async () => 'ok');
  assert.equal(store.getTasks().failure.data, 'ok');
  assert.equal(notifications, 2);
});
