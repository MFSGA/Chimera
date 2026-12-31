import assert from 'node:assert/strict';
import * as fs from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import * as path from 'node:path';
import { test } from 'node:test';
import { renameMacosUpdaterFiles } from './upload-macos-updater.ts';

test('macOS updater rename preserves ref bundle naming using local files only', async () => {
  const dir = await fs.mkdtemp(join(tmpdir(), 'chimera-macos-updater-'));
  try {
    const bundle = path.join(dir, 'release/bundle');
    await fs.mkdir(bundle, { recursive: true });
    const originals = [
      'Chimera.app.tar.gz',
      'Chimera.app.tar.gz.sig',
      'Chimera_0.15.3.dmg',
      'unrelated.tar.gz',
    ];
    for (const name of originals) {
      await fs.writeFile(path.join(bundle, name), name);
    }

    await renameMacosUpdaterFiles(dir, 'x86_64');

    for (const [original, renamed] of [
      ['Chimera.app.tar.gz', 'Chimera.x86_64.app.tar.gz'],
      ['Chimera.app.tar.gz.sig', 'Chimera.x86_64.app.tar.gz.sig'],
    ]) {
      assert.equal(
        await fs.readFile(path.join(bundle, renamed), 'utf8'),
        original,
      );
      await assert.rejects(fs.stat(path.join(bundle, original)), {
        code: 'ENOENT',
      });
    }
    for (const name of ['Chimera_0.15.3.dmg', 'unrelated.tar.gz']) {
      assert.equal(await fs.readFile(path.join(bundle, name), 'utf8'), name);
    }
  } finally {
    await fs.rm(dir, { recursive: true });
  }
});
