import assert from 'node:assert/strict';
import { test } from 'vitest';
import { canOpenBrowserPage, visibleBrowserPages } from '../src/browser/routes';

const permits =
  (...names: string[]) =>
  (name: string) =>
    names.includes(name);

test('browser routes fail closed for an empty grant', () => {
  assert.deepEqual(visibleBrowserPages(permits()), []);
  assert.equal(canOpenBrowserPage('/main/dashboard', permits()), false);
});
test('single-resource grants show only the associated browser page', () => {
  assert.deepEqual(
    visibleBrowserPages(permits('get_proxies')).map((page) => page.path),
    ['/main/proxies'],
  );
  assert.deepEqual(
    visibleBrowserPages(permits('query_core_logs_summary')).map(
      (page) => page.path,
    ),
    ['/main/logs'],
  );
  assert.deepEqual(
    visibleBrowserPages(permits('get_clash_ws_snapshot')).map(
      (page) => page.path,
    ),
    ['/main/dashboard', '/main/connections'],
  );
});
test('native-only routes and direct remote administration URLs stay unavailable', () => {
  const all = () => true;
  for (const path of [
    '/legacy',
    '/main/settings/chimera/remote-access',
    '/main/assistant',
  ]) {
    assert.equal(canOpenBrowserPage(path, all), false);
  }
  assert.equal(visibleBrowserPages(all).length, 9);
});

test('rules and provider pages are independently admitted', () => {
  assert.deepEqual(
    visibleBrowserPages(permits('clash_api_get_rules')).map(
      (page) => page.path,
    ),
    ['/main/rules'],
  );
  assert.deepEqual(
    visibleBrowserPages(permits('clash_api_get_providers_rules')).map(
      (page) => page.path,
    ),
    ['/main/providers'],
  );
  assert.deepEqual(
    visibleBrowserPages(permits('clash_api_healthcheck_proxy_provider')),
    [],
  );
});

test('traffic report and closed connection grants are separately admitted', () => {
  assert.deepEqual(
    visibleBrowserPages(permits('query_traffic_report')).map((p) => p.path),
    ['/main/topology'],
  );
  assert.deepEqual(
    visibleBrowserPages(permits('query_traffic_closed_connections')).map(
      (p) => p.path,
    ),
    ['/main/connections'],
  );
});

test('the HTTP status grant opens WebUI settings but never the native integrations route', () => {
  const read = permits('get_http_server_status');
  assert.deepEqual(
    visibleBrowserPages(read).map((page) => page.path),
    ['/main/settings'],
  );
  assert.equal(
    canOpenBrowserPage('/main/settings/chimera/integrations', read),
    false,
  );
});
