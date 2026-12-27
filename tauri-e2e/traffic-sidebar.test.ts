import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { waitForTrafficSidebar } from './specs/traffic-sidebar.ts';

// Polling contract only. The macOS route spec exercises real driver coordinates.
const settled = {
  overview: true,
  outlets: 1,
  pages: 1,
  toggles: 1,
  present: true,
  transform: 'none',
  opacity: '1',
  expanded: 'false',
  label: 'Expand sidebar',
  x: 44,
  y: 690,
  width: 72,
  centerHit: true,
};

function observe(t: TestContext, frames: (Partial<typeof settled> | Error)[]) {
  let count = 0;
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'browser');
  const driver = {
    async execute() {
      const frame = frames[count++];
      if (frame instanceof Error) throw frame;
      return { ...settled, ...frame };
    },
    async waitUntil(
      poll: () => Promise<unknown>,
      options: { timeout: number },
    ) {
      assert.equal(options.timeout, 10_000);
      for (let i = 0; i < frames.length; i++) {
        const value = await poll();
        if (value) return value;
      }
      throw new Error('fixture deadline');
    },
  };
  Object.defineProperty(globalThis, 'browser', {
    configurable: true,
    value: driver,
  });
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'browser', previous);
    else Reflect.deleteProperty(globalThis, 'browser');
  });
  return () => count;
}

test('a center hit during the route slide does not authorize a click', async (t) => {
  const moving = { x: 347, transform: 'matrix(1, 0, 0, 1, 303.8, 0)' };
  const reads = observe(t, [
    moving,
    moving,
    { outlets: 2 },
    { present: false },
    {},
    { centerHit: false },
    {},
    {},
  ]);
  const state = await waitForTrafficSidebar(() => true, 'overview');
  assert.equal(state.x, 44);
  assert.equal(reads(), 8);
});

test('expanded labels alone cannot finish a moving sidebar', async (t) => {
  const expanded = { expanded: 'true', label: 'Collapse sidebar' };
  const reads = observe(t, [
    {},
    {},
    { ...expanded, x: 80, width: 140 },
    { ...expanded, x: 100, width: 183 },
    { ...expanded, x: 100, width: 184 },
    { ...expanded, x: 100, width: 184 },
  ]);
  const state = await waitForTrafficSidebar(
    (s) => s.expanded === 'true',
    'expand',
  );
  assert.equal(state.width, 184);
  assert.equal(reads(), 6);
});

test('a blocked target fails with the final observation and cause', async (t) => {
  observe(t, [{ centerHit: false }, { centerHit: false }]);
  await assert.rejects(
    waitForTrafficSidebar(() => true, 'blocked'),
    (error: Error) => {
      assert.match(error.message, /"centerHit":false/);
      assert.match(String(error.cause), /fixture deadline/);
      return true;
    },
  );
});

test('permanent driver errors stop the wait immediately', async (t) => {
  const lost = new Error('session deleted');
  const reads = observe(t, [lost, {}, {}]);
  await assert.rejects(
    waitForTrafficSidebar(() => true, 'overview'),
    { cause: lost },
  );
  assert.equal(reads(), 1);
});
