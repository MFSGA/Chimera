import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import * as fs from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import {
  parseSha256Checksum,
  verifyAndInstallSidecar,
} from './sidecar-integrity.ts';

function digest(content: string): string {
  return createHash('sha256').update(content).digest('hex');
}

test('parses GNU and PowerShell SHA-256 checksum assets', () => {
  const hash = digest('service archive');

  assert.equal(parseSha256Checksum(`${hash}  chimera-service.tar.gz\n`), hash);
  assert.equal(
    parseSha256Checksum(
      `Algorithm : SHA256\r\nHash : ${hash}\r\nPath : archive.zip\r\n`,
    ),
    hash,
  );
});

test('rejects malformed checksum assets', () => {
  assert.throws(() => parseSha256Checksum('not a SHA-256 checksum'));
});

test('checksum mismatch preserves the existing sidecar and version stamp', async () => {
  const root = await fs.mkdtemp(join(tmpdir(), 'chimera-sidecar-integrity-'));
  try {
    const archivePath = `${root}/service.tar.gz`;
    const checksumPath = `${archivePath}.sha256`;
    const targetPath = `${root}/chimera-service`;
    const versionStampPath = `${targetPath}.version`;
    await fs.writeFile(archivePath, 'downloaded archive');
    await fs.writeFile(
      checksumPath,
      `${digest('different archive')}  service.tar.gz\n`,
    );
    await fs.writeFile(targetPath, 'known-good sidecar');
    await fs.writeFile(versionStampPath, 'v1');

    let stageCalled = false;
    await assert.rejects(
      verifyAndInstallSidecar({
        archivePath,
        checksumPath,
        targetPath,
        versionStampPath,
        version: 'v2',
        stage: async (stagedPath) => {
          stageCalled = true;
          await fs.writeFile(stagedPath, 'new sidecar');
        },
      }),
      /SHA-256 mismatch/,
    );

    assert.equal(stageCalled, false);
    assert.equal(await fs.readFile(targetPath, 'utf8'), 'known-good sidecar');
    assert.equal(await fs.readFile(versionStampPath, 'utf8'), 'v1');
  } finally {
    await fs.rm(root, { recursive: true });
  }
});

test('verified sidecar is promoted before its version stamp is updated', async () => {
  const root = await fs.mkdtemp(join(tmpdir(), 'chimera-sidecar-integrity-'));
  try {
    const archivePath = `${root}/service.zip`;
    const checksumPath = `${archivePath}.sha256`;
    const targetPath = `${root}/chimera-service.exe`;
    const versionStampPath = `${targetPath}.version`;
    await fs.writeFile(archivePath, 'verified archive');
    await fs.writeFile(
      checksumPath,
      `${digest('verified archive')}  service.zip\n`,
    );
    await fs.writeFile(targetPath, 'old sidecar');
    await fs.writeFile(versionStampPath, 'v1');

    await verifyAndInstallSidecar({
      archivePath,
      checksumPath,
      targetPath,
      versionStampPath,
      version: 'v2',
      stage: (stagedPath) => fs.writeFile(stagedPath, 'new sidecar'),
    });

    assert.equal(await fs.readFile(targetPath, 'utf8'), 'new sidecar');
    assert.equal(await fs.readFile(versionStampPath, 'utf8'), 'v2');
  } finally {
    await fs.rm(root, { recursive: true });
  }
});

test('staging failure preserves the existing sidecar', async () => {
  const root = await fs.mkdtemp(join(tmpdir(), 'chimera-sidecar-integrity-'));
  try {
    const archivePath = `${root}/service.tar.gz`;
    const targetPath = `${root}/chimera-service`;
    await fs.writeFile(archivePath, 'archive');
    await fs.writeFile(targetPath, 'known-good sidecar');

    await assert.rejects(
      verifyAndInstallSidecar({
        archivePath,
        targetPath,
        stage: () => {
          throw new Error('extraction failed');
        },
      }),
      /extraction failed/,
    );

    assert.equal(await fs.readFile(targetPath, 'utf8'), 'known-good sidecar');
  } finally {
    await fs.rm(root, { recursive: true });
  }
});
