import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test, { type TestContext } from 'node:test';
import { ciSummary } from './ci-summary.ts';

// Workflow summary contract. Only stage outcomes and registered worker failures
// are evidence. A screenshot can also belong to a skipped test.
function directory(t: TestContext) {
  const path = mkdtempSync(join(tmpdir(), 'chimera-summary-'));
  t.after(() => rmSync(path, { recursive: true }));
  return path;
}

test('keeps failed primary and successful isolated outcomes distinct and deduplicates worker reports', (t) => {
  const path = directory(t);
  const url = 'https://github.com/MFSGA/Chimera/actions/runs/123/artifacts/456';
  const names = [
    'settings-main-layout',
    'dashboard-main-layout',
    'settings-main-layout',
  ];
  for (const [index, name] of names.entries()) {
    writeFileSync(
      join(path, index + '.failed-spec.json'),
      JSON.stringify({ spec: name + '.e2e.ts' }),
    );
  }
  writeFileSync(join(path, 'providers-update-main.e2e.ts.png'), 'skipped');
  const result = ciSummary({
    CHIMERA_E2E_ARTIFACT_DIR: path,
    E2E_SUITE: 'hermetic',
    E2E_PRIMARY: 'failure',
    E2E_ONBOARDING: 'success',
    E2E_AUTO_UPDATE: 'success',
    E2E_FALLBACK: 'skipped',
    E2E_ARTIFACT_URL: url,
  });
  assert.ok(result.includes('| Primary · hermetic | failure |'));
  assert.ok(
    result.includes('| Isolated · subscription-onboarding | success |'),
  );
  assert.ok(
    result.includes('| Isolated · profile-auto-update-main | success |'),
  );
  assert.ok(result.includes('| Controller fallback | skipped |'));
  assert.ok(result.includes('[Download diagnostics](' + url + ')'));
  assert.deepEqual(
    result.split('\n').filter((line) => line.startsWith('- ')),
    ['- dashboard-main-layout.e2e.ts', '- settings-main-layout.e2e.ts'],
  );
  assert.doesNotMatch(result, /incomplete|providers-update-main/);
});

test('distinguishes preparation failure from desktop failures without a diagnostics artifact', () => {
  const result = ciSummary({
    E2E_UNIT: 'success',
    E2E_RESOURCES: 'failure',
    E2E_BUILD: 'skipped',
    E2E_PRIMARY: 'skipped',
    E2E_SUITE: 'smoke',
  });
  assert.ok(result.includes('| Sidecars and resources | failure |'));
  assert.ok(result.includes('| Desktop build | skipped |'));
  assert.ok(result.includes('| Primary · smoke | skipped |'));
  assert.match(result, /No diagnostics link/);
  assert.doesNotMatch(result, /Failed specs/);
});

test('reports missing evidence when fallback fails before a worker starts', () => {
  const result = ciSummary({ E2E_PRIMARY: 'success', E2E_FALLBACK: 'failure' });
  assert.ok(result.includes('| Controller fallback | failure |'));
  assert.match(result, /Worker evidence missing/);
});

test('reports incomplete evidence without exposing malformed inputs or losing other records', (t) => {
  const path = directory(t);
  const value = 'canary\n## misleading heading';
  writeFileSync(join(path, 'a.failed-spec.json'), value);
  writeFileSync(
    join(path, 'b.failed-spec.json'),
    JSON.stringify({ spec: value }),
  );
  writeFileSync(
    join(path, 'c.failed-spec.json'),
    JSON.stringify({ spec: 'profile-auto-update.e2e.ts', error: value }),
  );
  const result = ciSummary({
    CHIMERA_E2E_ARTIFACT_DIR: path,
    E2E_SUITE: value,
    E2E_PRIMARY: value,
    E2E_AUTO_UPDATE: 'failure',
    E2E_ARTIFACT_URL: value,
  });
  assert.match(result, /incomplete/);
  assert.match(result, /profile-auto-update\.e2e\.ts/);
  assert.doesNotMatch(result, /canary|misleading heading/);
});
