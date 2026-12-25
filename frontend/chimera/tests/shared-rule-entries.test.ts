import assert from 'node:assert/strict';
import { test } from 'vitest';
import { ruleEntries } from '../src/pages/(main)/main/rules/_modules/rule-entries';

const rules = [
  { type: 'DOMAIN', payload: 'example.test', proxy: 'DIRECT' },
  { type: 'DOMAIN', payload: 'example.test', proxy: 'Other' },
  { type: 'MATCH', payload: '', proxy: 'Proxy' },
];
test('rule list preserves order, one-based indices and first-match attribution', () => {
  const all = ruleEntries(rules, '');
  assert.deepEqual(
    all.map((entry) => [entry.index, entry.label, entry.first]),
    [
      [1, 'DOMAIN,example.test', true],
      [2, 'DOMAIN,example.test', false],
      [3, 'MATCH', true],
    ],
  );
  assert.deepEqual(
    ruleEntries(rules, '', 'Other').map((e) => [e.index, e.first]),
    [[2, false]],
  );
});
test('shared rule filtering is case-insensitive, searches type/payload/proxy and accepts null group', () => {
  assert.deepEqual(
    ruleEntries(rules, ' EXAMPLE ', null).map((e) => e.index),
    [1, 2],
  );
  assert.deepEqual(
    ruleEntries(rules, 'proxy').map((e) => e.index),
    [3],
  );
  assert.deepEqual(
    ruleEntries(rules, 'domain', 'DIRECT').map((e) => e.index),
    [1],
  );
  assert.deepEqual(ruleEntries(rules, 'missing'), []);
});
