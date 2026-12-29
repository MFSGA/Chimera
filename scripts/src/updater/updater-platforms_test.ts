import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  collectUpdaterPlatforms,
  type ReleaseAsset,
} from './updater-platforms.ts';

function asset(name: string): ReleaseAsset {
  return { name, browser_download_url: `https://example.com/${name}` };
}

function signature(version?: string, file = 'app.zip'): string {
  const comment = `timestamp:1\tfile:${file}${
    version ? `\tversion:${version}` : ''
  }`;
  return btoa(
    `untrusted comment: test\nsignature\ntrusted comment: ${comment}\nglobal signature\n`,
  );
}

test('nightly manifest rejects installer versions and different build hashes', async () => {
  for (const version of ['2.0.0', '2.0.0+alpha.83fbe50', '2.0.0-alpha+old']) {
    const name = 'Chimera_x64-setup.exe';
    await assert.rejects(
      () =>
        collectUpdaterPlatforms(
          [asset(name), asset(`${name}.sig`)],
          () => Promise.resolve(signature(version)),
          'v2.0.0-alpha+83fbe50',
        ),
      { message: /Signed version mismatch/ },
    );
  }
});

test('matching signed versions accept the manifest version with or without v', async () => {
  for (const version of ['2.0.0-alpha+83fbe50', 'v2.0.0-alpha+83fbe50']) {
    const name = 'Chimera_x64-setup.exe';
    const signed = signature(version);
    const platforms = await collectUpdaterPlatforms(
      [asset(name), asset(`${name}.sig`)],
      () => Promise.resolve(signed),
      'v2.0.0-alpha+83fbe50',
    );
    assert.deepStrictEqual(platforms['windows-x86_64'].signature, signed);
  }
});

test('separate standard and fixed WebView manifests pair each signature with the correct installer', async () => {
  const archives = [
    'Chimera_2.0.0_x64-setup.exe',
    'Chimera_2.0.0_fixed-webview-x64-setup.exe',
    'Chimera_2.0.0_arm64-setup.exe',
    'Chimera_2.0.0_fixed-webview-arm64-setup.exe',
    'Chimera_x86_64.app.tar.gz',
    'Chimera_aarch64.app.tar.gz',
    'Chimera_amd64.AppImage',
  ];
  const assets = archives.flatMap((name) => [
    asset(`${name}.sig`),
    asset(name),
  ]);
  assets.push(
    asset('Chimera_fixed-webview_portable.zip'),
    asset('latest.json'),
  );
  const read: string[] = [];
  const loadSignature = async (url: string) => {
    read.push(url);
    return `${signature('2.0.0', url)}\n`;
  };
  const standard = await collectUpdaterPlatforms(
    assets,
    loadSignature,
    '2.0.0',
  );
  const fixed = await collectUpdaterPlatforms(
    assets,
    loadSignature,
    '2.0.0',
    true,
  );
  const expected = (index: number) => {
    const url = `https://example.com/${archives[index]}`;
    return { url, signature: signature('2.0.0', `${url}.sig`) };
  };
  assert.deepStrictEqual(standard, {
    win64: expected(0),
    'windows-x86_64': expected(0),
    'windows-aarch64': expected(2),
    darwin: expected(4),
    'darwin-intel': expected(4),
    'darwin-x86_64': expected(4),
    'darwin-aarch64': expected(5),
    linux: expected(6),
    'linux-x86_64': expected(6),
  });
  assert.deepStrictEqual(fixed, {
    win64: expected(1),
    'windows-x86_64': expected(1),
    'windows-aarch64': expected(3),
  });
  assert.deepStrictEqual(read.length, archives.length);
});

test('a missing, malformed or ambiguous version cannot replace a nightly feed', async () => {
  const name = 'Chimera_x64-setup.exe';
  for (const invalid of [
    'invalid-base64',
    btoa('version:2.0.0'),
    signature(),
    signature('2.0.0\tversion:2.0.0'),
    btoa(
      atob(signature('2.0.0')).replace(
        'trusted comment: timestamp',
        'untrusted comment: timestamp',
      ),
    ),
  ]) {
    await assert.rejects(
      collectUpdaterPlatforms(
        [asset(name), asset(`${name}.sig`)],
        async () => invalid,
        '2.0.0',
      ),
      /Invalid signature|Expected one signed version/,
    );
  }
});

test('incomplete or ambiguous artifacts fail manifest generation', async () => {
  const name = 'Chimera_x64-setup.exe';
  await assert.rejects(
    () =>
      collectUpdaterPlatforms(
        [asset(name)],
        () => Promise.resolve('sig'),
        '2.0.0',
      ),
    { message: /missing updater signature/ },
  );
  await assert.rejects(
    () =>
      collectUpdaterPlatforms(
        [asset(name), asset(`${name}.sig`)],
        () => Promise.resolve(''),
        '2.0.0',
      ),
    { message: /Empty signature/ },
  );
  await assert.rejects(
    () =>
      collectUpdaterPlatforms(
        [asset(name), asset(`${name}.sig`)],
        () => Promise.reject(new Error('download failed')),
        '2.0.0',
      ),
    { message: /download failed/ },
  );
  const duplicate = 'Chimera_old_x64-setup.exe';
  await assert.rejects(
    () =>
      collectUpdaterPlatforms(
        [
          asset(name),
          asset(`${name}.sig`),
          asset(duplicate),
          asset(`${duplicate}.sig`),
        ],
        () => Promise.resolve(signature('2.0.0')),
        '2.0.0',
      ),
    { message: /multiple updater assets/ },
  );
});
