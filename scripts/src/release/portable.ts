import {
  mkdir,
  mkdtemp,
  readdir,
  readFile,
  rm,
  stat,
  writeFile,
} from 'node:fs/promises';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import AdmZip from 'adm-zip';
import { runCommand } from '../shared/command.ts';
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

async function collectPortableContents(
  buildDir: string,
  tauriDir: string,
  variant: WindowsBundleVariant,
) {
  if (!(await pathExists(buildDir))) {
    throw new Error('release build directory not found');
  }
  // Only the explicit portable marker belongs in the archive. Never package
  // an existing .config directory: it can contain user profiles and credentials.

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
  const directories = ['resources', 'skills', 'completions'];
  for (const directory of directories) {
    if (!(await stat(path.join(buildDir, directory))).isDirectory())
      throw new Error(`bundle directory missing: ${directory}`);
  }

  if (variant === 'fixed-webview') {
    const webviewPath = await resolveFixedWebviewDirectory(tauriDir);
    if (!(await pathExists(path.join(webviewPath, 'msedgewebview2.exe')))) {
      throw new Error('WebView2 runtime not found');
    }
    return { binaries, directories, webviewPath };
  }
  return { binaries, directories, webviewPath: undefined };
}

export async function createPortableArchive(
  buildDir: string,
  tauriDir: string,
  variant: WindowsBundleVariant,
): Promise<AdmZip> {
  const contents = await collectPortableContents(buildDir, tauriDir, variant);
  const zip = new AdmZip();
  for (const binary of contents.binaries) zip.addLocalFile(binary);
  for (const directory of contents.directories)
    zip.addLocalFolder(path.join(buildDir, directory), directory);
  if (contents.webviewPath) {
    zip.addLocalFolder(contents.webviewPath, FIXED_WEBVIEW_DIR);
  }

  zip.addFile('.config/PORTABLE', Buffer.alloc(0));
  return zip;
}

export async function createPortable7z(
  buildDir: string,
  tauriDir: string,
  archiveFile: string,
) {
  const contents = await collectPortableContents(
    buildDir,
    tauriDir,
    'fixed-webview',
  );
  if (
    !contents.webviewPath ||
    path.basename(contents.webviewPath) !== FIXED_WEBVIEW_DIR
  )
    throw new Error('Run prepare:fixed-webview before archiving');
  // Only include a fresh marker, never the build directory's private .config.
  const staging = await mkdtemp(path.join(tmpdir(), 'chimera-portable-'));
  try {
    await mkdir(path.join(staging, '.config'));
    await writeFile(path.join(staging, '.config', 'PORTABLE'), '');
    const destination = path.resolve(archiveFile);
    await rm(destination, { force: true });
    const result = await runCommand('7z', {
      cwd: staging,
      args: [
        'a',
        '-t7z',
        '-mx9',
        '-bd',
        destination,
        '.config',
        ...contents.binaries,
        ...contents.directories.map((name) => path.join(buildDir, name)),
        contents.webviewPath,
      ],
      stdout: 'inherit',
      stderr: 'inherit',
    });
    if (!result.success)
      throw new Error('Failed to create fixed WebView archive');
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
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
  const packageJson = JSON.parse(
    await readFile(path.join(cwd, 'package.json'), 'utf8'),
  );
  const version = packageJson.version;

  const dir = path.join(cwd, buildDir);
  const tauri = path.join(cwd, 'backend/tauri');
  const base = `Chimera_${version}_${rustArch}`;
  if (variant === 'fixed-webview') {
    await createPortable7z(dir, tauri, `${base}_fixed-webview_portable.7z`);
  } else {
    const zip = await createPortableArchive(dir, tauri, variant);
    zip.writeZip(`${base}_portable.zip`);
  }
  consola.success('Created portable archive');
}

if (import.meta.main) {
  resolvePortable().catch((err) => {
    consola.error(err);
    process.exit(1);
  });
}
