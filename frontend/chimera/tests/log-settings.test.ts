import assert from 'node:assert/strict';
import { test } from 'node:test';
import { coreLogShardPatch } from '../src/pages/(main)/main/settings/chimera/logs/_modules/core-log-policy';

test('a larger core log shard expands the budget atomically to hold two shards', () => {
  assert.deepEqual(coreLogShardPatch(64, 48), {
    shard_size_mib: 48,
    max_size_mib: 96,
  });
  assert.deepEqual(coreLogShardPatch(128, 16), {
    shard_size_mib: 16,
    max_size_mib: 128,
  });
});
