import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import * as fs from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';
import { WORKSPACE_ROOT as workspaceRoot } from '../shared/repo-paths.ts';

const releaseWorkflow = join(
  workspaceRoot,
  '.github/workflows/target-release-build.yaml',
);
const validator = join(workspaceRoot, 'scripts/ci/validate-release-draft.sh');

interface RunOptions {
  mode: 'eventual' | 'published' | 'permission-error' | 'missing';
  tag?: string;
}

async function runValidator({ mode, tag = 'v1.2.3' }: RunOptions) {
  const tempDir = await fs.mkdtemp(
    join(tmpdir(), 'chimera-release-preflight-'),
  );
  const binDir = join(tempDir, 'bin');
  const callCount = join(tempDir, 'gh-call-count');
  await fs.mkdir(binDir);
  await fs.writeFile(callCount, '0');
  await fs.writeFile(
    join(binDir, 'gh'),
    `#!/usr/bin/env bash
set -euo pipefail
count=$(<"$GH_CALL_COUNT")
count=$((count + 1))
printf '%s' "$count" > "$GH_CALL_COUNT"
case "$GH_MODE:$count" in
  eventual:1|eventual:2|missing:*)
    echo 'release not found' >&2
    exit 1
    ;;
  eventual:*) echo true ;;
  published:*) echo false ;;
  permission-error:*)
    echo 'HTTP 403: Resource not accessible by integration' >&2
    exit 1
    ;;
esac
`,
    { mode: 0o755 },
  );
  await fs.writeFile(join(binDir, 'sleep'), '#!/usr/bin/env bash\nexit 0\n', {
    mode: 0o755,
  });

  try {
    const bash =
      process.platform === 'win32'
        ? resolve(
            execFileSync('git', ['--exec-path'], { encoding: 'utf8' }).trim(),
            '../../../bin/bash.exe',
          )
        : 'bash';
    const result = spawnSync(
      bash,
      [
        '--noprofile',
        '--norc',
        '-c',
        'export PATH="./bin:$PATH"; exec bash "$1"',
        'bash',
        validator.replaceAll('\\', '/'),
      ],
      {
        cwd: tempDir,
        encoding: 'utf8',
        env: {
          ...process.env,
          GH_CALL_COUNT: 'gh-call-count',
          GH_MODE: mode,
          GITHUB_REPOSITORY: 'example/chimera',
          RELEASE_TAG: tag,
        },
        timeout: 10000,
      },
    );
    if (result.error) throw result.error;
    return {
      code: result.status,
      count: Number(await fs.readFile(callCount, 'utf8')),
      stderr: result.stderr,
      stdout: result.stdout,
    };
  } finally {
    await fs.rm(tempDir, { recursive: true });
  }
}

test('retries eventual 404s and accepts a visible draft', async () => {
  const result = await runValidator({ mode: 'eventual' });
  assert.equal(result.code, 0);
  assert.equal(result.count, 3);
  assert.match(result.stdout, /is a draft; continuing/);
});

test('rejects a release that is no longer a draft', async () => {
  const result = await runValidator({ mode: 'published' });
  assert.equal(result.code, 1);
  assert.equal(result.count, 1);
  assert.match(result.stderr, /must still be a draft/);
});

test('fails immediately on non-404 GitHub errors', async () => {
  const result = await runValidator({ mode: 'permission-error' });
  assert.equal(result.code, 1);
  assert.equal(result.count, 1);
  assert.match(result.stderr, /HTTP 403/);
});

test('bounds retries when the release remains undiscoverable', async () => {
  const result = await runValidator({ mode: 'missing' });
  assert.equal(result.code, 1);
  assert.equal(result.count, 12);
  assert.match(result.stderr, /not discoverable after 12 attempts/);
});

test('rejects an invalid tag without querying GitHub', async () => {
  const result = await runValidator({ mode: 'eventual', tag: 'latest' });
  assert.equal(result.code, 1);
  assert.equal(result.count, 0);
  assert.match(result.stderr, /Invalid release tag/);
});

test('release preflight has permission to inspect draft releases', async () => {
  const workflow = (await fs.readFile(releaseWorkflow, 'utf8')).replaceAll(
    '\r\n',
    '\n',
  );
  const preflightJob = workflow.match(
    /^  release_preflight:\n([\s\S]*?)(?=^  [a-z0-9_]+:\n)/m,
  )?.[1];

  assert.ok(preflightJob, 'release_preflight job is present');
  assert.match(
    preflightJob,
    /^    permissions:\r?\n(?:      #[^\r\n]*\r?\n)*      contents: write\r?$/m,
  );
});
