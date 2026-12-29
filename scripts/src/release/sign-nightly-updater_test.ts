import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { runCommand } from '../shared/command.ts';
import {
  collectUpdaterPlatforms,
  type ReleaseAsset,
} from '../updater/updater-platforms.ts';

const tauriCli = createRequire(import.meta.url).resolve(
  '@tauri-apps/cli/tauri.js',
);

const script = fileURLToPath(
  new URL('sign-nightly-updater.ts', import.meta.url),
);
const version = '0.15.3-alpha+0e1f88a';

// Run the repository CLI with no inherited signing credentials. Every file,
// including the temporary keypair, belongs to this test.
function runNode(
  cwd: string,
  args: string[],
  env: Record<string, string> = {},
) {
  return runCommand(process.execPath, {
    args,
    cwd,
    env,
    clearEnv: true,
    signal: AbortSignal.timeout(60_000),
  });
}

async function makeTestKey(directory: string) {
  const keyPath = path.join(directory, 'test.key');
  const generated = await runNode(directory, [
    tauriCli,
    'signer',
    'generate',
    '--ci',
    '--password',
    '',
    '--write-keys',
    keyPath,
  ]);
  assert.equal(generated.success, true);
  return {
    TAURI_SIGNING_PRIVATE_KEY: await readFile(keyPath, 'utf8'),
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: '',
  };
}

test('nightly updater signatures bind both NSIS architectures and AppImage to the prepared version', async (t) => {
  const directory = await mkdtemp(path.join(tmpdir(), 'chimera-sign-test-'));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const env = await makeTestKey(directory);
  await writeFile(
    path.join(directory, 'package.json'),
    JSON.stringify({ version }),
  );
  const archives = [
    'Chimera_0.15.3_x64-setup.exe',
    'Chimera_0.15.3_fixed-webview-x64-setup.exe',
    'Chimera_0.15.3_arm64-setup.exe',
    'Chimera_0.15.3_fixed-webview-arm64-setup.exe',
    'Chimera_0.15.3+alpha.0e1f88a_amd64.AppImage',
  ];
  const assets: ReleaseAsset[] = [];
  for (const name of archives) {
    const linux = name.endsWith('.AppImage');
    const bundleDir = path.join(
      directory,
      'backend/target',
      name.includes('arm64') ? 'aarch64-pc-windows-msvc' : '',
      'release/bundle',
      linux ? 'appimage' : 'nsis',
    );
    await mkdir(bundleDir, { recursive: true });
    const archive = path.join(bundleDir, name);
    await writeFile(archive, `updater fixture ${name}`);
    const signed = await runNode(
      directory,
      [
        tauriCli,
        'signer',
        'sign',
        '--app-version',
        linux ? '0.15.3+alpha.0e1f88a' : '0.15.3',
        archive,
      ],
      env,
    );
    assert.equal(signed.success, true);
    assets.push(
      { name, browser_download_url: archive },
      { name: `${name}.sig`, browser_download_url: `${archive}.sig` },
    );
  }
  const loadSignature = (file: string) => readFile(file, 'utf8');
  await assert.rejects(
    collectUpdaterPlatforms(assets, loadSignature, version),
    /Signed version mismatch/,
  );
  const result = await runNode(directory, [script], env);
  assert.equal(result.success, true, result.stderr.toString('utf8'));
  assert.equal(result.stdout.length, 0);
  for (const fixed of [false, true]) {
    const platforms = await collectUpdaterPlatforms(
      assets,
      loadSignature,
      `v${version}`,
      fixed,
    );
    assert.equal(Object.keys(platforms).length, fixed ? 3 : 5);
    for (const { signature, url } of Object.values(platforms)) {
      assert.ok(
        atob(signature).split('\n')[2].endsWith(`\tversion:${version}`),
      );
      assert.equal(
        await readFile(url, 'utf8'),
        `updater fixture ${path.basename(url)}`,
      );
    }
  }
});

test('signing stops on unprepared versions, absent installers and a missing signing key', async (t) => {
  const directory = await mkdtemp(path.join(tmpdir(), 'chimera-no-sign-'));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const pkg = path.join(directory, 'package.json');
  const bundle = path.join(directory, 'backend/target/release/bundle/nsis');
  await mkdir(bundle, { recursive: true });
  await writeFile(path.join(bundle, 'helper.exe'), 'not an installer');
  await writeFile(pkg, JSON.stringify({ version: '0.30.1' }));
  const stable = await runNode(directory, [script]);
  assert.equal(stable.success, false);
  assert.match(stable.stderr.toString(), /prepare:nightly/);
  await writeFile(pkg, JSON.stringify({ version }));
  const empty = await runNode(directory, [script]);
  assert.equal(empty.success, false);
  assert.match(empty.stderr.toString(), /No nightly updater archives found/);
  const archive = path.join(bundle, 'Chimera_0.15.3_x64-setup.exe');
  await writeFile(archive, 'fixture');
  await writeFile(`${archive}.sig`, 'previous');
  const unsigned = await runNode(directory, [script]);
  assert.equal(unsigned.success, false);
  assert.match(unsigned.stderr.toString(), /Failed to sign/);
  assert.equal(await readFile(`${archive}.sig`, 'utf8'), 'previous');
});

test('macOS checks the run commit and the existing signature without signing access', async (t) => {
  const dir = await mkdtemp(path.join(tmpdir(), 'chimera-macos-check-'));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const overrides = path.join(dir, 'backend/tauri/overrides');
  await mkdir(overrides, { recursive: true });
  await writeFile(
    path.join(overrides, 'nightly.conf.json'),
    JSON.stringify({ version: '0.15.3' }),
  );
  await writeFile(path.join(dir, 'package.json'), JSON.stringify({ version }));
  const signingEnv = await makeTestKey(dir);
  const check = (hash: string) =>
    runNode(dir, [script, '--check-macos'], { GITHUB_SHA: hash });
  const sha = '0e1f88a7826a26f2b91db948fecff35fd6e5d21b';
  const bundle = path.join(
    dir,
    'backend/target/aarch64-apple-darwin/release/bundle/macos',
  );
  await mkdir(bundle, { recursive: true });
  const archive = path.join(bundle, 'Chimera.aarch64.app.tar.gz');
  await writeFile(archive, 'macOS updater fixture');
  for (const signedVersion of ['0.15.3', version]) {
    const signed = await runNode(
      dir,
      [tauriCli, 'signer', 'sign', '--app-version', signedVersion, archive],
      signingEnv,
    );
    assert.equal(signed.success, true);
    const before = await readFile(archive + '.sig');
    const result = await check(sha);
    assert.equal(result.success, signedVersion === version);
    if (signedVersion !== version)
      assert.match(result.stderr.toString(), /Signed version mismatch/);
    assert.deepEqual(await readFile(archive + '.sig'), before);
  }
  const stale = await check('a'.repeat(40));
  assert.equal(stale.success, false);
  assert.match(stale.stderr.toString(), /Unexpected nightly version/);
});
