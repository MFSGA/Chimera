import assert from 'node:assert/strict';
import { test } from 'vitest';
import type { LogRowSummary } from '../src/ipc/bindings';
import { createRpcClient } from '../src/ipc/rpc-transport/client';
import type { RpcTransport } from '../src/ipc/rpc-transport/transport';
import { mergeRpcFileRows } from '../src/ipc/use-rpc-file-logs';

function fake() {
  const calls: Array<[string, Record<string, unknown> | undefined]> = [];
  const transport: RpcTransport = {
    commands: {
      invoke: async <T>(method: string, params?: Record<string, unknown>) => {
        calls.push([method, params]);
        if (method === 'open_log_session') {
          return { id: 'lease-' + calls.length, lease_ms: 45000 } as T;
        }
        return null as T;
      },
    },
    events: {
      listen: async () => () => {},
      once: async () => () => {},
      emit: async () => {},
      listenResync: () => () => {},
      dispose: () => {},
    },
    icons: { url: () => '' },
  };
  return { rpc: createRpcClient(transport), calls };
}
test('file-log shared commands use exact owner-scoped argument envelopes', async () => {
  const { rpc, calls } = fake();
  await rpc.listLogFiles('app');
  const session = await rpc.openLogSession('app', {
    request_id: 'test-1',
    file: null,
  });
  const request = {
    session: session.id,
    filter: { levels: ['warn' as const], from_ms: null, to_ms: null },
    direction: 'latest' as const,
    cursor: null,
    limit: 25,
  };
  await rpc.queryLogsSummary('app', request);
  await rpc.queryLogs('app', {
    ...request,
    filter: { ...request.filter, target: 'secret', text: 'private' },
  });
  await rpc.closeLogSession('app', session.id);
  assert.deepEqual(calls, [
    ['list_log_files', { source: 'app' }],
    [
      'open_log_session',
      { source: 'app', request: { request_id: 'test-1', file: null } },
    ],
    ['query_logs_summary', { source: 'app', request }],
    [
      'query_logs',
      {
        source: 'app',
        request: {
          ...request,
          filter: { ...request.filter, target: 'secret', text: 'private' },
        },
      },
    ],
    ['close_log_session', { source: 'app', session: session.id }],
  ]);
  await rpc.clearTrackedLogSessions();
  assert.equal(calls.length, 5);
});
test('drain releases every owned session at most once, including mixed sources', async () => {
  const { rpc, calls } = fake();
  const a = await rpc.openLogSession('app', { request_id: 'a', file: null });
  const b = await rpc.openLogSession('service', {
    request_id: 'b',
    file: null,
  });
  await rpc.closeLogSession('app', a.id);
  await rpc.clearTrackedLogSessions();
  await rpc.clearTrackedLogSessions();
  assert.deepEqual(
    calls.filter(([name]) => name === 'close_log_session'),
    [
      ['close_log_session', { source: 'app', session: a.id }],
      ['close_log_session', { source: 'service', session: b.id }],
    ],
  );
});
test('public rows remain bounded and deduplicated by stable ID', () => {
  const row = (id: string): LogRowSummary => ({
    id,
    timestamp: '1234',
    level: 'info',
    has_target: true,
    unparsed: false,
    truncated: false,
  });
  assert.deepEqual(
    mergeRpcFileRows(
      [row('g:2')],
      [row('g:1'), row('g:2'), row('g:3')],
      true,
    ).map((x) => x.id),
    ['g:1', 'g:2', 'g:3'],
  );
  assert.deepEqual(
    mergeRpcFileRows([row('g:2')], [], false).map((x) => x.id),
    ['g:2'],
  );
  assert.equal(
    mergeRpcFileRows(
      [],
      Array.from({ length: 2100 }, (_, i) => row('g:' + i)),
      false,
    ).length,
    2000,
  );
});

test('raw row memory budget is bounded independently of entry count', () => {
  const row = (id: string) => ({
    id,
    timestamp: null,
    level: 'warn' as const,
    target: 't',
    message: 'm'.repeat(600_000),
    raw: 'r'.repeat(600_000),
    unparsed: false,
    truncated: false,
  });
  const merged = mergeRpcFileRows(
    [],
    Array.from({ length: 12 }, (_, i) => row('g:' + i)),
    false,
  );
  assert.ok(merged.length >= 1 && merged.length < 12);
  assert.equal(merged.at(-1)?.id, 'g:11');
});
