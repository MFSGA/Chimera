import { rpcDomainError, type Degradation } from '@chimera/interface';

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

/** Specta returns the desktop envelope directly. RPC clients wrap it in RpcFailure. */
function domainError(error: unknown) {
  if (record(error) && error.kind === 'application_error') {
    return error.domain_error;
  }
  return rpcDomainError(error);
}

function candidateId(value: unknown) {
  return typeof value === 'string' && /^[A-Za-z0-9_-]{21}$/.test(value)
    ? value
    : undefined;
}

export function snapshotUnavailable(error: unknown) {
  const domain = domainError(error);
  return record(domain) && domain.kind === 'runtime_snapshot_changed';
}

/** The candidate a failed runtime operation kept for inspection, if any. */
export function runtimeCandidateId(error: unknown): string | undefined {
  if (!record(error)) return undefined;
  switch (error.kind) {
    case 'apply_runtime':
    case 'configuration_not_in_effect':
    case 'build_runtime':
    case 'publish_runtime':
    case 'resolve_core_binary':
    case 'core_rejected_config':
    case 'check_unavailable':
    case 'core_rolled_back':
    case 'submission_unobserved':
      return candidateId(error.candidate_snapshot_id);
  }
}

/** Chimera's desktop adapter preserves the ID beside its flat reason code. */
export function degradationCandidateId(
  degradation: Degradation,
): string | undefined {
  return candidateId(degradation.candidate_snapshot_id);
}

function commitCandidateId(source: unknown): string | undefined {
  if (!record(source)) return undefined;
  switch (source.kind) {
    case 'write_config':
    case 'recover_after_write_failure':
      return candidateId(source.candidate_snapshot_id);
    case 'runtime_refused':
    case 'runtime_failed':
      if (!Array.isArray(source.errors)) return undefined;
      for (const error of source.errors) {
        const id = runtimeCandidateId(error);
        if (id) return id;
      }
  }
}

/** Only known, typed desktop errors may name a kept candidate. */
export function candidateSnapshotId(error: unknown): string | undefined {
  const domain = domainError(error);
  if (!record(domain)) return undefined;
  switch (domain.kind) {
    case 'commit':
      // Profiles project a flat typed failure. Settings retain CommitAborted.
      return (
        commitCandidateId(domain.source) ??
        candidateId(domain.candidate_snapshot_id)
      );
    case 'version_conflict':
    case 'materialization_failed':
    case 'source_transaction':
      return candidateId(domain.candidate_snapshot_id);
    default:
      return runtimeCandidateId(domain);
  }
}
