/**
 * Browser hook contract. Start each provider with its own keys, then compare
 * its live consumers with the mock's reads and committed bytes. A stale key,
 * a lost draft or a write over a failed read must be observable here.
 * The generated Tauri bindings run against an in-memory IPC fixture.
 */
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import type { PropsWithChildren } from 'react';
import { expect, test, type TestContext } from 'vitest';
import { cleanup, renderHook } from 'vitest-browser-react';
import { useKvStorage } from '../src/hooks/use-kv-storage';
import { events } from '../src/ipc/bindings';
import { KvStorageProvider } from '../src/provider/kv-storage-provider';

function createBackend(onTestFinished: TestContext['onTestFinished']) {
  const a = `a-${crypto.randomUUID()}`;
  const b = `b-${crypto.randomUUID()}`;
  const backend = {
    a,
    b,
    values: new Map<string, string | null>([
      [a, null],
      [b, null],
    ]),
    revision: 0,
    failRead: false,
    failWrite: false,
    reads: [] as string[],
    writes: [] as { key: string; value: string }[],
    writeGates: [] as Promise<void>[],
  };
  for (const key of [a, b]) {
    onTestFinished(() => localStorage.removeItem(`nyanpasu-kv-:${btoa(key)}`));
  }
  // The store can catch an unexpected rejection and show a fallback.
  const unexpected: string[] = [];
  onTestFinished(() => {
    expect(unexpected).toEqual([]);
  });
  onTestFinished(() => clearMocks());
  mockIPC(
    async (method, params) => {
      const { key, value, expectedRevision } = (params ?? {}) as Record<
        string,
        unknown
      >;
      if (typeof key === 'string' && backend.values.has(key)) {
        if (method === 'get_storage_item') {
          backend.reads.push(key);
          // Backend string errors exercise the generated Result wrapper.
          if (backend.failRead) return Promise.reject('read failed');
          return { value: backend.values.get(key), revision: backend.revision };
        }
        if (method === 'set_storage_item' && typeof value === 'string') {
          backend.writes.push({ key, value });
          await backend.writeGates.shift();
          if (backend.failWrite) return Promise.reject('write failed');
          // Revisions are checked and assigned at commit time.
          if (expectedRevision !== backend.revision) {
            return Promise.reject('RevisionConflict');
          }
          backend.values.set(key, value);
          backend.revision += 1;
          return backend.revision;
        }
      }
      unexpected.push(`${method} ${key}`);
      throw new Error(`Unexpected IPC command ${method} for ${key}`);
    },
    { shouldMockEvents: true },
  );
  return backend;
}

async function mountStorage<T>(
  useHook: () => T,
  onTestFinished: TestContext['onTestFinished'],
) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  onTestFinished(() => client.clear());
  onTestFinished(() => cleanup());

  // The provider stays while the hook under it unmounts and mounts again.
  let shown = true;
  const Root = ({ children }: PropsWithChildren) => (
    <QueryClientProvider client={client}>
      <KvStorageProvider>{shown && children}</KvStorageProvider>
    </QueryClientProvider>
  );
  const hook = await renderHook(useHook, { wrapper: Root });
  const remount = async () => {
    shown = false;
    await hook.rerender();
    shown = true;
    await hook.rerender();
  };
  return { hook, remount };
}

test('a key switched to with the same text decodes with its own migration', async ({
  onTestFinished,
}) => {
  const backend = createBackend(onTestFinished);
  const { a, b } = backend;
  backend.values.set(a, '1');
  backend.values.set(b, '1');
  let key = a;
  const { hook } = await mountStorage(
    () => useKvStorage(key, '', { migrate: (value) => `${key}:${value}` }),
    onTestFinished,
  );
  await expect.poll(() => hook.result.current[0]).toBe(`${a}:1`);

  key = b;
  await hook.rerender();
  await expect.poll(() => hook.result.current[0]).toBe(`${b}:1`);

  key = a;
  await hook.rerender();
  expect(hook.result.current[0]).toBe(`${a}:1`);
  expect(hook.result.current[2].isLoading).toBe(false);
  expect(backend.reads).toEqual([a, b]);
});

test('a write finishing after a key switch only updates its original key', async ({
  onTestFinished,
}) => {
  const backend = createBackend(onTestFinished);
  const { a, b } = backend;
  backend.values.set(a, '"a1"');
  backend.values.set(b, '"b1"');
  let key = a;
  const { hook } = await mountStorage(
    () => useKvStorage(key, ''),
    onTestFinished,
  );
  await expect.poll(() => hook.result.current[0]).toBe('a1');

  const write = Promise.withResolvers<void>();
  backend.writeGates.push(write.promise);
  const pending = hook.result.current[1]('a2');
  onTestFinished(async () => {
    write.resolve();
    await pending;
  });
  await expect.poll(() => backend.writes).toEqual([{ key: a, value: '"a2"' }]);
  await expect.poll(() => hook.result.current[0]).toBe('a2');
  expect(backend.values.get(a)).toBe('"a1"');

  key = b;
  await hook.rerender();
  await expect.poll(() => hook.result.current[0]).toBe('b1');
  write.resolve();
  expect(await pending).toBe(true);
  expect(backend.values.get(a)).toBe('"a2"');
  expect(backend.values.get(b)).toBe('"b1"');
  expect(hook.result.current[0]).toBe('b1');

  key = a;
  await hook.rerender();
  expect(hook.result.current[0]).toBe('a2');
  expect(hook.result.current[2].isLoading).toBe(false);
  expect(backend.reads).toEqual([a, b]);
});

test('read failure blocks writes until explicit refresh succeeds', async ({
  onTestFinished,
}) => {
  const backend = createBackend(onTestFinished);
  const key = backend.a;
  backend.values.set(key, '"stored"');
  backend.failRead = true;
  const { hook, remount } = await mountStorage(
    () => useKvStorage(key, 'fallback'),
    onTestFinished,
  );
  await expect.poll(() => hook.result.current[2].readError).toBe('read failed');
  expect(hook.result.current[0]).toBe('fallback');
  expect(hook.result.current[2].isLoading).toBe(false);
  await remount();
  expect(backend.reads).toEqual([key]);
  expect(await hook.result.current[1]('unsafe')).toBe(false);
  expect(backend.writes).toEqual([]);
  expect(backend.values.get(key)).toBe('"stored"');

  backend.failRead = false;
  await hook.result.current[2].refresh();
  await expect.poll(() => hook.result.current[0]).toBe('stored');
  expect(hook.result.current[2].readError).toBeNull();
  expect(backend.reads).toEqual([key, key]);
  expect(await hook.result.current[1]('edited')).toBe(true);
  expect(backend.values.get(key)).toBe('"edited"');
});

test('write failure keeps the shared draft until retry confirms the latest snapshot', async ({
  onTestFinished,
}) => {
  const backend = createBackend(onTestFinished);
  const key = backend.a;
  const initial = { a: false, b: false };
  backend.values.set(key, JSON.stringify(initial));
  const { hook } = await mountStorage(
    () =>
      [
        useKvStorage(key, initial),
        useKvStorage(key, initial),
        useKvStorage(key, initial, { confirmedOnly: true }),
      ] as const,
    onTestFinished,
  );
  await expect.poll(() => hook.result.current[0][2].isLoading).toBe(false);
  expect(backend.reads).toEqual([key]);
  backend.failWrite = true;
  expect(
    await hook.result.current[0][1]((prev) => ({ ...prev, a: true })),
  ).toBe(false);
  const shown = () => hook.result.current.map(([value]) => value);
  const draft = { a: true, b: false };
  await expect.poll(shown).toEqual([draft, draft, initial]);
  expect(backend.values.get(key)).toBe(JSON.stringify(initial));

  backend.failWrite = false;
  expect(
    await hook.result.current[1][1]((prev) => ({ ...prev, b: true })),
  ).toBe(true);
  const saved = { a: true, b: true };
  await expect.poll(shown).toEqual([saved, saved, saved]);
  expect(backend.values.get(key)).toBe(JSON.stringify(saved));
  expect(backend.writes).toEqual([
    { key, value: JSON.stringify(draft) },
    { key, value: JSON.stringify(saved) },
  ]);
});

test('a storage resync rereads every key used so far without a mount', async ({
  onTestFinished,
}) => {
  const backend = createBackend(onTestFinished);
  const { a, b } = backend;
  backend.values.set(a, '"a1"');
  backend.values.set(b, '"b1"');
  let showB = true;
  const { hook } = await mountStorage(
    () => [useKvStorage(a, ''), useKvStorage(showB ? b : a, '')] as const,
    onTestFinished,
  );
  const shown = () => hook.result.current.map(([value]) => value);
  await expect.poll(shown).toEqual(['a1', 'b1']);
  expect(backend.reads).toEqual([a, b]);
  showB = false;
  await hook.rerender();
  expect(shown()).toEqual(['a1', 'a1']);

  // Commits whose events were lost while b was hidden.
  backend.values.set(a, '"a2"');
  backend.values.set(b, '"b2"');
  backend.revision = 5;
  await events.storageResyncEvent.emit({});

  await expect.poll(shown).toEqual(['a2', 'a2']);
  expect(backend.reads).toEqual([a, b, a, b]);
  showB = true;
  await hook.rerender();
  expect(shown()).toEqual(['a2', 'b2']);
  expect(backend.reads).toEqual([a, b, a, b]);
});
