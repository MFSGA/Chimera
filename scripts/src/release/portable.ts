import { readdir, readFile, stat } from 'node:fs/promises';
import * as path from 'node:path';
import AdmZip from 'adm-zip';
import { consola } from '../shared/logger.ts';
import { pathExists } from '../shared/path-exists.ts';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';

const FIXED_WEBVIEW_DIR = 'WebView2';
type WindowsBundleVariant = 'standard' | 'fixed-webview';

/** The CAB extraction directory may be versioned; the portable layout is always WebView2. */
export async function resolveFixedWebviewDirectory(
  tauriDir: string,
): Promise<string> {
  const canonical = path.join(tauriDir, FIXED_WEBVIEW_DIR);
  if (await pathExists(path.join(canonical, 'msedgewebview2.exe')))
    return canonical;
  const matches: string[] = [];
  for (const entry of await readdir(tauriDir, { withFileTypes: true })) {
    if (
      entry.isDirectory() &&
      entry.name.includes('WebView2') &&
      (await pathExists(path.join(tauriDir, entry.name, 'msedgewebview2.exe')))
    ) {
      matches.push(path.join(tauriDir, entry.name));
    }
  }
  if (matches.length !== 1)
    throw new Error('WebView2 runtime not found or ambiguous');
  return matches[0];
}

export async function createPortableArchive(
  buildDir: string,
  tauriDir: string,
  variant: WindowsBundleVariant,
): Promise<AdmZip> {
  if (!(await pathExists(buildDir))) {
    throw new Error('release build directory not found');
  }
  // Only the explicit portable marker belongs in the archive. Never package
  // an existing .config directory: it can contain user profiles and credentials.
  const zip = new AdmZip();
  let mainEntryPath = path.join(buildDir, 'Chimera.exe');
  if (!(await pathExists(mainEntryPath))) {
    mainEntryPath = path.join(buildDir, 'chimera.exe');
  }
  // Keep every Chimera-specific core as well as the ref CLI and service.
  // Fail closed on missing inputs rather than publishing an incomplete archive.
  const binaries = [
    mainEntryPath,
    ...[
      'clash',
      'mihomo',
      'mihomo-alpha',
      'clash-rs',
      'clash-rs-alpha',
      'chimera-client',
      'chimera-client-alpha',
      'chimera-service',
      'chimera-cli',
    ].map((name) => path.join(buildDir, name + '.exe')),
  ];
  for (const binary of binaries) {
    if (!(await stat(binary)).isFile())
      throw new Error(`bundle binary missing: ${binary}`);
    zip.addLocalFile(binary);
  }
  const requiredResources = [
    'skills/chimera-cli/SKILL.md',
    'skills/chimera-cli/references/commands.md',
    'skills/chimera-cli/references/troubleshooting.md',
    'completions/chimera-cli.bash',
    'completions/_chimera-cli',
    'completions/chimera-cli.fish',
    'completions/_chimera-cli.ps1',
  ];
  for (const file of requiredResources) {
    if (!(await stat(path.join(buildDir, file))).isFile())
      throw new Error(`bundle resource missing: ${file}`);
  }
  for (const directory of ['resources', 'skills', 'completions']) {
    if (!(await stat(path.join(buildDir, directory))).isDirectory())
      throw new Error(`bundle directory missing: ${directory}`);
    zip.addLocalFolder(path.join(buildDir, directory), directory);
  }

  if (variant === 'fixed-webview') {
    const webviewPath = await resolveFixedWebviewDirectory(tauriDir);
    if (!(await pathExists(path.join(webviewPath, 'msedgewebview2.exe')))) {
      throw new Error('WebView2 runtime not found');
    }
    zip.addLocalFolder(webviewPath, FIXED_WEBVIEW_DIR);
  }

  zip.addFile('.config/PORTABLE', Buffer.alloc(0));
  return zip;
}

async function resolvePortable() {
  if (process.platform !== 'win32') return;

  const cwd = WORKSPACE_ROOT;
  const rustArch = process.env['RUST_ARCH'] ?? 'x86_64';
  if (!['x86_64', 'aarch64'].includes(rustArch))
    throw new Error('Unsupported Windows architecture');
  const variant = process.argv.slice(2).includes('--fixed-webview')
    ? 'fixed-webview'
    : 'standard';
  const buildDir =
    rustArch === 'x86_64'
      ? 'backend/target/release'
      : `backend/target/${rustArch}-pc-windows-msvc/release`;
  const zip = await createPortableArchive(
    path.join(cwd, buildDir),
    path.join(cwd, 'backend/tauri'),
    variant,
  );

  const packageJson = JSON.parse(
    await readFile(path.join(cwd, 'package.json'), 'utf8'),
  );
  const version = packageJson.version;

  const zipFile = `Chimera_${version}_${rustArch}${
    variant === 'fixed-webview' ? '_fixed-webview' : ''
  }_portable.zip`;
  zip.writeZip(zipFile);

  consola.success('create portable zip successfully');
}

if (import.meta.main) {
  resolvePortable().catch((err) => {
    consola.error(err);
    process.exit(1);
  });
}
