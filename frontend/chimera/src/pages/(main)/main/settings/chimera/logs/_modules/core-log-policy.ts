/** Preserve the native storage owner's minimum budget of two shards. */
export function coreLogShardPatch(budget: number, shardSize: number) {
  return {
    shard_size_mib: shardSize,
    max_size_mib: Math.max(budget, shardSize * 2),
  };
}
