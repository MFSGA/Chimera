import assert from 'node:assert/strict';
import { test } from 'vitest';
import type {
  ReportRequest,
  TrafficQuery,
  TrafficReport,
} from '../src/ipc/bindings';
import { createQueryBindings } from '../src/ipc/rpc-query-bindings';
import { createRpcClient } from '../src/ipc/rpc-transport/client';
import { RpcFailure } from '../src/ipc/rpc-transport/rpc-failure';
import type { RpcTransport } from '../src/ipc/rpc-transport/transport';
import { trafficReportQueryOptions } from '../src/ipc/use-traffic';

function recording() {
  const calls: Array<[string, Record<string, unknown> | undefined]> = [];
  const transport: RpcTransport = {
    commands: {
      async invoke<T>(method: string, params?: Record<string, unknown>) {
        calls.push([method, params]);
        return {} as T;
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
  return { rpc: createRpcClient(transport), calls, transport };
}
const query: TrafficQuery = { range: 'all', scope: 'closed', filters: [] };
const request: ReportRequest = {
  query,
  metric: 'connections',
  rankings: [],
  ranking_limit: 1,
  topology: null,
};

test('shared business client uses exact registered traffic wire parameters', async () => {
  const { rpc, calls } = recording();
  await rpc.queryTrafficReport(request);
  await rpc.queryTrafficUsage(query, 'target', 'bytes', null, 50);
  await rpc.queryTrafficUsageByKeys(query, 'target', ['example.test']);
  await rpc.queryTrafficClosedConnections('all', [], null, 100);
  await rpc.queryTrafficActiveConnectionIds([]);
  assert.deepEqual(calls, [
    ['query_traffic_report', { request }],
    [
      'query_traffic_usage',
      { query, group_by: 'target', metric: 'bytes', after: null, limit: 50 },
    ],
    [
      'query_traffic_usage_by_keys',
      { query, group_by: 'target', keys: ['example.test'] },
    ],
    [
      'query_traffic_closed_connections',
      { range: 'all', filters: [], before: null, limit: 100 },
    ],
    ['query_traffic_active_connection_ids', { filters: [] }],
  ]);
});

test('traffic report hook options retain existing cache identity and paused behavior', async () => {
  const { rpc, calls } = recording();
  const options = trafficReportQueryOptions(
    request,
    { refetchInterval: false },
    rpc,
  );
  assert.deepEqual(options.queryKey, ['traffic-report', request]);
  assert.equal(options.refetchOnWindowFocus, false);
  assert.equal(options.retry, false);
  await options.queryFn();
  assert.deepEqual(calls, [['query_traffic_report', { request }]]);
});

test('stream snapshot and history actions use shared owner and no automatic retries', async () => {
  const { rpc, calls } = recording();
  const { queries, mutations } = createQueryBindings(rpc);
  await rpc.getClashWsSnapshot();
  const clear = mutations.clearClashWsHistory();
  assert.equal(clear.retry, false);
  await clear.mutationFn!('traffic', {} as never);
  await mutations.setClashWsRecording().mutationFn!(
    { kind: 'memory', enabled: false },
    {} as never,
  );
  await mutations.clashApiDeleteConnections().mutationFn!(null, {} as never);
  assert.deepEqual(queries.getClashWsSnapshot().queryKey, [
    'rpc',
    'getClashWsSnapshot',
  ]);
  assert.deepEqual(calls, [
    ['get_clash_ws_snapshot', undefined],
    ['clear_clash_ws_history', { kind: 'traffic' }],
    ['set_clash_ws_recording', { kind: 'memory', enabled: false }],
    ['clash_api_delete_connections', { id: null }],
  ]);
});

test('public summary queries do not fall back to private desktop diagnostics', async () => {
  const { rpc, calls } = recording();
  await rpc.getConfigurationStatusSummary();
  await rpc.getCoreStatusSummary();
  await rpc.getCoreLogStatusSummary();
  assert.deepEqual(calls, [
    ['get_configuration_status_summary', undefined],
    ['get_core_status_summary', undefined],
    ['get_core_log_status_summary', undefined],
  ]);
});

test('RPC permission denial propagates without native fallback', async () => {
  const { transport } = recording();
  let attempts = 0;
  transport.commands.invoke = async () => {
    attempts++;
    throw new RpcFailure('query_traffic_report', {
      kind: 'forbidden',
      message: 'denied',
    });
  };
  const options = trafficReportQueryOptions(
    request,
    undefined,
    createRpcClient(transport),
  );
  await assert.rejects(
    options.queryFn(),
    (error: unknown) =>
      error instanceof RpcFailure && error.envelope.kind === 'forbidden',
  );
  assert.equal(attempts, 1);
});

test('shared settings and proxy commands retain restricted DTO names and wire arguments', async () => {
  const { rpc, calls } = recording();
  const { mutations } = createQueryBindings(rpc);
  await rpc.getAppSettings();
  await rpc.getClashSettings();
  await rpc.clashApiGetSettings();
  await rpc.getProxies();
  await mutations.selectProxy().mutationFn!(
    { group: 'group', name: 'node' },
    {} as never,
  );
  await mutations.setProxyMode().mutationFn!('rule', {} as never);
  await mutations.patchAppPreferences().mutationFn!(
    { theme_mode: 'dark' },
    {} as never,
  );
  await mutations.patchClashSettings().mutationFn!(
    { expand_include_all: true },
    {} as never,
  );
  assert.deepEqual(calls, [
    ['get_app_settings', undefined],
    ['get_clash_settings', undefined],
    ['clash_api_get_settings', undefined],
    ['get_proxies', undefined],
    ['select_proxy', { group: 'group', name: 'node' }],
    ['set_proxy_mode', { mode: 'rule' }],
    ['patch_app_config', { patch: { theme_mode: 'dark' } }],
    ['patch_clash_config', { patch: { expand_include_all: true } }],
  ]);
  assert.equal(mutations.selectProxy().retry, false);
  assert.equal(mutations.patchAppPreferences().retry, false);
});

test('rule and provider bindings use existing shared commands without adding native update fallbacks', async () => {
  const { rpc, calls } = recording();
  const { queries, mutations } = createQueryBindings(rpc);
  await rpc.clashApiGetRules();
  await rpc.clashApiGetProvidersProxies();
  await rpc.clashApiGetProvidersRules();
  const query = { name: 'Rules', offset: 5, limit: 10, search: 'example' };
  const content = queries.clashApiGetRuleProviderContent(query);
  await content.queryFn!({} as never);
  assert.deepEqual(content.queryKey, [
    'rpc',
    'clashApiGetRuleProviderContent',
    query,
  ]);
  const check = mutations.clashApiHealthcheckProxyProvider();
  await check.mutationFn!('Provider', {} as never);
  assert.equal(check.retry, false);
  assert.deepEqual(queries.clashApiGetRules().queryKey, [
    'rpc',
    'clashApiGetRules',
  ]);
  assert.deepEqual(calls, [
    ['clash_api_get_rules', undefined],
    ['clash_api_get_providers_proxies', undefined],
    ['clash_api_get_providers_rules', undefined],
    ['clash_api_get_rule_provider_content', { query }],
    ['clash_api_healthcheck_proxy_provider', { name: 'Provider' }],
  ]);
});

test('profile listing and actions use shared wire contracts without native fallback or implicit retry', async () => {
  const { rpc, calls } = recording();
  const { queries, mutations } = createQueryBindings(rpc);
  await rpc.getProfilesListing();
  await mutations.activateProfile().mutationFn!('uid', {} as never);
  await mutations.updateProfile().mutationFn!('uid', {} as never);
  await rpc.importProfile('https://example.test/sub');
  await rpc.patchProfileMetadata('uid', { name: 'Name' });
  await rpc.saveProfileFile('uid', 'rules: []');
  const read = queries.readProfileFile('uid');
  assert.equal(read.gcTime, 0);
  assert.equal(read.retry, false);
  await read.queryFn!({} as never);
  assert.equal(mutations.importProfile().retry, false);
  assert.equal(mutations.saveProfileFile().gcTime, 0);
  assert.deepEqual(calls, [
    ['get_profiles_listing', undefined],
    ['activate_profile', { uid: 'uid' }],
    ['update_profile', { uid: 'uid', option: null }],
    [
      'import_profile',
      {
        url: 'https://example.test/sub',
        name: null,
        option: null,
        transform: null,
        folder: null,
      },
    ],
    ['patch_profile_metadata', { uid: 'uid', patch: { name: 'Name' } }],
    ['save_profile_file', { uid: 'uid', file_data: 'rules: []' }],
    ['read_profile_file', { uid: 'uid' }],
  ]);
});

test('detailed and public log queries are distinct; DNS tools use registered wire names', async () => {
  const { rpc, calls } = recording();
  const cursor = { generation: 'test', sequence: 3 };
  const summary = {
    direction: 'before' as const,
    cursor,
    level: 'warn' as const,
    limit: 100,
  };
  const detailed = { ...summary, keyword: 'example' };
  await rpc.getCoreLogStatusSummary();
  await rpc.queryCoreLogsSummary(summary);
  await rpc.getCoreLogStatus();
  await rpc.queryCoreLogs(detailed);
  await rpc.getCoreLog(cursor);
  await rpc.clearCoreLogs();
  await rpc.clashApiQueryDns('example.test', 'AAAA');
  await rpc.clashApiFlushDnsCache();
  assert.deepEqual(calls, [
    ['get_core_log_status_summary', undefined],
    ['query_core_logs_summary', { query: summary }],
    ['get_core_log_status', undefined],
    ['query_core_logs', { query: detailed }],
    ['get_core_log', { cursor }],
    ['clear_core_logs', undefined],
    ['clash_api_query_dns', { name: 'example.test', recordType: 'AAAA' }],
    ['clash_api_flush_dns_cache', undefined],
  ]);
});
