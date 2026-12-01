import type { AppUpdatePhase, UpdateSource } from '@chimera/interface';

export const UPDATE_SOURCES: readonly UpdateSource[] = [
  'chimera',
  'github',
  'ghfast',
  'sourceforge',
];
export const DEFAULT_UPDATE_SOURCES: UpdateSource[] = ['chimera', 'github'];
export type UpdateAction =
  | 'releases'
  | 'loading'
  | 'refresh'
  | 'cancel'
  | 'install'
  | 'download'
  | 'retry'
  | 'check';

export function updateAction(
  phase: AppUpdatePhase,
  supported: boolean,
  loading: boolean,
  loadError: boolean,
  hasRelease: boolean,
): UpdateAction {
  if (!supported) return 'releases';
  if (loading) return 'loading';
  if (loadError) return 'refresh';
  if (phase === 'downloading' || phase === 'cancelling') return 'cancel';
  if (phase === 'ready' || phase === 'verifying' || phase === 'installing') {
    return 'install';
  }
  if (hasRelease && phase === 'failed') return 'retry';
  if (hasRelease && (phase === 'available' || phase === 'cancelled')) {
    return 'download';
  }
  return 'check';
}

export function toggleUpdateSource(
  sources: UpdateSource[],
  source: UpdateSource,
  enabled: boolean,
): UpdateSource[] {
  if (!UPDATE_SOURCES.includes(source)) return sources;
  if (enabled) return sources.includes(source) ? sources : [...sources, source];
  return sources.length > 1 && sources.includes(source)
    ? sources.filter((item) => item !== source)
    : sources;
}

export function moveUpdateSource(
  sources: UpdateSource[],
  index: number,
  offset: -1 | 1,
): UpdateSource[] {
  const target = index + offset;
  if (
    index < 0 ||
    index >= sources.length ||
    target < 0 ||
    target >= sources.length
  ) {
    return sources;
  }
  const next = [...sources];
  [next[index], next[target]] = [next[target], next[index]];
  return next;
}
