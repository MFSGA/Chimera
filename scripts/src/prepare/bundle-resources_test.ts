import assert from 'node:assert/strict';
import {
  copyFile,
  cp,
  mkdir,
  mkdtemp,
  readFile,
  rename,
  rm,
  writeFile,
} from 'node:fs/promises';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import { test, type TestContext } from 'node:test';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';
import { BUNDLE_SIDECARS, checkBundleResources } from './bundle-resources.ts';

// Use the shipped configuration and skill, but supply a private, single-target
// set of prepared files. No downloads, binaries, installer or container run.
const targets = [
  'aarch64-unknown-linux-gnu',
  'x86_64-unknown-linux-gnu',
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
  'aarch64-pc-windows-msvc',
  'x86_64-pc-windows-msvc',
];

async function fixture(t: TestContext, target: string) {
  const root = await mkdtemp(path.join(tmpdir(), 'chimera-bundle-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const tauri = path.join(root, 'backend/tauri');
  const skillsDir = path.join(root, 'skills');
  const config = JSON.parse(
    await readFile(
      path.join(WORKSPACE_ROOT, 'backend/tauri/tauri.conf.json'),
      'utf8',
    ),
  );
  const put = async (file: string, content = 'prepared') => {
    const destination = path.join(tauri, file);
    await mkdir(path.dirname(destination), { recursive: true });
    await writeFile(destination, content);
  };
  assert(!BUNDLE_SIDECARS.includes('mihomo-alpha'));
  assert(!config.bundle.externalBin.includes('sidecar/mihomo-alpha'));
  await put('tauri.conf.json', JSON.stringify(config));
  await cp(
    path.join(WORKSPACE_ROOT, 'skills/chimera-cli'),
    path.join(skillsDir, 'chimera-cli'),
    { recursive: true },
  );
  await copyFile(
    path.join(WORKSPACE_ROOT, 'backend/Cross.toml'),
    path.join(root, 'backend/Cross.toml'),
  );
  const windows = target.includes('windows');
  const files = [
    ...config.bundle.icon,
    ...config.bundle.externalBin.map(
      (name: string) => `${name}-${target}${windows ? '.exe' : ''}`,
    ),
    'resources/Country.mmdb',
    'resources/geoip.dat',
    'resources/geosite.dat',
    'completions/chimera-cli.bash',
    'completions/_chimera-cli',
    'completions/chimera-cli.fish',
    'completions/_chimera-cli.ps1',
  ];
  if (windows)
    files.push(
      'resources/wintun.dll',
      'resources/enableLoopback.exe',
      'windows/installer-hooks.nsh',
    );
  for (const file of files) await put(file);
  const coreCompatFile = path.join(root, 'core-compat.json');
  await copyFile(path.join(WORKSPACE_ROOT, 'core-compat.json'), coreCompatFile);
  const options = { target, skillsDir, coreCompatFile };
  await checkBundleResources(root, options);
  return { root, tauri, options, config, put };
}

for (const target of targets) {
  test(`${target} accepts prepared inputs but rejects a CLI for another architecture`, async (t) => {
    const { root, tauri, options } = await fixture(t, target);
    const cli = `chimera-cli-${target}${target.includes('windows') ? '.exe' : ''}`;
    const other = cli.includes('aarch64')
      ? cli.replace('aarch64', 'x86_64')
      : cli.replace('x86_64', 'aarch64');
    await rename(
      path.join(tauri, 'sidecar', cli),
      path.join(tauri, 'sidecar', other),
    );
    await assert.rejects(checkBundleResources(root, options), {
      code: 'ENOENT',
      message: new RegExp(cli),
    });
  });
}

test('Linux ARM64 rejects a missing or misdirected skills mount even if files exist on the host', async (t) => {
  const { root, options } = await fixture(t, 'aarch64-unknown-linux-gnu');
  for (const skillsDir of [undefined, root]) {
    await assert.rejects(
      checkBundleResources(root, { ...options, skillsDir }),
      /CHIMERA_SKILLS_DIR/,
    );
  }
  await writeFile(
    path.join(root, 'backend/Cross.toml'),
    '[target.aarch64-unknown-linux-gnu]\nimage = "fixture"\n',
  );
  await assert.rejects(
    checkBundleResources(root, options),
    /Cross\.toml must mount CHIMERA_SKILLS_DIR/,
  );
});

test('Linux ARM64 requires the repository policy both on disk and in the cross container', async (t) => {
  const { root, options } = await fixture(t, 'aarch64-unknown-linux-gnu');
  for (const coreCompatFile of [undefined, root]) {
    await assert.rejects(
      checkBundleResources(root, { ...options, coreCompatFile }),
      /CHIMERA_CORE_COMPAT_FILE/,
    );
  }
  await writeFile(options.coreCompatFile, '');
  await assert.rejects(checkBundleResources(root, options), /non-empty file/);
  await writeFile(
    path.join(root, 'backend/Cross.toml'),
    '[target.aarch64-unknown-linux-gnu.env]\nvolumes = ["CHIMERA_SKILLS_DIR"]\n',
  );
  await assert.rejects(
    checkBundleResources(root, options),
    /must mount CHIMERA_CORE_COMPAT_FILE/,
  );
});

test('missing skill references, empty databases and directories masquerading as completions are rejected', async (t) => {
  const { root, tauri, options, put } = await fixture(t, 'x86_64-apple-darwin');
  const reference = 'references/commands.md';
  await rm(path.join(root, 'skills/chimera-cli', reference));
  await assert.rejects(checkBundleResources(root, options), {
    code: 'ENOENT',
    message: /commands\.md/,
  });
  await put(`../../skills/chimera-cli/${reference}`);
  await put('resources/Country.mmdb', '');
  await assert.rejects(
    checkBundleResources(root, options),
    /non-empty.*Country\.mmdb/,
  );
  await put('resources/Country.mmdb');
  const completion = path.join(tauri, 'completions/_chimera-cli');
  await rm(completion);
  await mkdir(completion);
  await assert.rejects(
    checkBundleResources(root, options),
    /non-empty.*_chimera-cli/,
  );
});

test('nightly must still bundle the skill and service, even when stable inputs are intact', async (t) => {
  const { root, options, config, put } = await fixture(
    t,
    'x86_64-unknown-linux-gnu',
  );
  const nightly = { ...options, nightly: true };
  const save = () => put('tauri.nightly.conf.json', JSON.stringify(config));
  await save();
  await checkBundleResources(root, nightly);
  config.bundle.resources['../../skills/chimera-cli'] = 'wrong';
  await save();
  await assert.rejects(
    checkBundleResources(root, nightly),
    /resource mapping: .*skills\/chimera-cli/,
  );
  config.bundle.resources['../../skills/chimera-cli'] = 'skills/chimera-cli';
  config.bundle.externalBin = config.bundle.externalBin.filter(
    (file: string) => file !== 'sidecar/chimera-service',
  );
  await save();
  await assert.rejects(
    checkBundleResources(root, nightly),
    /externalBin entry: sidecar\/chimera-service/,
  );
  await checkBundleResources(root, options);
});

test('Windows checks the optional fixed WebView only for fixed bundles and always requires Wintun', async (t) => {
  const { root, tauri, options, config, put } = await fixture(
    t,
    'aarch64-pc-windows-msvc',
  );
  const mode = { type: 'fixedRuntime', path: './WebView2' };
  const fixed = { ...options, fixedWebview: true };
  await put(
    'tauri.fixed-webview.conf.json',
    JSON.stringify({ bundle: { windows: { webviewInstallMode: mode } } }),
  );
  await assert.rejects(checkBundleResources(root, fixed), {
    code: 'ENOENT',
    message: /msedgewebview2\.exe/,
  });
  await put('WebView2/msedgewebview2.exe');
  await checkBundleResources(root, fixed);
  config.bundle.windows.webviewInstallMode = mode;
  await put('tauri.nightly.conf.json', JSON.stringify(config));
  await checkBundleResources(root, { ...fixed, nightly: true });
  await rm(path.join(tauri, 'resources/wintun.dll'));
  await assert.rejects(checkBundleResources(root, options), {
    code: 'ENOENT',
    message: /wintun\.dll/,
  });
});
