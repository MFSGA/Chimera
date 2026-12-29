import { RpcFailure } from '@chimera/interface';
import { expect, test } from 'vitest';
import { formatError } from '@/utils';
import {
  candidateSnapshotId,
  degradationCandidateId,
  snapshotUnavailable,
} from '@/utils/ipc-error';

const id = 'a_-012345678901234567';
const envelope = (domain_error: unknown) => ({
  kind: 'application_error',
  message: 'refused https://private.invalid/test',
  domain_error,
});
test('the original command error and the RPC transport preserve the same typed candidate', () => {
  for (const kind of ['runtime_failed', 'runtime_refused']) {
    const error = envelope({
      kind: 'commit',
      source: {
        kind,
        errors: [
          { kind: 'shutting_down' },
          { kind: 'build_runtime', candidate_snapshot_id: id },
        ],
      },
    });
    expect(candidateSnapshotId(error)).toBe(id);
    expect(
      candidateSnapshotId(new RpcFailure('patch_clash_config', error)),
    ).toBe(id);
    expect(formatError(error)).not.toContain('private.invalid');
  }
  for (const source of [
    { kind: 'commit', reason: 'runtime_refused', candidate_snapshot_id: id },
    {
      kind: 'commit',
      source: { kind: 'write_config', candidate_snapshot_id: id },
    },
    {
      kind: 'commit',
      source: {
        kind: 'recover_after_write_failure',
        candidate_snapshot_id: id,
      },
    },
    { kind: 'version_conflict', candidate_snapshot_id: id },
    { kind: 'source_transaction', candidate_snapshot_id: id },
    { kind: 'core_rolled_back', candidate_snapshot_id: id },
    { kind: 'materialization_failed', candidate_snapshot_id: id },
  ]) {
    expect(candidateSnapshotId(envelope(source))).toBe(id);
  }
  expect(
    degradationCandidateId({
      message: 'late',
      code: 'materialization_deferred',
      retryable: true,
      phase: 'profile_materialization',
      candidate_snapshot_id: id,
    }),
  ).toBe(id);
});
test('free text, stale references, public summaries and invalid identifiers never grant inspection', () => {
  const gone = envelope({
    kind: 'runtime_snapshot_changed',
    candidate_snapshot_id: id,
  });
  expect(snapshotUnavailable(gone)).toBe(true);
  expect(
    snapshotUnavailable(new RpcFailure('inspect_candidate_node', gone)),
  ).toBe(true);
  expect(snapshotUnavailable(new Error('runtime_snapshot_changed'))).toBe(
    false,
  );
  for (const value of [
    id,
    JSON.stringify(
      envelope({ kind: 'build_runtime', candidate_snapshot_id: id }),
    ),
    { kind: 'build_runtime', candidate_snapshot_id: id },
    envelope({
      kind: 'runtime',
      error: { kind: 'build_runtime', candidate_snapshot_id: id },
    }),
    envelope({ kind: 'unknown', candidate_snapshot_id: id }),
    gone,
    ...['a'.repeat(20), id + '/', id.slice(1) + '/', null].map((bad) =>
      envelope({ kind: 'check_unavailable', candidate_snapshot_id: bad }),
    ),
  ]) {
    expect(candidateSnapshotId(value)).toBeUndefined();
  }
});
