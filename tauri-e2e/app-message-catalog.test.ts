import assert from 'node:assert/strict';
import test, { type TestContext } from 'node:test';
import {
  normalizeLocale,
  waitForLocaleSynchronization,
  xpathLiteral,
} from './specs/app-message-catalog.ts';

test('XPath literal handles localized labels without apostrophes', () => {
  assert.equal(xpathLiteral('移动到文件夹'), "'移动到文件夹'");
  assert.equal(xpathLiteral('Move to folder'), "'Move to folder'");
});

test('XPath literal escapes apostrophes without changing the label', () => {
  assert.equal(
    xpathLiteral("A user's profile"),
    `concat('A user', "'", 's profile')`,
  );
});

// Harness fixture only. The desktop suite reads the real settings and WebView.
function localeObservations(
  t: TestContext,
  samples: [string, string | null][],
) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'browser');
  let reads = 0;
  const driver = {
    execute: async () => {
      const [language, cachedLanguage] = samples[reads++];
      return { ready: true, language, cachedLanguage };
    },
    waitUntil: async (observe: () => Promise<unknown>) => {
      // WDIO 9.32.0 Timer may poll again after a rejected observation.
      let lastError: unknown;
      for (let i = 0; i < samples.length; i++) {
        try {
          const result = await observe();
          if (result) return result;
          lastError = undefined;
        } catch (error) {
          lastError = error;
        }
      }
      throw lastError ?? new Error('fixture deadline');
    },
  };
  Object.defineProperty(globalThis, 'browser', {
    value: driver,
    configurable: true,
  });
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'browser', previous);
    else Reflect.deleteProperty(globalThis, 'browser');
  });
  return () => reads;
}

test('the layout snapshot waits for both the document and the cached language', async (t) => {
  const reads = localeObservations(t, [
    ['zh-cn', 'zh-cn'],
    ['en', 'zh-cn'],
    ['zh-cn', 'en'],
    ['en', 'en'],
  ]);
  await waitForLocaleSynchronization('main', async () => ({
    language: 'en-US',
  }));
  assert.equal(reads(), 4);
});

test('a stale cache still fails with the last observation when the language never settles', async (t) => {
  localeObservations(t, [['en', 'zh-cn']]);
  await assert.rejects(
    waitForLocaleSynchronization('main', async () => ({ language: 'en' })),
    (error: Error) => {
      assert.match(error.message, /main locale did not synchronize/);
      assert.match(error.message, /"cachedLocale":"zh-cn"/);
      assert.match(error.message, /"cacheSynchronized":false/);
      assert.equal((error.cause as Error).message, 'fixture deadline');
      return true;
    },
  );
});

test('a missing saved preference uses the supported cached locale or the English default', async (t) => {
  const reads = localeObservations(t, [
    ['ja', 'ja-JP'],
    ['en', null],
  ]);
  await waitForLocaleSynchronization('legacy', async () => ({}));
  assert.equal(reads(), 1);
  await waitForLocaleSynchronization('main', async () => ({ language: null }));
  assert.equal(reads(), 2);
  assert.equal(normalizeLocale('unsupported'), null);
});

test('a permanent settings error cannot be hidden by a later matching locale', async (t) => {
  const reads = localeObservations(t, [
    ['en', 'en'],
    ['en', 'en'],
  ]);
  const failure = new Error('invalid session id');
  let attempts = 0;
  await assert.rejects(
    waitForLocaleSynchronization('main', async () => {
      if (++attempts === 1) throw failure;
      return { language: 'en' };
    }),
    (error: Error) => error.cause === failure,
  );
  assert.equal(attempts, 1);
  assert.equal(reads(), 0);
});
