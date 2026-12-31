import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { promisify } from 'node:util';
import type { Octokit } from 'octokit';
import {
  createNightlyUpdaterPayloads,
  getOrCreateUpdaterRelease,
  nightlyBuildHash,
  resolveShortHash,
  resolveUpdater,
} from './updater-nightly.ts';
import { targetsForArchive } from './updater-platforms.ts';

const exec = promisify(execFile);

function declaration(url: string, app = '0.15.3-alpha+abcdef0') {
  const name = path.basename(url).replace('.core-compat.json', '');
  const policy = JSON.parse(
    readFileSync(new URL('../../../core-compat.json', import.meta.url), 'utf8'),
  );
  return JSON.stringify(
    Object.fromEntries(
      targetsForArchive(name).map((target) => [
        'nightly/' + target,
        {
          signature: 'fixture',
          payload: JSON.stringify({
            ...policy,
            app,
            target,
            channel: 'nightly',
            package_sha256: 'a'.repeat(64),
          }),
        },
      ]),
    ),
  );
}
function assets(names: string[]) {
  return names.map((name, index) => ({
    id: index + 1,
    digest: 'sha256:' + 'a'.repeat(64),
    name,
    browser_download_url: `https://github.com/MFSGA/Chimera/releases/download/pre-release/${name}`,
  }));
}

const stableNames = [
  'Chimera_0.27.1_x64-setup.exe',
  'Chimera_0.27.1_arm64-setup.exe',
  'Chimera.x64.app.tar.gz',
  'Chimera.aarch64.app.tar.gz',
  'Chimera_0.27.1_amd64.AppImage',
];
const fixedNames = ['Chimera_0.27.1_x64-fixed-webview-setup.exe'];

function paired(names: string[]) {
  return assets(
    names.flatMap((name) => [name, `${name}.sig`, name + '.core-compat.json']),
  );
}

// Model the Tauri envelope, independently of asset mapping. The signer
// integration test exercises real .sig files with a disposable key.
function signature(version = '0.15.3-alpha+abcdef0') {
  return btoa(
    `untrusted comment: fixture\nsignature\ntrusted comment: timestamp:1\tfile:app\tversion:${version}\nglobal signature\n`,
  );
}

test('a Node import does not start GitHub updater mutations', () => {
  assert.equal(typeof resolveUpdater, 'function');
  assert.equal(nightlyBuildHash('v0.15.3-alpha+abcdef0123456789'), 'abcdef0');
  assert.equal(nightlyBuildHash('0.15.3+abcdef0'), 'abcdef0');
  assert.equal(nightlyBuildHash('v0.15.3'), undefined);
  assert.equal(nightlyBuildHash('v0.15.3-alpha+bad'), undefined);
});

test('nightly short commit uses latest.json first, with strict version checks', async () => {
  const original = globalThis.fetch;
  try {
    globalThis.fetch = (async () =>
      Response.json({ version: 'v0.15.3-alpha+abcdef012345' })) as typeof fetch;
    assert.equal(await resolveShortHash(assets(['latest.json'])), 'abcdef0');
  } finally {
    globalThis.fetch = original;
  }
});

test('missing latest.json hash falls back to exact seven chars of the pre-release Git tag', async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'chimera-updater-tag-'));
  const original = globalThis.fetch;
  try {
    await exec('git', ['init', '-q'], { cwd: root });
    await exec(
      'git',
      [
        '-c',
        'user.name=Fixture',
        '-c',
        'user.email=fixture@example.invalid',
        'commit',
        '--allow-empty',
        '-qm',
        'tag-fixture',
      ],
      { cwd: root },
    );
    await exec('git', ['tag', 'pre-release'], { cwd: root });
    const { stdout } = await exec('git', ['rev-parse', 'HEAD'], { cwd: root });
    globalThis.fetch = (async () =>
      Response.json({ version: 'invalid' })) as typeof fetch;
    assert.equal(
      await resolveShortHash(assets(['latest.json']), root),
      stdout.trim().slice(0, 7),
    );
  } finally {
    globalThis.fetch = original;
    await rm(root, { recursive: true, force: true });
  }
});

test('standard updater builds all platform entries and valid proxied URLs', async () => {
  const input = paired(stableNames);
  const signatures: string[] = [];
  const { updateData, proxyData } = await createNightlyUpdaterPayloads(
    input,
    '0.15.3',
    'abcdef0',
    false,
    async (url) => {
      if (url.endsWith('.json')) return declaration(url);
      signatures.push(url);
      return signature();
    },
    () => '2026-11-12T04:00:00.000Z',
  );
  assert.equal(signatures.length, 5);
  assert.equal(updateData.version, 'v0.15.3-alpha+abcdef0');
  assert.equal(updateData.pub_date, '2026-11-12T04:00:00.000Z');
  for (const target of [
    'windows-x86_64',
    'windows-aarch64',
    'linux',
    'darwin',
    'darwin-aarch64',
  ]) {
    const signed = updateData.platforms[target].core_compat;
    assert.ok(signed);
    assert.equal(JSON.parse(signed.payload).target, target);
    assert.deepEqual(proxyData.platforms[target].core_compat, signed);
    assert.equal(updateData.platforms[target].signature, signature());
    assert.ok(
      updateData.platforms[target].url.startsWith('https://github.com/MFSGA/'),
    );
    assert.equal(proxyData.platforms[target].signature, signature());
    assert.ok(
      proxyData.platforms[target].url.startsWith('https://gh-proxy.com/'),
    );
  }
});

test('fixed WebView updater accepts only fixed assets and fails on missing signatures', async () => {
  const selected = paired([...stableNames, ...fixedNames]);
  const result = await createNightlyUpdaterPayloads(
    selected,
    '0.15.3',
    'abcdef0',
    true,
    async (url) => (url.endsWith('.json') ? declaration(url) : signature()),
  );
  assert.ok(result.updateData.platforms['windows-x86_64']);
  assert.equal(result.updateData.platforms['darwin'], undefined);
  await assert.rejects(
    createNightlyUpdaterPayloads(
      assets(fixedNames),
      '0.15.3',
      'abcdef0',
      true,
      async (url) => (url.endsWith('.json') ? declaration(url) : signature()),
    ),
    /missing updater signature/,
  );
});

test('missing targets and duplicate updater assets cause failure before publishing', async () => {
  await assert.rejects(
    createNightlyUpdaterPayloads(
      paired(['Chimera_0.27.1_x64-setup.exe']),
      '0.15.3',
      'abcdef0',
      false,
      async (url) => (url.endsWith('.json') ? declaration(url) : signature()),
    ),
    /missing updater platform/,
  );
  await assert.rejects(
    createNightlyUpdaterPayloads(
      paired([...fixedNames, ...fixedNames]),
      '0.15.3',
      'abcdef0',
      true,
      async (url) => (url.endsWith('.json') ? declaration(url) : signature()),
    ),
    /multiple updater assets/,
  );
});

// Reproduce the actual Windows and AppImage versions from run 52468823060.
// A single stale pair must block generation of both manifests.
test('nightly feeds reject installer versions and a different seven-digit build hash', async () => {
  for (const [name, version] of [
    [stableNames[0], '0.15.3'],
    [stableNames[1], '0.15.3'],
    [stableNames[4], '0.15.3+alpha.0e1f88a'],
    [stableNames[2], '0.15.3-alpha+1234567'],
    [fixedNames[0], '0.15.3'],
  ]) {
    await assert.rejects(
      createNightlyUpdaterPayloads(
        paired([...stableNames, ...fixedNames]),
        '0.15.3',
        '0e1f88a',
        name === fixedNames[0],
        async (url) =>
          url.endsWith('.json')
            ? declaration(url, '0.15.3-alpha+0e1f88a')
            : signature(
                url.endsWith('/' + name + '.sig')
                  ? version
                  : '0.15.3-alpha+0e1f88a',
              ),
      ),
      {
        message: `Signed version mismatch for ${name}: ${version} != v0.15.3-alpha+0e1f88a`,
      },
    );
  }
});

test('a missing updater tag allows creating a replacement release', async () => {
  let created = 0;
  const fake = {
    rest: {
      repos: {
        getReleaseByTag: async () => {
          throw Object.assign(new Error('missing'), { status: 404 });
        },
        createRelease: async () => {
          created++;
          return { data: { id: 9, assets: [] } };
        },
      },
    },
  } as unknown as Octokit;
  const release = await getOrCreateUpdaterRelease(fake, {
    owner: 'MFSGA',
    repo: 'Chimera',
  });
  assert.equal(release.id, 9);
  assert.equal(created, 1);
});

test('release lookup errors other than 404 must not create a new release', async () => {
  let creates = 0;
  const fake = {
    rest: {
      repos: {
        getReleaseByTag: async () => {
          throw Object.assign(new Error('forbidden'), { status: 403 });
        },
        createRelease: async () => {
          creates++;
          return { data: { id: 2, assets: [] } };
        },
      },
    },
  } as unknown as Octokit;
  await assert.rejects(
    getOrCreateUpdaterRelease(fake, { owner: 'MFSGA', repo: 'Chimera' }),
    /forbidden/,
  );
  assert.equal(creates, 0);
});

test('nightly fails closed on missing or mismatched package declarations', async () => {
  const build = (input: ReturnType<typeof paired>) =>
    createNightlyUpdaterPayloads(
      input,
      '0.15.3',
      'abcdef0',
      true,
      async (url) => (url.endsWith('.json') ? declaration(url) : signature()),
    );
  const input = paired(fixedNames);
  await assert.rejects(
    build(input.filter((asset) => !asset.name.endsWith('.json'))),
    /Missing core policy/,
  );
  input[0].digest = 'sha256:' + 'b'.repeat(64);
  await assert.rejects(build(input), /Core policy mismatch/);
});
