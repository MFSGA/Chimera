import { rename } from 'node:fs/promises';
import * as path from 'node:path';
import { globby } from 'globby';
import { consola } from '../shared/logger.ts';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';

const TARGET_ARCH =
  process.env['TARGET_ARCH'] ||
  (process.arch === 'arm64' ? 'aarch64' : 'x86_64');
const BACKEND_BUILD_DIR = path.join(WORKSPACE_ROOT, 'backend/target');

/** Ref updater naming preserved, with an injectable build directory for tests. */
export async function renameMacosUpdaterFiles(
  backendBuildDir: string,
  targetArch: string,
) {
  const files = await globby(['**/*.tar.gz', '**/*.sig', '**/*.dmg'], {
    cwd: backendBuildDir,
  });

  for (let file of files) {
    file = path.join(backendBuildDir, file);
    const p = path.parse(file);
    consola.info(`Found file: ${p.base}`);
    if (p.base.includes('.app')) {
      const components = p.base.split('.');
      const newName =
        components[0] + `.${targetArch}.${components.slice(1).join('.')}`;
      const newPath = path.join(p.dir, newName);
      consola.info(`Renaming ${file} to ${newPath}`);
      await rename(file, newPath);
    }
  }
}

if (import.meta.main) {
  consola.info(`WORKSPACE_ROOT: ${WORKSPACE_ROOT}`);
  await renameMacosUpdaterFiles(BACKEND_BUILD_DIR, TARGET_ARCH);
  consola.success('Files renamed successfully');
}
