import assert from 'node:assert/strict';
import { test } from 'vitest';
import {
  DEFAULT_UPDATE_SOURCES,
  moveUpdateSource,
  toggleUpdateSource,
  updateAction,
} from '../src/pages/(main)/main/settings/chimera/updates/_modules/update-policy';
import { highlightMarkdownCode } from '../src/utils/shiki';

test('update actions reflect authoritative phases without inventing supported state', () => {
  for (const [phase, action] of [
    ['idle', 'check'],
    ['checking', 'check'],
    ['up_to_date', 'check'],
    ['available', 'download'],
    ['downloading', 'cancel'],
    ['cancelling', 'cancel'],
    ['cancelled', 'download'],
    ['verifying', 'install'],
    ['ready', 'install'],
    ['installing', 'install'],
    ['failed', 'retry'],
  ] as const) {
    assert.equal(updateAction(phase, true, false, false, true), action);
  }
  assert.equal(updateAction('failed', true, false, false, false), 'check');
  assert.equal(updateAction('ready', false, false, false, true), 'releases');
  assert.equal(updateAction('idle', true, true, false, false), 'loading');
  assert.equal(updateAction('downloading', true, false, true, true), 'refresh');
});
test('source preference preserves native defaults, unique sources and at least one source', () => {
  assert.deepEqual(DEFAULT_UPDATE_SOURCES, ['chimera', 'github']);
  assert.deepEqual(toggleUpdateSource(['github'], 'github', false), ['github']);
  assert.deepEqual(toggleUpdateSource(['github'], 'github', true), ['github']);
  assert.deepEqual(toggleUpdateSource(['github'], 'ghfast', true), [
    'github',
    'ghfast',
  ]);
  assert.deepEqual(toggleUpdateSource(['github', 'ghfast'], 'github', false), [
    'ghfast',
  ]);
  assert.deepEqual(moveUpdateSource(['github', 'ghfast'], 1, -1), [
    'ghfast',
    'github',
  ]);
  assert.deepEqual(moveUpdateSource(['github', 'ghfast'], 0, -1), [
    'github',
    'ghfast',
  ]);
});
test('reference release note code highlighting escapes input and handles unsupported languages', async () => {
  assert.equal(await highlightMarkdownCode('sample', 'unknown-grammar'), null);
  const html = await highlightMarkdownCode('const x = "<script>"', 'js');
  assert.ok(html?.includes('shiki'));
  assert.ok(!html?.includes('<script>'));
  assert.ok(
    (await highlightMarkdownCode('echo hello', 'bash'))?.includes('shiki'),
  );
  assert.ok(
    (await highlightMarkdownCode('key: value', 'yml'))?.includes('shiki'),
  );
});
