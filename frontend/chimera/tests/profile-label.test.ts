import assert from 'node:assert/strict';
import { test } from 'node:test';
import { historyDirection } from '../src/components/router/cross-navigation';
import { overwriteGetLocale } from '../src/paraglide/runtime';
import {
  profileDialogLabel,
  profileMessageParts,
  stepParts,
  stepSubject,
} from '../src/utils/profile-label';

overwriteGetLocale(() => 'en');

test('localized interpolation retains distinct profile references', () => {
  assert.deepEqual(
    profileMessageParts((label) => `${label('a')} → ${label('b')}`),
    ['', { profileId: 'a' }, ' → ', { profileId: 'b' }, ''],
  );
  assert.equal(
    profileDialogLabel(new Map([['a', { name: 'Alpha' }]]), 'a'),
    'Alpha（a）',
  );
  assert.equal(profileDialogLabel(new Map(), 'missing'), 'missing');
});

test('scoped transforms retain host and composition contributor references', () => {
  const tag = {
    kind: 'scoped_transform',
    data: {
      host_profile_id: 'host',
      transform_profile_id: 'transform',
      transform_kind: { type: 'script', runtime: 'lua' },
      step_index: 0,
      role: {
        kind: 'composition_contributor',
        data: { composition_id: 'composition', contributor_index: 1 },
      },
    },
  } as const;
  assert.deepEqual(stepSubject(tag), { profileId: 'transform' });
  assert.deepEqual(
    stepParts(tag).filter((part) => typeof part === 'object'),
    [
      { profileId: 'transform' },
      { profileId: 'host' },
      { profileId: 'composition' },
    ],
  );
});

test('history direction treats sibling-route back navigation as backward', () => {
  assert.equal(historyDirection(5, 4), -1);
  assert.equal(historyDirection(4, 4), undefined);
  assert.equal(historyDirection(4, 5), undefined);
});
