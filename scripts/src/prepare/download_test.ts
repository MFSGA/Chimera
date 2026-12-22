import assert from 'node:assert/strict';
import { readFile, stat } from 'node:fs/promises';
import * as path from 'node:path';
import { test } from 'node:test';
import { downloadFile } from './download.ts';
import { withTempFetch } from './test_utils.ts';

test(
  'downloadFile writes streamed chunks and reports bounded progress',
  { timeout: 5_000 },
  async () =>
    withTempFetch(async (root) => {
      const filePath = path.join(root, 'asset.bin');
      globalThis.fetch = (() =>
        Promise.resolve(
          new Response(
            new ReadableStream<Uint8Array>({
              start(controller) {
                controller.enqueue(new Uint8Array([1, 2]));
                controller.enqueue(new Uint8Array([3, 4, 5]));
                controller.close();
              },
            }),
            { headers: { 'content-length': '5' } },
          ),
        )) as typeof fetch;

      const progress: Array<{ downloaded: number; total?: number }> = [];
      const result = await downloadFile(
        'https://example.test/asset.bin',
        filePath,
        (value) => {
          progress.push({ downloaded: value.downloaded, total: value.total });
        },
      );
      assert.deepEqual(await readFile(filePath), Buffer.from([1, 2, 3, 4, 5]));
      assert.equal(result.size, 5);
      assert.deepEqual(progress, [
        { downloaded: 2, total: 5 },
        { downloaded: 5, total: 5 },
      ]);
    }),
);

test(
  'downloadFile rejects unsuccessful HTTP responses',
  { timeout: 5_000 },
  async () =>
    withTempFetch(async (root) => {
      const filePath = path.join(root, 'missing.bin');
      globalThis.fetch = (() =>
        Promise.resolve(
          new Response('missing', { status: 404 }),
        )) as typeof fetch;

      await assert.rejects(
        () => downloadFile('https://example.test/missing.bin', filePath),
        /download failed/,
      );
      assert.equal(await stat(filePath).catch(() => undefined), undefined);
    }),
);

function expiredReleaseResponse() {
  const response = new Response('expired', {
    status: 403,
    statusText: 'jwt:expired',
  });
  Object.defineProperty(response, 'status', { value: 618 });
  return response;
}

test('expired GitHub asset redirects are refreshed at the original release URL', async () =>
  withTempFetch(async (root) => {
    const original =
      'https://github.com/MetaCubeX/meta-rules-dat/releases/download/latest/geosite.dat';
    const output = path.join(root, 'geosite.dat');
    const calls: Array<{ url: string; cache?: RequestCache }> = [];
    globalThis.fetch = (async (input, init) => {
      calls.push({ url: String(input), cache: init?.cache });
      return calls.length === 1
        ? expiredReleaseResponse()
        : new Response('fresh asset');
    }) as typeof fetch;
    await downloadFile(original, output);
    assert.equal(calls.length, 2);
    assert.equal(calls[0].url, original);
    const retry = new URL(calls[1].url);
    assert.equal(retry.origin + retry.pathname, original);
    assert.ok(retry.searchParams.get('_chimera_refresh'));
    assert.equal(calls[1].cache, 'no-store');
    assert.equal(await readFile(output, 'utf8'), 'fresh asset');
  }));

test('expired non-release URLs are not rewritten and repeated expiry fails closed', async () =>
  withTempFetch(async (root) => {
    for (const [url, expectedCalls] of [
      ['https://release-assets.githubusercontent.com/signed?jwt=example', 1],
      ['https://github.com/example/repo/releases/download/v1/asset', 2],
    ] as const) {
      let calls = 0;
      globalThis.fetch = (async () => {
        calls++;
        return expiredReleaseResponse();
      }) as typeof fetch;
      const output = path.join(root, 'missing.bin');
      await assert.rejects(downloadFile(url, output), /618/);
      assert.equal(calls, expectedCalls);
      assert.equal(await stat(output).catch(() => undefined), undefined);
    }
  }));
