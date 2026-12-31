import { writeFile } from 'node:fs/promises';
import * as path from 'node:path';
import { globby } from 'globby';
import { consola } from '../shared/logger.ts';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';
import { uploadAllFiles } from './file-server.ts';

function requireEnv(name: string): string {
  const value = process.env[name];
  if (!value) {
    consola.fatal(`${name} is required`);
    process.exit(1);
  }
  return value;
}

const FILE_SERVER_TOKEN = requireEnv('FILE_SERVER_TOKEN');
const FOLDER_PATH = requireEnv('FOLDER_PATH');

const patterns = process.argv.slice(2);
if (patterns.length === 0) {
  consola.fatal('No file patterns provided as arguments');
  process.exit(1);
}

consola.info(`Searching for files matching: ${patterns.join(', ')}`);
const files = await globby(patterns, { cwd: WORKSPACE_ROOT, absolute: true });

consola.info(`Found ${files.length} files:`);
for (const f of files) {
  consola.info(`  ${path.basename(f)}`);
}

const results =
  files.length > 0
    ? await uploadAllFiles(files, FILE_SERVER_TOKEN, FOLDER_PATH)
    : [];

const outputPath = path.join(WORKSPACE_ROOT, 'upload-results.json');
await writeFile(outputPath, JSON.stringify(results, null, 2));
consola.success(
  `Upload complete. ${results.length} files uploaded. Results written to ${outputPath}`,
);
