import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import AdmZip from 'adm-zip';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';
import {
  createPortableArchive,
  resolveFixedWebviewDirectory,
} from './portable.ts';

const tauriConfig = JSON.parse(
  await readFile(
    path.join(WORKSPACE_ROOT, 'backend/tauri/tauri.conf.json'),
    'utf8',
  ),
);
const binaries = [
  'Chimera.exe',
  ...tauriConfig.bundle.externalBin.map(
    (bin: string) => path.basename(bin) + '.exe',
  ),
];
const resources = [
  'resources/Country.mmdb',
  'skills/chimera-cli/SKILL.md',
  'skills/chimera-cli/references/commands.md',
  'skills/chimera-cli/references/troubleshooting.md',
  'completions/chimera-cli.bash',
  'completions/_chimera-cli',
  'completions/chimera-cli.fish',
  'completions/_chimera-cli.ps1',
];
async function fixture(run: (build: string, tauri: string) => Promise<void>) {
  const root = await mkdtemp(path.join(tmpdir(), 'chimera-portable-'));
  const build = path.join(root, 'release'),
    tauri = path.join(root, 'tauri');
  try {
    for (const file of [
      ...binaries,
      ...resources,
      '.config/secret.yaml',
      '.data/private.json',
    ]) {
      const dest = path.join(build, file);
      await mkdir(path.dirname(dest), { recursive: true });
      await writeFile(dest, 'fixture:' + file);
    }
    await mkdir(tauri);
    await run(build, tauri);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
}
async function runtime(tauri: string, name: string) {
  await mkdir(path.join(tauri, name, 'locales'), { recursive: true });
  await writeFile(path.join(tauri, name, 'msedgewebview2.exe'), 'runtime');
  await writeFile(path.join(tauri, name, 'locales/en-US.pak'), 'locale');
}
test('portable archive round-trips every configured sidecar, skill and completion, without personal data', async () => {
  await fixture(async (build, tauri) => {
    for (const variant of ['standard', 'fixed-webview', 'standard'] as const) {
      if (variant === 'fixed-webview')
        await runtime(tauri, 'Microsoft.WebView2.FixedVersionRuntime.test.x64');
      const archive = new AdmZip(
        (await createPortableArchive(build, tauri, variant)).toBuffer(),
      );
      const expected = [...binaries, ...resources, '.config/PORTABLE'];
      if (variant === 'fixed-webview')
        expected.push(
          'WebView2/msedgewebview2.exe',
          'WebView2/locales/en-US.pak',
        );
      assert.deepEqual(
        archive
          .getEntries()
          .filter((e) => !e.isDirectory)
          .map((e) => e.entryName)
          .sort(),
        expected.sort(),
      );
      for (const name of [...binaries, ...resources])
        assert.equal(archive.readAsText(name), 'fixture:' + name);
      assert.equal(archive.readAsText('.config/PORTABLE'), '');
      assert.equal(
        await readFile(path.join(build, '.config/secret.yaml'), 'utf8'),
        'fixture:.config/secret.yaml',
      );
    }
  });
});
test('missing CLI or completion prevents publication', async () => {
  await fixture(async (build, tauri) => {
    await rm(path.join(build, 'chimera-cli.exe'));
    await assert.rejects(
      createPortableArchive(build, tauri, 'standard'),
      /chimera-cli.exe/,
    );
    await writeFile(path.join(build, 'chimera-cli.exe'), 'cli');
    await rm(path.join(build, 'completions/_chimera-cli.ps1'));
    await assert.rejects(
      createPortableArchive(build, tauri, 'standard'),
      /_chimera-cli.ps1/,
    );
  });
});
test('fixed WebView fails without an unambiguous complete runtime directory', async () => {
  await fixture(async (build, tauri) => {
    await assert.rejects(
      createPortableArchive(build, tauri, 'fixed-webview'),
      /WebView2 runtime/,
    );
    await runtime(tauri, 'Microsoft.WebView2.A');
    await runtime(tauri, 'Microsoft.WebView2.B');
    await assert.rejects(resolveFixedWebviewDirectory(tauri), /ambiguous/);
    await runtime(tauri, 'WebView2');
    assert.equal(
      await resolveFixedWebviewDirectory(tauri),
      path.join(tauri, 'WebView2'),
    );
  });
});
test('Linux bundle maps all three system completion paths and ships the CLI skill', () => {
  for (const target of ['deb', 'rpm']) {
    const files = tauriConfig.bundle.linux[target].files;
    assert.equal(
      files['/usr/share/bash-completion/completions/chimera-cli'],
      'completions/chimera-cli.bash',
    );
    assert.equal(
      files['/usr/share/fish/vendor_completions.d/chimera-cli.fish'],
      'completions/chimera-cli.fish',
    );
    assert.equal(
      files[
        target === 'deb'
          ? '/usr/share/zsh/vendor-completions/_chimera-cli'
          : '/usr/share/zsh/site-functions/_chimera-cli'
      ],
      'completions/_chimera-cli',
    );
  }
  assert.equal(
    tauriConfig.bundle.resources['../../skills/chimera-cli'],
    'skills/chimera-cli',
  );
  assert.ok(tauriConfig.bundle.externalBin.includes('sidecar/chimera-cli'));
});

test('fixed-WebView prepare preserves the base config and normalizes the runtime directory', async () => {
  const { prepareFixedWebview } = await import('./prepare-fixed-webview.ts');
  await fixture(async (build, tauri) => {
    await runtime(tauri, 'Microsoft.WebView2.FixedVersionRuntime.test.x64');
    await mkdir(path.join(tauri, 'overrides'));
    const overlay = {
      bundle: {
        windows: {
          webviewInstallMode: { type: 'fixedRuntime', path: 'placeholder' },
        },
      },
      plugins: { updater: { endpoints: ['https://example.test/fixed.json'] } },
    };
    await writeFile(
      path.join(tauri, 'overrides/fixed-webview2.conf.json'),
      JSON.stringify(overlay),
    );
    await writeFile(path.join(tauri, 'tauri.conf.json'), 'base config');
    const dest = await prepareFixedWebview(tauri);
    const expected = structuredClone(overlay);
    expected.bundle.windows.webviewInstallMode.path = './WebView2';
    assert.deepEqual(JSON.parse(await readFile(dest, 'utf8')), expected);
    assert.equal(
      await readFile(path.join(tauri, 'tauri.conf.json'), 'utf8'),
      'base config',
    );
    assert.equal(
      await readFile(path.join(tauri, 'WebView2/msedgewebview2.exe'), 'utf8'),
      'runtime',
    );
    assert.equal(await prepareFixedWebview(tauri), dest);
    const zip = new AdmZip(
      (await createPortableArchive(build, tauri, 'fixed-webview')).toBuffer(),
    );
    assert.equal(zip.readAsText('WebView2/msedgewebview2.exe'), 'runtime');
  });
});
