import assert from 'node:assert/strict';
import * as fs from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { performChunkedUpload } from './file-server.ts';

// A completed upload can take less than one clock tick. Progress formatting
// must preserve the server acknowledgement instead of provoking a retry.
test('a final chunk acknowledged in the same millisecond completes once', async () => {
  const dir = await fs.mkdtemp(join(tmpdir(), 'chimera-archive-'));
  const filePath = join(dir, 'archive');
  const now = Date.now;
  try {
    await fs.writeFile(filePath, 'test');
    Date.now = () => 1234;
    const calls: [string, number, number, number][] = [];
    const uploaded = await performChunkedUpload({
      filePath,
      fileSize: 4,
      uploadId: 'fixture',
      chunkSize: 4,
      label: 'fixture',
      uploadChunkFn: async (bytes, start, end, total) => {
        calls.push([new TextDecoder().decode(bytes), start, end, total]);
        return { done: true, file: { id: 'accepted' } };
      },
    });
    assert.deepEqual(uploaded, { done: true, file: { id: 'accepted' } });
    assert.deepEqual(calls, [['test', 0, 3, 4]]);
  } finally {
    Date.now = now;
    await fs.rm(dir, { recursive: true });
  }
});
