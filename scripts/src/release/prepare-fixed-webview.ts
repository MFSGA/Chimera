import { readFile, rename, writeFile } from 'node:fs/promises';
import * as path from 'node:path';
import { pathExists } from '../shared/path-exists.ts';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';
import { resolveFixedWebviewDirectory } from './portable.ts';

/** Use the same runtime directory name in the NSIS config and portable archive.
 * Keep the base configuration untouched so standard and fixed builds stay separate.
 */
export async function prepareFixedWebview(tauriDir: string) {
  const runtime = await resolveFixedWebviewDirectory(tauriDir);
  const canonical = path.join(tauriDir, 'WebView2');
  if (runtime !== canonical) {
    if (await pathExists(canonical))
      throw new Error('Existing WebView2 directory is incomplete');
    await rename(runtime, canonical);
  }
  const config = JSON.parse(
    await readFile(
      path.join(tauriDir, 'overrides/fixed-webview2.conf.json'),
      'utf8',
    ),
  );
  config.bundle.windows.webviewInstallMode.path = './WebView2';
  const destination = path.join(tauriDir, 'tauri.fixed-webview.conf.json');
  await writeFile(destination, JSON.stringify(config, null, 2) + '\n');
  return destination;
}
if (import.meta.main) {
  await prepareFixedWebview(path.join(WORKSPACE_ROOT, 'backend/tauri'));
}
