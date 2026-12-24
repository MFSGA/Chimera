import assert from 'node:assert/strict';
import { test } from 'node:test';
import { getSystem } from '../src/hooks/get-system.ts';

test('shared frontend identifies the running webview without a build host', () => {
  assert.equal(getSystem(), 'unknown');
  try {
    for (const [userAgent, expected] of [
      ['Mozilla/5.0 (Windows NT 10.0; ARM64)', 'windows'],
      ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', 'macos'],
      ['Mozilla/5.0 (X11; Linux x86_64)', 'linux'],
    ]) {
      Object.defineProperty(globalThis, 'window', {
        configurable: true,
        value: { navigator: { userAgent } },
      });
      assert.equal(getSystem(), expected);
    }
  } finally {
    Reflect.deleteProperty(globalThis, 'window');
  }
});
