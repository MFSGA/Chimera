import { expect, test } from 'vitest';
import { toServiceStatusSummary } from '../src/ipc/use-service-status';

// The local desktop view must preserve the projected phase without copying
// directories, unparsed version text or the full native server record.
test('desktop service projection retains a blocked phase and strips sensitive fields', () => {
  const summary = toServiceStatusSummary({
    name: 'chimera-service',
    version: '2.0.3',
    status: 'running',
    phase: 'incompatible',
    compat: { kind: 'unparsable', server_version: 'private-probe-text' },
    restart_attempts: 2,
    runtime_owned: false,
    server: null,
  });
  expect(summary).toEqual({
    name: 'chimera-service',
    version: '2.0.3',
    status: 'running',
    phase: 'incompatible',
    compat: { kind: 'unparsable' },
    restart_attempts: 2,
    server_reported: false,
  });
});
