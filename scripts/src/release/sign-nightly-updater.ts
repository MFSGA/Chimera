import { glob, readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import * as path from 'node:path';
import { parseArgs } from 'node:util';
import { runCommand } from '../shared/command.ts';
import { assertSignedVersion } from '../updater/updater-platforms.ts';

async function main() {
  const { values } = parseArgs({
    options: { 'check-macos': { type: 'boolean' } },
  });
  const workspaceRoot = process.cwd();
  const { version } = JSON.parse(
    await readFile(path.join(workspaceRoot, 'package.json'), 'utf8'),
  );
  if (
    typeof version !== 'string' ||
    !/^\d+\.\d+\.\d+-alpha\+[0-9a-f]{7}$/.test(version)
  ) {
    throw new Error(
      'Run prepare:nightly before signing nightly updater archives',
    );
  }
  // A stale package.json must fail the build before the rolling tag moves.
  if (process.env.GITHUB_SHA) {
    const nightly = JSON.parse(
      await readFile(
        path.join(workspaceRoot, 'backend/tauri/overrides/nightly.conf.json'),
        'utf8',
      ),
    );
    const expected = `${nightly.version}-alpha+${process.env.GITHUB_SHA.slice(0, 7)}`;
    if (version !== expected)
      throw new Error(`Unexpected nightly version: ${version} != ${expected}`);
  }
  // macOS already carries the app version. Inspect its renamed archive
  // without invoking the signer or passing the private key to the step.
  const checkMacos = values['check-macos'];
  const patterns = checkMacos
    ? ['backend/target/**/release/bundle/macos/*.app.tar.gz']
    : [
        'backend/target/**/release/bundle/nsis/*-setup.exe',
        'backend/target/**/release/bundle/appimage/*.AppImage',
      ];
  const archives = await Array.fromAsync(
    glob(patterns, { cwd: workspaceRoot }),
  );
  if (archives.length === 0) {
    throw new Error('No nightly updater archives found');
  }

  // Installer versions differ from the release version for Windows and RPM/DEB.
  // Bind updater signatures to the version compiled as CHIMERA_VERSION instead.
  for (const archive of archives) {
    if (!checkMacos) await signFile(archive, version);
    // Fail the build before uploading a stale sidecar or advancing pre-release.
    assertSignedVersion(
      archive,
      (await readFile(`${archive}.sig`, 'utf8')).trim(),
      version,
    );
  }
}

if (import.meta.main) {
  main().catch((err) => {
    console.error(err);
    process.exit(1);
  });
}

export async function signFile(archive: string, version: string) {
  const tauriCli = createRequire(import.meta.url).resolve(
    '@tauri-apps/cli/tauri.js',
  );
  const result = await runCommand(process.execPath, {
    args: [tauriCli, 'signer', 'sign', '--app-version', version, archive],
    cwd: process.cwd(),
    stdout: 'null',
    stderr: 'inherit',
  });
  if (!result.success) throw new Error(`Failed to sign ${archive}`);
  assertSignedVersion(
    archive,
    (await readFile(archive + '.sig', 'utf8')).trim(),
    version,
  );
}
