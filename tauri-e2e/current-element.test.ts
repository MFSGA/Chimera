import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import {
  clickableElement,
  displayedElement,
  stablePointerElement,
  waitForDisabledExit,
} from './specs/current-element.ts';

const selector = '[data-slot="test-target"]';
const route = '/main/settings/clash/network';
const timeoutError = new Error('fixture deadline');

function element(
  overrides: Partial<{
    scrollIntoView: (options: ScrollIntoViewOptions) => void;
    isConnected: boolean;
    inert: boolean;
    disabled: boolean;
    exiting: boolean;
    isDisplayed: () => Promise<boolean>;
    isClickable: () => Promise<boolean>;
    contains: () => boolean;
    getBoundingClientRect: () => {
      x: number;
      y: number;
      width: number;
      height: number;
    };
  }> = {},
) {
  return {
    isConnected: true,
    isDisplayed: async () => true,
    isClickable: async () => true,
    getBoundingClientRect: () => ({ x: 1, y: 1, width: 2, height: 2 }),
    closest: (css: string) =>
      (overrides.exiting && css === '[data-route-present="false"]') ||
      (overrides.inert && css === '[inert][aria-hidden="true"]')
        ? {}
        : null,
    contains: () => true,
    matches: (css: string) =>
      css === ':disabled' && overrides.disabled === true,
    ...overrides,
  };
}

type Candidate = ReturnType<typeof element>;
function fixture(t: TestContext, rounds: Candidate[][], pathname = route) {
  const budget: number[] = [];
  let searches = 0;
  const state = {
    $$: async () => rounds[searches++] ?? [],
    location: { pathname },
    innerHeight: 629,
    document: {
      visibilityState: 'visible',
      querySelectorAll: (css: string) => {
        assert.equal(css, selector);
        return rounds[searches++] ?? [];
      },
      hasFocus: () => true,
      elementFromPoint: () => null,
    },
    browser: {
      execute: async (
        fn: (...args: unknown[]) => unknown,
        ...args: unknown[]
      ) => fn(...args),
      waitUntil: async (
        poll: () => Promise<unknown>,
        options: { timeout: number },
      ) => {
        budget.push(options.timeout);
        for (let i = 0; i < rounds.length; i++) {
          const value = await poll();
          if (value) return value;
        }
        throw timeoutError;
      },
    },
  };
  // WDIO globals are local to this node:test process. Never touch CI artifacts.
  const previous = process.env.CHIMERA_E2E_ARTIFACT_DIR;
  delete process.env.CHIMERA_E2E_ARTIFACT_DIR;
  t.after(() => {
    if (previous !== undefined) process.env.CHIMERA_E2E_ARTIFACT_DIR = previous;
  });
  for (const [name, value] of Object.entries(state)) {
    const descriptor = Object.getOwnPropertyDescriptor(globalThis, name);
    Object.defineProperty(globalThis, name, { value, configurable: true });
    t.after(() => {
      if (descriptor) Object.defineProperty(globalThis, name, descriptor);
      else Reflect.deleteProperty(globalThis, name);
    });
  }
  return { searches: () => searches, budget };
}

test('a detached handle that previously returned displayed is never returned to the caller', async (t) => {
  const old = element({ isConnected: false });
  const next = element();
  const driver = fixture(t, [[old], [next]]);
  assert.equal(await displayedElement(selector, 5000, route), next);
  assert.equal(driver.searches(), 2);
  assert.deepEqual(driver.budget, [5000]);
});

test('after an exiting route and duplicate visible targets, require exactly one live match', async (t) => {
  const current = element();
  const driver = fixture(t, [
    [element({ exiting: true })],
    [current, element()],
    [element({ isDisplayed: async () => false }), current],
  ]);
  assert.equal(await displayedElement(selector), current);
  assert.equal(driver.searches(), 3);
});

test('a moving or obscured card cannot supply a pointer target until the hit is stable again', async (t) => {
  const moved = element({
    getBoundingClientRect: () => ({ x: 11, y: 1, width: 2, height: 2 }),
  });
  const current = element();
  const driver = fixture(t, [
    [moved],
    [element()],
    [element({ contains: () => false })],
    [element()],
    [element({ exiting: true })],
    [element()],
    [current],
  ]);
  assert.equal(await stablePointerElement(selector), current);
  assert.equal(driver.searches(), 7);
});

// A route can reset the initial scroll. Reposition the live switch, then
// require two fresh center hits without repeating a user action.
test('recover a switch below the viewport after scroll reset', async (t) => {
  let scrolls = 0;
  const below = element({
    getBoundingClientRect: () => ({ x: 1132, y: 3399, width: 56, height: 32 }),
    contains: () => false,
    scrollIntoView: () => {
      scrolls++;
    },
  });
  const current = element();
  const driver = fixture(t, [[element()], [below], [element()], [current]]);
  assert.equal(await stablePointerElement(selector), current);
  assert.equal(scrolls, 1);
  assert.equal(driver.budget.length, 2);
  assert.ok(driver.budget[1]! <= driver.budget[0]!);
  assert.equal(driver.searches(), 4);
});

test('a stale read breaks the stable pointer sequence', async (t) => {
  const stale = element({
    isDisplayed: async () => {
      throw Object.assign(new Error('detached'), {
        name: 'stale element reference',
      });
    },
  });
  fixture(t, [[element()], [stale], [element()]]);
  await assert.rejects(stablePointerElement(selector), { cause: timeoutError });
});

test('requery after a stale read or a blocked control without replaying actions', async (t) => {
  const stale = Object.assign(new Error('gone'), {
    name: 'stale element reference',
  });
  const current = element();
  const driver = fixture(t, [
    [
      element({
        isDisplayed: async () => {
          throw stale;
        },
      }),
    ],
    [element({ isClickable: async () => false })],
    [current],
  ]);
  assert.equal(await clickableElement(selector, 10000), current);
  assert.equal(driver.searches(), 3);
  assert.deepEqual(driver.budget, [10000]);
});

test('a permanently wrong path fails with bounded observations and no URL or selector values', async (t) => {
  fixture(
    t,
    Array.from({ length: 7 }, () => [element()]),
    '/wrong-path',
  );
  await assert.rejects(
    displayedElement(selector + '[value="not-for-logs"]', 5000, route),
    (error: Error) => {
      assert.equal(error.cause, timeoutError);
      assert.match(error.message, /"polls":7/);
      assert.equal(error.message.match(/"routeMatches":false/g)?.length, 5);
      assert.doesNotMatch(error.message, /wrong-path|not-for-logs/);
      return true;
    },
  );
});

test('unexpected driver errors retain the original cause and stop after one lookup', async (t) => {
  const lost = new Error('session ended');
  const driver = fixture(t, [
    [
      element({
        isDisplayed: async () => {
          throw lost;
        },
      }),
    ],
    [element()],
  ]);
  await assert.rejects(
    displayedElement(selector),
    (error: Error) => error.cause === lost,
  );
  assert.equal(driver.searches(), 1);
});

test('ambiguous and missing controls time out without picking the first match', async (t) => {
  fixture(t, [[], [element(), element()]]);
  await assert.rejects(clickableElement(selector), /"visible":2/);
});

test('disabled controls may finish exiting but must disappear', async (t) => {
  const safe = element({ inert: true, disabled: true });
  const driver = fixture(t, [[safe], []]);
  await waitForDisabledExit(selector, 5000);
  assert.equal(driver.searches(), 2);
  assert.deepEqual(driver.budget, [5000]);
});

test('an inert control that stays mounted still fails', async (t) => {
  fixture(t, [[element({ inert: true, disabled: true })]]);
  await assert.rejects(waitForDisabledExit(selector, 5000), timeoutError);
});

for (const invalid of [{ inert: true }, { disabled: true }]) {
  test(`unsafe exit sample fails before removal with only ${Object.keys(invalid)[0]}`, async (t) => {
    const safe = element({ inert: true, disabled: true });
    const driver = fixture(t, [[safe, element(invalid)], []]);
    await assert.rejects(
      waitForDisabledExit(selector, 5000),
      /disabled and inert/,
    );
    assert.equal(driver.searches(), 1);
  });
}
