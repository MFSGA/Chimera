import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { Key } from 'webdriverio';
import { useLayoutPopup } from './specs/main-layout-popup.ts';

// Fixture only. The desktop specs exercise Escape and the actual portals.
function popup(t: TestContext, initial = 'closed') {
  let state = initial;
  let mounted = state === 'open' ? 2 : 0;
  let cleanup!: () => Promise<void>;
  let reads = 0;
  const keys: string[] = [];
  const driver = {
    afterEach: (fn: typeof cleanup) => {
      cleanup = fn;
    },
    browser: {
      execute: async () => ({ triggers: 1, state, mounted }),
      keys: async (key: string) => {
        keys.push(key);
        state = 'closed';
      },
      waitUntil: async (
        poll: () => Promise<unknown>,
        options: { timeout: number },
      ) => {
        assert.equal(options.timeout, 5000);
        for (let i = 0; i < 3; i++) {
          reads++;
          const result = await poll();
          if (result) return result;
          mounted = Math.max(0, mounted - 1);
        }
        throw new Error('fixture deadline');
      },
    },
  };
  for (const [name, value] of Object.entries(driver)) {
    const previous = Object.getOwnPropertyDescriptor(globalThis, name);
    Object.defineProperty(globalThis, name, { value, configurable: true });
    t.after(() => {
      if (previous) Object.defineProperty(globalThis, name, previous);
      else Reflect.deleteProperty(globalThis, name);
    });
  }
  return {
    prepare: useLayoutPopup('trigger', 'portal'),
    open: (layers: number) => {
      state = 'open';
      mounted = layers;
    },
    cleanup,
    keys,
    reads: () => reads,
  };
}

test('Escape runs once and cleanup waits for both exiting layers', async (t) => {
  const ui = popup(t);
  await ui.prepare();
  ui.open(2);
  await ui.cleanup();
  assert.deepEqual(ui.keys, [Key.Escape]);
  assert.equal(ui.reads(), 3);
});

test('a remaining layer fails cleanup even with a closed trigger', async (t) => {
  const ui = popup(t);
  await ui.prepare();
  ui.open(3);
  await assert.rejects(ui.cleanup(), (error: Error) => {
    assert.match(error.message, /"mounted":1/);
    assert.match(String(error.cause), /fixture deadline/);
    return true;
  });
  assert.deepEqual(ui.keys, [Key.Escape]);
});

test('a pre-existing popup fails preparation without dismissing it', async (t) => {
  const ui = popup(t, 'open');
  await assert.rejects(ui.prepare(), assert.AssertionError);
  await ui.cleanup();
  assert.deepEqual(ui.keys, []);
});
