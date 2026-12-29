import assert from 'node:assert/strict';
import { test } from 'vitest';
import { parseDeepLink } from '@/features/deep-link/parser';

test('parses public deep-link commands', () => {
  assert.deepEqual(parseDeepLink('chimera://system-proxy?mode=on'), {
    type: 'system-proxy',
    mode: 'on',
  });
  assert.deepEqual(parseDeepLink('chimera://system-proxy?mode=off'), {
    type: 'system-proxy',
    mode: 'off',
  });
  assert.deepEqual(parseDeepLink('chimera://system-proxy?mode=toggle'), {
    type: 'system-proxy',
    mode: 'toggle',
  });
  assert.deepEqual(parseDeepLink('chimera://language?locale=zh-cn'), {
    type: 'language',
    locale: 'zh-cn',
  });
});

test('rejects invalid proxy modes and unknown locales', () => {
  assert.throws(
    () => parseDeepLink('chimera://system-proxy?mode=abc'),
    /mode must be on, off, or toggle/,
  );
  assert.throws(
    () => parseDeepLink('chimera://language?locale=whatever'),
    /unsupported locale/,
  );
  assert.throws(
    () => parseDeepLink('chimera://language?locale=ZH-CN'),
    /unsupported locale/,
  );
});

test('validates install-config URLs before execution', () => {
  assert.deepEqual(
    parseDeepLink(
      'chimera://install-config?url=https%3A%2F%2Fexample.com%2Fsub.yaml&name=Demo',
    ),
    {
      type: 'install-config',
      url: 'https://example.com/sub.yaml',
      name: 'Demo',
    },
  );
  assert.throws(
    () => parseDeepLink('chimera://install-config?url=file%3A%2F%2F%2Ftmp%2Fa'),
    /must use http or https/,
  );
});

test('the shared installer parser accepts platform URL shapes and decodes names once', () => {
  for (const action of [
    '//install-config',
    '/install-config',
    '//INSTALL-CONFIG/',
  ]) {
    assert.deepEqual(
      parseDeepLink(
        'chimera:' +
          action +
          '?url=https%3A%2F%2Fexample.org%2Fsub%3Fx%3D%252B&name=one%2520two',
      ),
      {
        type: 'install-config',
        url: 'https://example.org/sub?x=%2B',
        name: 'one%20two',
      },
    );
  }
  assert.deepEqual(
    parseDeepLink(
      'chimera://install-config?url=http%3A%2F%2Fexample.org&name=%20',
    ),
    { type: 'install-config', url: 'http://example.org', name: undefined },
  );
});

test('installer parsing keeps product routing and rejects unsupported URLs', () => {
  for (const command of [
    'clash://install-config?url=https%3A%2F%2Fexample.org',
    'clash-nyanpasu://install-config?url=https%3A%2F%2Fexample.org',
    'chimera://install-config/extra?url=https%3A%2F%2Fexample.org',
    'chimera://install-config',
    'chimera:/install-config?url=ftp%3A%2F%2Fexample.org',
    'chimera://install-config?url=not%20a%20URL',
    'chimera://install-config?url=javascript%3Avoid(0)',
  ]) {
    assert.throws(() => parseDeepLink(command));
  }
});
