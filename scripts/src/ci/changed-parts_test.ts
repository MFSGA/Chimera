import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { promisify } from 'node:util';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';
import {
  changedParts,
  classifyChanges,
  creditsChanged,
  partsOf,
  ZERO_SHA,
  type Part,
} from './changed-parts.ts';

const sorted = (parts: Iterable<Part>) => [...parts].sort();

test('files map to the parts that check them', () => {
  const cases: [string, Part[]][] = [
    ['README.md', []],
    ['.github/WORKFLOWS.md', []],
    ['docs/testing/README.md', []],
    ['frontend/chimera/src/main.tsx', ['frontend']],
    ['tauri-e2e/specs/smoke.e2e.ts', ['frontend']],
    ['frontend/chimera/README.md', ['frontend']],
    ['package.json', ['backend', 'frontend', 'scripts']],
    ['pnpm-lock.yaml', ['frontend', 'scripts']],
    ['pnpm-workspace.yaml', ['frontend', 'scripts']],
    ['.npmrc', ['frontend', 'scripts']],
    ['renovate.json', ['scripts']],
    ['.github/workflows/renovate.yaml', ['scripts']],
    ['credits/components.toml', ['backend', 'frontend', 'scripts']],
    ['frontend/interface/src/ipc/bindings.ts', ['backend', 'frontend']],
    ['.prettierrc.cjs', ['backend', 'frontend']],
    ['skills/chimera-cli/SKILL.md', ['backend']],
    ['backend/tauri/src/lib.rs', ['backend']],
    ['backend/chimera-runtime', ['backend']],
    ['backend/Cargo.lock', ['backend']],
    ['rust-toolchain.toml', ['backend']],
    ['scripts/src/ci/changed-parts.ts', ['scripts']],
    ['scripts/src/ci/release-preflight_test.ts', ['scripts']],
    ['scripts/tsconfig.prepare.json', ['scripts']],
    ['manifest/version.json', ['backend', 'frontend', 'scripts']],
    ['frontend/chimera/src/nested/settings.tsx', ['frontend']],
    ['.github/workflows/target-release-build.yaml', ['scripts']],
  ];

  for (const [file, parts] of cases) {
    assert.deepEqual(sorted(partsOf(file)), sorted(parts), file);
  }
});

test('unclassified files check every part', () => {
  for (const file of [
    '.github/workflows/ci.yaml',
    '.gitattributes',
    'new-tool/src/main.rs',
  ]) {
    assert.deepEqual(sorted(partsOf(file)), ['backend', 'frontend', 'scripts']);
  }
});

test('a change checks the union of its files parts', () => {
  assert.deepEqual(
    sorted(
      changedParts([
        'package.json',
        'frontend/chimera/package.json',
        'backend/Cargo.lock',
      ]),
    ),
    ['backend', 'frontend', 'scripts'],
  );
  assert.deepEqual(sorted(changedParts(['README.md', 'docs/a.md'])), []);
  assert.deepEqual(sorted(changedParts([])), []);
});

test('credits cover dependency inputs in every workspace', () => {
  for (const file of [
    'Cargo.toml',
    'backend/Cargo.lock',
    'backend/tauri/Cargo.toml',
    'frontend/chimera/package.json',
    'pnpm-lock.yaml',
    'credits/components.toml',
  ]) {
    assert.equal(creditsChanged(['docs/README.md', file]), true, file);
  }
  assert.equal(
    creditsChanged(['backend/src/lib.rs', 'src/package.json.bak']),
    false,
  );
});

const execFileAsync = promisify(execFile);

// Dependency routing contract: real Git blobs, no packages installed and no
// assumptions about runner availability. A stale working copy must not narrow CI.
test('only JS dependency edits narrow the root package rule, preserving credits and mixed changes', async () => {
  const cwd = await mkdtemp(path.join(tmpdir(), 'chimera-ci-'));
  const file = path.join(cwd, 'package.json');
  const git = async (...args: string[]) =>
    (await execFileAsync('git', args, { cwd })).stdout.trim();
  async function commit(contents: string) {
    await writeFile(file, contents);
    await git('add', '-A');
    await git(
      '-c',
      'user.name=CI fixture',
      '-c',
      'user.email=test@example.invalid',
      '-c',
      'commit.gpgsign=false',
      'commit',
      '-qm',
      'fixture',
    );
    return git('rev-parse', 'HEAD');
  }
  const original = { version: '1.0.0', devDependencies: { vite: '8.0.0' } };
  const updated = { ...original, devDependencies: { vite: '8.0.1' } };
  try {
    await git('init', '-q');
    const base = await commit(JSON.stringify(original));
    await writeFile(path.join(cwd, 'pnpm-lock.yaml'), 'fixture');
    await commit(JSON.stringify(updated));
    const js = await classifyChanges(cwd, base);
    assert.deepEqual(sorted(js.parts), ['frontend', 'scripts']);
    assert.equal(js.credits, true);
    for (const contents of [
      JSON.stringify({ ...updated, version: '1.1.0' }),
      JSON.stringify({ ...updated, scripts: { build: 'changed' } }),
      JSON.stringify({ ...updated, packageManager: 'pnpm@12.0.0' }),
      ...[
        '@tauri-apps/cli',
        'prettier',
        '@ianvs/prettier-plugin-sort-imports',
        'prettier-plugin-tailwindcss',
      ].map((name) =>
        JSON.stringify({ ...updated, devDependencies: { [name]: '1.1.0' } }),
      ),
      '{',
    ]) {
      await commit(contents);
      await writeFile(file, JSON.stringify(original));
      const result = await classifyChanges(cwd, base);
      assert.deepEqual(
        sorted(result.parts),
        ['backend', 'frontend', 'scripts'],
        contents,
      );
      assert.equal(result.credits, true);
    }
    await writeFile(path.join(cwd, 'rust-toolchain.toml'), 'fixture');
    await commit(JSON.stringify(updated));
    assert.deepEqual(sorted((await classifyChanges(cwd, base)).parts), [
      'backend',
      'frontend',
      'scripts',
    ]);
  } finally {
    await rm(cwd, { recursive: true, force: true });
  }
});

test('Node CLI reports changes and appends GITHUB_OUTPUT with every output', async () => {
  const temp = await mkdtemp(path.join(tmpdir(), 'chimera-changed-parts-'));
  const output = path.join(temp, 'github-output.txt');
  const cliPath = path.join(WORKSPACE_ROOT, 'scripts/src/ci/changed-parts.ts');
  const env = { ...process.env, GITHUB_OUTPUT: output };
  try {
    const full = await execFileAsync(process.execPath, [cliPath], {
      cwd: temp,
      env,
    });
    assert.equal(
      full.stdout.trim(),
      'frontend=true\nbackend=true\nscripts=true\ncredits=true',
    );
    assert.equal(
      await readFile(output, 'utf8'),
      'frontend=true\nbackend=true\nscripts=true\ncredits=true\n',
    );

    const unchanged = await execFileAsync(process.execPath, [cliPath, 'HEAD'], {
      cwd: temp,
      env,
    });
    assert.equal(
      unchanged.stdout.trim(),
      'frontend=false\nbackend=false\nscripts=false\ncredits=false',
    );
    assert.equal(
      await readFile(output, 'utf8'),
      'frontend=true\nbackend=true\nscripts=true\ncredits=true\n' +
        'frontend=false\nbackend=false\nscripts=false\ncredits=false\n',
    );

    for (const base of [ZERO_SHA, 'chimera-nonexistent-ref']) {
      const fallback = await execFileAsync(process.execPath, [cliPath, base], {
        cwd: temp,
        env,
      });
      assert.equal(fallback.stdout, full.stdout);
    }
    assert.equal(
      await readFile(output, 'utf8'),
      full.stdout + unchanged.stdout + full.stdout.repeat(2),
    );
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
});
