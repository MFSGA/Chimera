import { createReadStream, createWriteStream } from 'node:fs';
import { open } from 'node:fs/promises';
import * as path from 'node:path';
import { pipeline } from 'node:stream/promises';
import { createGunzip } from 'node:zlib';
import AdmZip from 'adm-zip';
import { runCommand } from '../shared/command.ts';
import type { DownloadProgress, DownloadResult } from './types.ts';

export type DebugLog = (message: string) => void;

export async function downloadFile(
  url: string,
  filePath: string,
  onProgress?: (progress: DownloadProgress) => void,
  debugLog: DebugLog = () => {},
): Promise<DownloadResult> {
  debugLog(`downloading "${url.split('/').at(-1)}"`);

  const request: RequestInit = {
    method: 'GET',
    headers: {
      'Content-Type': 'application/octet-stream',
      'User-Agent':
        'Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:131.0) Gecko/20100101 Firefox/131.0',
    },
  };
  let response = await fetch(url, request);

  // GitHub Release redirects are signed and may be cached past their expiry.
  // Retry the original public release URL, never modify the signed CDN URL.
  if (response.status === 618) {
    const origin = new URL(url);
    if (
      origin.origin === 'https://github.com' &&
      !origin.username &&
      !origin.password &&
      /^\/[^/]+\/[^/]+\/releases\/download\//.test(origin.pathname)
    ) {
      await response.body?.cancel();
      origin.searchParams.set('_chimera_refresh', crypto.randomUUID());
      debugLog('refreshing expired GitHub Release redirect');
      response = await fetch(origin.toString(), {
        ...request,
        cache: 'no-store',
      });
    }
  }

  if (!response.ok) {
    await response.body?.cancel();
    throw new Error(
      `download failed: ${response.statusText} (${response.status})`,
    );
  }

  const totalHeader = response.headers.get('content-length');
  const total = totalHeader ? Number.parseInt(totalHeader, 10) : undefined;
  const startedAt = performance.now();
  let downloaded = 0;

  const file = await open(filePath, 'w');

  try {
    if (!response.body) throw new Error('download failed: empty response body');

    const reader = response.body.getReader();
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;

      // A FileHandle write may be short; consume the entire streamed chunk.
      let offset = 0;
      while (offset < value.byteLength) {
        const { bytesWritten } = await file.write(
          value,
          offset,
          value.byteLength - offset,
        );
        if (!bytesWritten) throw new Error('download failed: short file write');
        offset += bytesWritten;
      }
      downloaded += value.byteLength;
      const elapsedSeconds = Math.max(
        (performance.now() - startedAt) / 1000,
        0.001,
      );
      onProgress?.({
        downloaded,
        total,
        speed: downloaded / elapsedSeconds,
      });
    }
  } finally {
    await file.close();
  }

  const elapsedSeconds = Math.max(
    (performance.now() - startedAt) / 1000,
    0.001,
  );
  return { size: downloaded, speed: downloaded / elapsedSeconds };
}

export async function extractZip(
  zipPath: string,
  destDir: string,
  name: string,
  debugLog: DebugLog = () => {},
): Promise<string> {
  const zip = new AdmZip(zipPath);
  const baseName = name
    .split('-')
    .filter((o: string) => o !== 'alpha')
    .join('-');
  let entryName: string | undefined;

  for (const entry of zip.getEntries()) {
    debugLog(`"${name}" entry name ${entry.entryName}`);
    if (
      (entry.entryName.includes(name) && entry.entryName.endsWith('.exe')) ||
      (entry.entryName.includes(baseName) && entry.entryName.endsWith('.exe'))
    ) {
      entryName = entry.entryName;
    }
  }

  zip.extractAllTo(destDir, true);
  if (!entryName) throw new Error('cannot find exe file in zip');
  return path.join(destDir, entryName);
}

export async function extractTarGz(
  tarPath: string,
  destDir: string,
): Promise<void> {
  const { code, stderr } = await runCommand('tar', {
    args: ['-xzf', tarPath, '-C', destDir],
    stdout: 'piped',
    stderr: 'piped',
  });
  if (code !== 0) {
    throw new Error(`tar extraction failed: ${stderr.toString('utf8')}`);
  }
}

export async function gunzipFile(
  inputPath: string,
  outputPath: string,
): Promise<void> {
  await pipeline(
    createReadStream(inputPath),
    createGunzip(),
    createWriteStream(outputPath),
  );
}
