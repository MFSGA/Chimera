import { readFile, stat } from 'node:fs/promises';
import * as path from 'node:path';
import { parseArgs } from 'node:util';
import { parse as parseToml } from 'smol-toml';
import { z } from 'zod';
import { COMPLETION_TARGETS } from '../release/generate-completions.ts';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';

// Keep the Windows portable archive and all six Tauri builds on the same
// required CLI, service and core inventory, even if a config entry is removed.
export const BUNDLE_SIDECARS = [
  'clash',
  'mihomo',
  'clash-rs',
  'clash-rs-alpha',
  'chimera-client',
  'chimera-client-alpha',
  'chimera-service',
  'chimera-cli',
];

const skillFiles = [
  'SKILL.md',
  'references/commands.md',
  'references/troubleshooting.md',
];

export const CLI_RESOURCES = [
  ...skillFiles.map((file) => `skills/chimera-cli/${file}`),
  ...COMPLETION_TARGETS.map(({ fileName }) => `completions/${fileName}`),
];

const crossTarget = 'aarch64-unknown-linux-gnu';
const bundleSchema = z.object({
  resources: z.record(z.string(), z.string()),
  externalBin: z.array(z.string()),
  icon: z.array(z.string()).nonempty(),
});

interface BundleOptions {
  target: string;
  nightly?: boolean;
  fixedWebview?: boolean;
  skillsDir?: string;
  coreCompatFile?: string;
}

async function checkCrossMount(
  root: string,
  { skillsDir, coreCompatFile }: BundleOptions,
) {
  const config = parseToml(
    await readFile(path.join(root, 'backend/Cross.toml'), 'utf8'),
  );
  const mount = z
    .object({
      target: z.object({
        [crossTarget]: z.object({
          env: z.object({ volumes: z.array(z.string()) }),
        }),
      }),
    })
    .safeParse(config);
  if (
    !mount.success ||
    !mount.data.target[crossTarget].env.volumes.includes('CHIMERA_SKILLS_DIR')
  ) {
    throw new Error(
      'backend/Cross.toml must mount CHIMERA_SKILLS_DIR for Linux ARM64',
    );
  }
  if (!skillsDir || path.resolve(skillsDir) !== path.join(root, 'skills')) {
    throw new Error(
      'CHIMERA_SKILLS_DIR must point to the repository skills directory',
    );
  }
  if (
    !mount.data.target[crossTarget].env.volumes.includes(
      'CHIMERA_CORE_COMPAT_FILE',
    )
  ) {
    throw new Error(
      'backend/Cross.toml must mount CHIMERA_CORE_COMPAT_FILE for Linux ARM64',
    );
  }
  if (
    !coreCompatFile ||
    path.resolve(coreCompatFile) !== path.join(root, 'core-compat.json')
  ) {
    throw new Error(
      'CHIMERA_CORE_COMPAT_FILE must point to the repository core-compat.json',
    );
  }
  const policy = await stat(coreCompatFile);
  if (!policy.isFile() || policy.size === 0) {
    throw new Error('core-compat.json must be a non-empty file');
  }
}

async function readBundle(tauri: string, file: string) {
  const config = JSON.parse(await readFile(path.join(tauri, file), 'utf8'));
  return config.bundle;
}

async function platformFiles(tauri: string, options: BundleOptions) {
  const { target, nightly, fixedWebview } = options;
  const bundle = await readBundle(
    tauri,
    nightly ? 'tauri.nightly.conf.json' : 'tauri.conf.json',
  );
  const windows = target.endsWith('-pc-windows-msvc');
  if (fixedWebview && !windows)
    throw new Error('Fixed WebView requires a Windows target');
  const files: string[] = [];
  if (windows) {
    files.push(
      'resources/wintun.dll',
      'resources/enableLoopback.exe',
      bundle.windows.nsis.installerHooks,
    );
    if (fixedWebview) {
      const fixed = nightly
        ? bundle
        : await readBundle(tauri, 'tauri.fixed-webview.conf.json');
      const mode = fixed.windows.webviewInstallMode;
      if (mode.type !== 'fixedRuntime' || mode.path !== './WebView2') {
        throw new Error('Expected the fixed WebView2 runtime in ./WebView2');
      }
      files.push('WebView2/msedgewebview2.exe');
    }
  } else if (target.endsWith('-unknown-linux-gnu')) {
    for (const format of ['deb', 'rpm']) {
      files.push(...Object.values<string>(bundle.linux[format].files));
    }
  }
  return { files, bundle: bundleSchema.parse(bundle) };
}

export async function checkBundleResources(
  root: string,
  options: BundleOptions,
) {
  const { target } = options;
  if (
    !/^(x86_64|aarch64)-(apple-darwin|unknown-linux-gnu|pc-windows-msvc)$/.test(
      target,
    )
  ) {
    throw new Error(`Unsupported bundle target: ${target}`);
  }
  if (target === crossTarget) await checkCrossMount(root, options);

  const tauri = path.join(root, 'backend/tauri');
  const { files, bundle } = await platformFiles(tauri, options);
  for (const [source, destination] of Object.entries({
    resources: 'resources',
    '../../skills/chimera-cli': 'skills/chimera-cli',
    completions: 'completions',
  })) {
    if (bundle.resources[source] !== destination) {
      throw new Error(
        `Missing bundle resource mapping: ${source} -> ${destination}`,
      );
    }
  }
  for (const name of BUNDLE_SIDECARS) {
    if (!bundle.externalBin.includes(`sidecar/${name}`)) {
      throw new Error(`Missing bundle.externalBin entry: sidecar/${name}`);
    }
  }
  const suffix = target.endsWith('-pc-windows-msvc') ? '.exe' : '';
  files.push(
    ...bundle.icon,
    ...bundle.externalBin.map((bin) => `${bin}-${target}${suffix}`),
    'resources/Country.mmdb',
    'resources/geoip.dat',
    'resources/geosite.dat',
    ...CLI_RESOURCES.map((file) =>
      file.startsWith('skills/') ? `../../${file}` : file,
    ),
  );

  for (const file of new Set(files)) {
    const entry = await stat(path.join(tauri, file));
    if (!entry.isFile() || entry.size === 0) {
      throw new Error(
        `Expected a non-empty bundle file for ${target}: ${file}`,
      );
    }
  }
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      nightly: { type: 'boolean' },
      'fixed-webview': { type: 'boolean' },
    },
  });
  if (positionals.length !== 1)
    throw new Error('Expected one Rust target triple');
  const target = positionals[0];
  await checkBundleResources(WORKSPACE_ROOT, {
    target,
    nightly: values.nightly,
    fixedWebview: values['fixed-webview'],
    skillsDir: process.env.CHIMERA_SKILLS_DIR,
    coreCompatFile: process.env.CHIMERA_CORE_COMPAT_FILE,
  });
  console.log(`Bundle resources verified for ${target}`);
}
