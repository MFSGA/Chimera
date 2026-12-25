import assert from 'node:assert/strict';
import { QueryClient } from '@tanstack/react-query';
import { test, type TestContext } from 'vitest';
import {
  clearKvStorageLocalCache,
  createKvStorageStore,
  createLocalKvStorageApi,
} from '../src/provider/kv-storage-provider';

function environment(t: TestContext) {
  const values = new Map<string, string>();
  const window = new EventTarget();
  const descriptors = ['localStorage', 'window'].map(
    (key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)] as const,
  );
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      get length() {
        return values.size;
      },
      key: (index: number) => [...values.keys()][index] ?? null,
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
    },
  });
  Object.defineProperty(globalThis, 'window', {
    configurable: true,
    value: window,
  });
  t.onTestFinished(() => {
    for (const [key, descriptor] of descriptors) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else Reflect.deleteProperty(globalThis, key);
    }
  });
  return { values, window };
}
const key = 'nyanpasu-kv-:' + btoa('theme');

test('local persistence reads and writes only browser-owned values', async (t) => {
  const { values } = environment(t);
  values.set(key, '"dark"');
  const api = createLocalKvStorageApi();
  const cache = new QueryClient();
  const store = createKvStorageStore(cache, api, 1, () => true, false);
  const stop = store.connect();
  t.onTestFinished(() => {
    stop();
    cache.clear();
  });
  await store.refresh('theme');
  assert.equal(store.peek('theme')?.value, '"dark"');
  assert.equal(
    await store.write('theme', '"light"', () => store.currentRevision()),
    true,
  );
  assert.equal(values.get(key), '"light"');
  assert.equal(store.peek('theme')?.draft, null);
});

test('local adapter refuses stale revision after an external value change', async (t) => {
  const { values } = environment(t);
  values.set(key, '"dark"');
  const api = createLocalKvStorageApi();
  const initial = await api.getStorageItem('theme');
  assert.equal(initial.status, 'ok');
  if (initial.status !== 'ok') throw new Error('read failed');
  values.set(key, '"external"');
  const result = await api.setStorageItem(
    'theme',
    '"stale"',
    initial.data.revision,
  );
  assert.deepEqual(result, { status: 'error', error: 'RevisionConflict' });
  assert.equal(values.get(key), '"external"');
});

test('browser session closure prevents queued writes from restoring cleared values', async (t) => {
  const { values } = environment(t);
  let active = true;
  const isActive = () => active;
  const cache = new QueryClient();
  const store = createKvStorageStore(
    cache,
    createLocalKvStorageApi(isActive),
    1,
    isActive,
    false,
  );
  const stop = store.connect();
  t.onTestFinished(() => {
    stop();
    cache.clear();
  });
  await store.refresh('theme');
  const write = store.write('theme', '"pending"');
  active = false;
  clearKvStorageLocalCache();
  cache.clear();
  assert.equal(await write, false);
  assert.equal(values.has(key), false);
  assert.equal(store.peek('theme'), undefined);
});

test('local storage event triggers resync and listener releases', async (t) => {
  const { window, values } = environment(t);
  const cache = new QueryClient();
  const store = createKvStorageStore(
    cache,
    createLocalKvStorageApi(),
    1,
    () => true,
    false,
  );
  const stop = store.connect();
  t.onTestFinished(() => {
    stop();
    cache.clear();
  });
  await store.refresh('theme');
  values.set(key, '"other-tab"');
  const event = Object.assign(new Event('storage'), { key });
  window.dispatchEvent(event);
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(store.peek('theme')?.value, '"other-tab"');
  stop();
  values.set(key, '"later"');
  window.dispatchEvent(event);
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(store.peek('theme')?.value, '"other-tab"');
});
