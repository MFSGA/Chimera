import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { promisify } from 'node:util';
import { generateGitInfo } from './generate-git-info.ts';

const exec = promisify(execFile);

test('Git info records the reference author, commit hash and date', async () => {
  const cwd = await mkdtemp(path.join(tmpdir(), 'chimera-git-info-'));
  try {
    await exec('git', ['init', '-q'], { cwd });
    await exec(
      'git',
      [
        '-c',
        'user.name=Fixture Committer',
        '-c',
        'user.email=fixture@example.invalid',
        '-c',
        'commit.gpgsign=false',
        'commit',
        '--allow-empty',
        '--author=Fixture Author <author@example.invalid>',
        '-qm',
        'fixture',
      ],
      { cwd },
    );
    const { stdout } = await exec(
      'git',
      ['show', '--format=%H%n%cI', '--no-patch'],
      { cwd },
    );
    const [hash, time] = stdout.trim().split('\n');
    const expected = { hash, author: 'Fixture Author', time };
    assert.deepEqual(await generateGitInfo(cwd), expected);
    assert.deepEqual(
      JSON.parse(
        await readFile(
          path.join(cwd, 'backend/tauri/tmp/git-info.json'),
          'utf8',
        ),
      ),
      expected,
    );
  } finally {
    await rm(cwd, { recursive: true, force: true });
  }
});

test('a failed Git command never writes false build metadata', async () => {
  const cwd = await mkdtemp(path.join(tmpdir(), 'chimera-git-info-invalid-'));
  try {
    await assert.rejects(generateGitInfo(cwd));
    await assert.rejects(
      readFile(path.join(cwd, 'backend/tauri/tmp/git-info.json'), 'utf8'),
      { code: 'ENOENT' },
    );
  } finally {
    await rm(cwd, { recursive: true, force: true });
  }
});
