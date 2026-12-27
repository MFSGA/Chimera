import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { runInNewContext } from 'node:vm';
import {
  refreshApplicationRoot,
  refreshDashboardDocument,
} from './specs/dashboard-refresh.ts';

const path = '/main/dashboard';

// Model the old window, a gap without an app root and the replacement.
// No native reload or storage behavior is simulated as desktop evidence.
function fixture(
  t: TestContext,
  frames: ('old' | 'empty' | 'unmarked' | 'new' | 'wrong' | Error)[],
  markError?: Error,
  legacy: boolean | string = false,
) {
  const calls: string[] = [];
  let frame = 'old';
  const documentElement = {
    setAttribute(name: string, value: string) {
      assert.equal(name, 'data-e2e-dashboard-reload');
      assert.equal(value, '');
      calls.push('mark');
      if (markError) throw markError;
    },
    removeAttribute(name: string) {
      assert.equal(name, 'data-e2e-dashboard-reload');
      calls.push('cleanup');
    },
  };
  const driver = {
    async execute(script: (...args: unknown[]) => unknown, ...args: unknown[]) {
      // Run the actual page-side callbacks in a separate context like WebDriver.
      return runInNewContext('(' + script.toString() + ')(...args)', {
        args,
        document: {
          documentElement,
          querySelector(selector: string) {
            assert.equal(selector, '[data-slot="app-root"]');
            calls.push('read');
            return frame === 'empty' ? null : {};
          },
        },
        performance: {
          timeOrigin: ['old', 'unmarked'].includes(frame) ? 123 : 456,
        },
        location: { pathname: frame === 'wrong' ? '/main/settings' : path },
      });
    },
    async refresh() {
      calls.push('refresh');
    },
    async findElements(by: string, css: string) {
      assert.equal(by, 'css selector');
      assert.equal(
        css,
        typeof legacy === 'string'
          ? `html:not([data-e2e-dashboard-reload]) ${legacy}`
          : legacy
            ? 'html:not([data-e2e-dashboard-reload]) #root'
            : 'html:not([data-e2e-dashboard-reload]) [data-slot="app-root"]',
      );
      calls.push('find');
      const value = frames.shift();
      if (value instanceof Error) throw value;
      frame = value ?? 'old';
      return frame === 'old' || frame === 'empty' ? [] : [{}];
    },
    async waitUntil(
      read: () => Promise<unknown>,
      options: { timeout: number },
    ) {
      assert.equal(options.timeout, legacy ? 30000 : 5000);
      while (frames.length) {
        const result = await read();
        if (result) return result;
      }
      throw new Error('fixture deadline');
    },
  };
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'browser');
  Object.defineProperty(globalThis, 'browser', {
    value: driver,
    configurable: true,
  });
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'browser', previous);
    else Reflect.deleteProperty(globalThis, 'browser');
  });
  return calls;
}

test('the old editor, a blank page and a hidden Save button cannot satisfy the reload', async (t) => {
  const save = '#root [data-slot="profile-editor-save"]';
  const calls = fixture(
    t,
    ['old', 'empty', 'unmarked', 'new', 'new'],
    undefined,
    save,
  );
  let reads = 0;
  let shown = 0;
  await refreshApplicationRoot(
    async () => ({
      readyState: 'complete',
      timeOrigin: ++reads === 1 ? 123 : 456,
    }),
    save,
    async () => ++shown === 2,
  );
  assert.equal(reads, 3);
  assert.equal(shown, 2);
  assert.deepEqual(calls, [
    'mark',
    'refresh',
    'find',
    'find',
    'find',
    'find',
    'find',
  ]);
});

test('a single refresh waits for a replacement root before executing script', async (t) => {
  const calls = fixture(t, ['old', 'empty', 'new']);
  await refreshDashboardDocument(path);
  assert.deepEqual(calls, ['mark', 'refresh', 'find', 'find', 'find', 'read']);
});

test('legacy reload waits for the new root and keeps polling until navigation completes', async (t) => {
  const calls = fixture(t, ['old', 'empty', 'new', 'new'], undefined, true);
  let reads = 0;
  await refreshApplicationRoot(async () => {
    calls.push('observe');
    return {
      timeOrigin: 456,
      readyState: ++reads === 2 ? 'complete' : 'interactive',
    };
  });
  assert.deepEqual(calls, [
    'mark',
    'refresh',
    'find',
    'find',
    'find',
    'observe',
    'find',
    'observe',
  ]);
});

test('the legacy root still fails when its marker disappears without a new time origin', async (t) => {
  fixture(t, ['unmarked'], undefined, true);
  await assert.rejects(
    refreshApplicationRoot(async () => ({
      timeOrigin: 123,
      readyState: 'complete',
    })),
    /"replaced":false/,
  );
});

test('a failed observation is not replaced by a later successful document', async (t) => {
  const calls = fixture(t, ['new', 'new'], undefined, true);
  const failure = new Error('read failed');
  await assert.rejects(
    refreshApplicationRoot(async () => {
      throw failure;
    }),
    { cause: failure },
  );
  assert.deepEqual(calls, ['mark', 'refresh', 'find', 'cleanup']);
});

test('the old root cannot satisfy cleanup, even on the expected route', async (t) => {
  const calls = fixture(t, ['old', 'old']);
  await assert.rejects(refreshDashboardDocument(path), /"roots":0/);
  assert.deepEqual(calls, ['mark', 'refresh', 'find', 'find', 'cleanup']);
});

test('a replacement on the wrong route fails with the observed state', async (t) => {
  fixture(t, ['wrong']);
  await assert.rejects(refreshDashboardDocument(path), /"onDashboard":false/);
});

test('a lost session stops the wait without a second command', async (t) => {
  const lost = new Error('invalid session id');
  const calls = fixture(t, [lost, 'new']);
  await assert.rejects(refreshDashboardDocument(path), { cause: lost });
  assert.deepEqual(calls, ['mark', 'refresh', 'find']);
});

test('losing the marker without reloading does not prove document replacement', async (t) => {
  fixture(t, ['unmarked']);
  await assert.rejects(refreshDashboardDocument(path), /"replaced":false/);
});

test('a failed marker response still removes the marker without refreshing', async (t) => {
  const failure = new Error('lost response');
  const calls = fixture(t, [], failure);
  await assert.rejects(refreshDashboardDocument(path), { cause: failure });
  assert.deepEqual(calls, ['mark', 'cleanup']);
});
