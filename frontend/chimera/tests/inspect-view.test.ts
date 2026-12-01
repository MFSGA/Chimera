import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  DEFAULT_INSPECT_VIEW,
  INSPECT_VIEW_KV_KEY,
  toInspectView,
} from '../src/pages/(main)/main/profiles/inspect/_modules/inspect-view';

test('inspect preferences preserve valid document tabs and filter state', () => {
  assert.equal(INSPECT_VIEW_KV_KEY, 'inspect-view');
  assert.deepEqual(
    toInspectView({ documentTab: 'output', onlyChanged: true }),
    {
      documentTab: 'output',
      onlyChanged: true,
    },
  );
  assert.deepEqual(
    toInspectView({ documentTab: 'changes', onlyChanged: false }),
    {
      documentTab: 'changes',
      onlyChanged: false,
    },
  );
});

test('inspect preferences reject transient log tab and malformed stored values', () => {
  for (const value of [
    undefined,
    null,
    12,
    'bad',
    [],
    {},
    { documentTab: 'logs', onlyChanged: 'true' },
  ]) {
    assert.deepEqual(toInspectView(value), DEFAULT_INSPECT_VIEW);
  }
  assert.deepEqual(toInspectView({ documentTab: 'logs', onlyChanged: true }), {
    documentTab: null,
    onlyChanged: true,
  });
});
