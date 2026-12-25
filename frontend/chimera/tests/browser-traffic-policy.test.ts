import assert from 'node:assert/strict';
import { test } from 'vitest';
import { connectionScopes } from '../src/browser/traffic-policy';
import {
  toQuery,
  toTopologyRequest,
  trafficSearchSchema,
} from '../src/pages/(main)/main/topology/_modules/search';

const permits =
  (...names: string[]) =>
  (name: string) =>
    names.includes(name);
test('detail stream needs both traffic permission and snapshot capability', () => {
  assert.deepEqual(
    connectionScopes(permits('get_clash_ws_snapshot'), false),
    [],
  );
  assert.deepEqual(connectionScopes(permits(), true), []);
  assert.deepEqual(connectionScopes(permits('get_clash_ws_snapshot'), true), [
    'active',
  ]);
});
test('closed-only and complete grants mount only allowed viewer scopes', () => {
  assert.deepEqual(
    connectionScopes(permits('query_traffic_closed_connections'), true),
    ['closed'],
  );
  assert.deepEqual(
    connectionScopes(
      permits('get_clash_ws_snapshot', 'query_traffic_closed_connections'),
      true,
    ),
    ['all', 'active', 'closed'],
  );
});
test('same topology model keeps range, scope, filters and bounded layers', () => {
  const selection = trafficSearchSchema.parse({
    range: 'last7_days',
    scope: 'closed',
    filters: [{ d: 'rule', v: 'MATCH' }],
    metric: 'connections',
    view: 'flow',
    layers: 'process',
    limit: 7,
  });
  assert.deepEqual(toQuery(selection), {
    range: 'last7_days',
    scope: 'closed',
    filters: [{ dimension: 'rule', value: 'MATCH' }],
  });
  assert.deepEqual(toTopologyRequest(selection), {
    layers: ['process', 'target', 'exit'],
    limit_per_layer: 7,
  });
  assert.equal(toTopologyRequest({ ...selection, view: 'overview' }), null);
});
