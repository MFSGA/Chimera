// Test contracts and source mapping: docs/testing/contracts/browser-webui-smoke.md
import { expect, type Page } from 'playwright/test';
import { test, type Bridge, type Open } from './webui-fixture';

const signOut = (page: Page) => page.getByRole('button', { name: 'Sign out' });

async function settings(page: Page) {
  await expect(page).toHaveURL(/\/main\/settings$/);
  await expect(
    page.getByRole('heading', { name: 'Chimera Settings', exact: true }),
  ).toBeVisible();
  await expect(page.getByText('mihomo', { exact: true })).toBeVisible();
  await expect(signOut(page)).toBeEnabled();
  const graph = page.getByRole('checkbox', { name: 'Traffic graph' });
  await expect(graph).toBeVisible();
  await expect(graph).toBeChecked();
  return graph;
}

async function login(page: Page, bridge: Bridge) {
  await expect(page).toHaveURL(/\/login$/);
  await expect(
    page.getByRole('heading', { name: 'Test login page' }),
  ).toBeVisible();
  await expect.poll(bridge.streamCount).toBe(0);
}

for (const [name, path] of [
  ['settings', '/main/settings'],
  ['home', '/'],
  ['main-home', '/main'],
]) {
  test(
    name + ' opens the permitted read-only settings page',
    async ({ page, open }) => {
      const bridge = await open('viewer', path);
      await expect(await settings(page)).toBeDisabled();
      expect(bridge.byMethod('get_app_settings').length).toBeGreaterThan(0);
    },
  );
}

test('no-pages shows an empty session without fetching data', async ({
  page,
  open,
}) => {
  const bridge = await open('none', '/');
  await expect(
    page.getByText('No pages are available for this session.'),
  ).toBeVisible();
  expect(bridge.calls.map((call) => call.method)).toEqual(['rpc_describe']);
});

test('direct-denied blocks a deep link before fetching data', async ({
  page,
  open,
}) => {
  const bridge = await open('viewer', '/main/proxies');
  await expect(
    page.getByText('This page is unavailable for this session.'),
  ).toBeVisible();
  expect(bridge.calls.map((call) => call.method)).toEqual(['rpc_describe']);
});

for (const [name, session] of [
  ['write', 'writer'],
  ['write-rejected', 'rejected'],
] as const) {
  test(
    name + ' refreshes the authoritative value after a single click',
    async ({ page, open }) => {
      const bridge = await open(session, '/main/settings');
      const graph = await settings(page);
      await graph.click();
      const rejected = session === 'rejected';
      const feedback = page.getByText(
        'The operation could not be confirmed. Refresh before retrying.',
      );
      await expect
        .poll(() => bridge.byMethod('patch_app_config'))
        .toEqual([
          {
            method: 'patch_app_config',
            params: { patch: { traffic_graph: false } },
            status: rejected ? 403 : 200,
          },
        ]);
      const write = bridge.calls.findIndex(
        (c) => c.method === 'patch_app_config',
      );
      await expect
        .poll(() => bridge.calls.slice(write + 1))
        .toContainEqual({
          method: 'get_app_settings',
          params: {},
          status: 200,
        });
      await expect(graph).toBeEnabled();
      await expect(graph).toBeChecked({ checked: rejected });
      await expect(feedback).toBeVisible({ visible: rejected });
      // Reload only after the mounted page has converged.
      const beforeReload = bridge.calls.length;
      await page.reload();
      await expect(graph).toBeChecked({ checked: rejected });
      await expect(graph).toBeEnabled();
      expect(bridge.calls.slice(beforeReload)).toContainEqual({
        method: 'get_app_settings',
        params: {},
        status: 200,
      });
      expect(bridge.byMethod('patch_app_config')).toHaveLength(1);
    },
  );
}

test('logout ends the session exactly once and goes to login', async ({
  page,
  open,
}) => {
  const bridge = await open('viewer', '/main/settings');
  await settings(page);
  await signOut(page).click();
  await login(page, bridge);
  expect(bridge.byMethod('logout')).toHaveLength(1);
  expect(bridge.calls.at(-1)?.method).toBe('logout');
});

test('unauthorized stops at the first failed session description', async ({
  page,
  open,
}) => {
  const bridge = await open('unauthorized', '/main/settings');
  await login(page, bridge);
  expect(bridge.calls).toEqual([
    { method: 'rpc_describe', params: {}, status: 401 },
  ]);
});

test('revoked revalidates settings on a server event and returns to login', async ({
  page,
  open,
}) => {
  const bridge = await open('viewer', '/main/settings');
  await settings(page);
  await expect.poll(bridge.streamCount).toBe(1);
  const before = bridge.calls.length;
  bridge.revoke();
  bridge.notify();
  await login(page, bridge);
  expect(bridge.calls.slice(before)).toEqual([
    { method: 'get_app_settings', params: {}, status: 401 },
  ]);
});

test('logs-summary renders the core record using only public fields', async ({
  page,
  open,
}) => {
  const bridge = await open('core-summary', '/main/logs');
  const record = page
    .getByRole('main')
    .getByRole('listitem')
    .filter({ hasText: /warn/i });
  await expect(record).toBeVisible();
  expect(bridge.byMethod('query_core_logs_summary').length).toBeGreaterThan(0);
});

test('profiles-viewer displays the safe listing without reading the profile', async ({
  page,
  open,
}) => {
  const bridge = await open('profiles', '/main/profiles');
  await expect(
    page.getByRole('heading', { name: 'Safe profile', level: 3 }),
  ).toBeVisible();
  expect(bridge.byMethod('get_profiles_listing').length).toBeGreaterThan(0);
});

async function summaryRow(
  page: Page,
  bridge: Bridge,
  source: 'app' | 'service',
) {
  const list = page.locator(
    `[data-slot="browser-${source}-logs"] [data-slot="browser-file-log-list"]`,
  );
  await expect(list.getByText('Target available')).toBeVisible();
  await expect(
    list.getByText(source === 'app' ? /^warn$/i : /^info$/i),
  ).toBeVisible();
  await expect(page.locator('body')).not.toContainText(
    /PRIVATE_(LOG|RAW)_SENTINEL|private-target/,
  );
  expect(bridge.byMethod('query_logs_summary')).toContainEqual({
    method: 'query_logs_summary',
    status: 200,
    params: {
      source,
      request: {
        session: 'lease-' + source,
        filter: { levels: [], from_ms: null, to_ms: null },
        direction: 'latest',
        cursor: null,
        limit: 200,
      },
    },
  });
}

async function openFile(page: Page, open: Open) {
  const bridge = await open('file-summary', '/main/logs');
  await summaryRow(page, bridge, 'app');
  return bridge;
}

function expectAppClose(bridge: Bridge, status: 200 | 401) {
  expect(bridge.byMethod('close_log_session')).toEqual([
    {
      method: 'close_log_session',
      params: { source: 'app', session: 'lease-app' },
      status,
    },
  ]);
}

test('file-summary renders a public app log without raw queries', async ({
  page,
  open,
}) => {
  const bridge = await openFile(page, open);
  expect(bridge.byMethod('query_logs')).toHaveLength(0);
});

test('file-raw prefers the permitted raw file over the public summary', async ({
  page,
  open,
}) => {
  const bridge = await open('file-raw', '/main/logs');
  await expect(
    page.getByText('PRIVATE_LOG_SENTINEL', { exact: true }),
  ).toBeVisible();
  expect(bridge.byMethod('query_logs_summary')).toHaveLength(0);
  expect(bridge.byMethod('query_logs')).toContainEqual({
    method: 'query_logs',
    status: 200,
    params: {
      source: 'app',
      request: {
        session: 'lease-app',
        filter: {
          levels: [],
          from_ms: null,
          to_ms: null,
          text: null,
          target: null,
        },
        direction: 'latest',
        cursor: null,
        limit: 200,
      },
    },
  });
});

test('file-service switches to service rows and releases the app lease', async ({
  page,
  open,
}) => {
  const bridge = await openFile(page, open);
  await page
    .getByRole('navigation', { name: 'Log source' })
    .getByRole('button', { name: 'Service' })
    .click();
  await summaryRow(page, bridge, 'service');
  await expect(page.locator('[data-slot="browser-app-logs"]')).toHaveCount(0);
  expectAppClose(bridge, 200);
});

test('file-logout closes the owned lease before ending the session', async ({
  page,
  open,
}) => {
  const bridge = await openFile(page, open);
  await signOut(page).click();
  await login(page, bridge);
  expectAppClose(bridge, 200);
  expect(bridge.calls.slice(-2).map((c) => c.method)).toEqual([
    'close_log_session',
    'logout',
  ]);
});

test('file-revoked attempts lease cleanup even when the server rejects it', async ({
  page,
  open,
}) => {
  const bridge = await openFile(page, open);
  const before = bridge.calls.length;
  bridge.revoke();
  await login(page, bridge);
  expect(bridge.calls.slice(before).map((c) => [c.method, c.status])).toEqual([
    ['query_logs_summary', 401],
    ['close_log_session', 401],
  ]);
  expectAppClose(bridge, 401);
});

// Contract: docs/testing/contracts/rule-provider-content.md
for (const session of ['providers-summary', 'providers-content'] as const) {
  test(
    session + ' reads only the permitted data when opening a rule set',
    async ({ page, open }) => {
      const bridge = await open(session, '/main/providers');
      const contents = () =>
        bridge.byMethod('clash_api_get_rule_provider_content');
      const toggle = page.getByRole('button', {
        name: 'Rule set contents · sample-rule-set',
      });
      await expect(
        page.getByText('sample-rule-set', { exact: true }),
      ).toBeVisible();
      expect(
        bridge.byMethod('clash_api_get_providers_rules').length,
      ).toBeGreaterThan(0);
      expect(contents()).toHaveLength(0);
      if (session === 'providers-summary') {
        await expect(toggle).toHaveCount(0);
        await expect(page.getByRole('searchbox')).toHaveCount(0);
        expect(contents()).toHaveLength(0);
        return;
      }

      await toggle.click();
      const domain = page.getByText('sample.example.invalid', { exact: true });
      const cidr = page.getByText('198.51.100.0/24', { exact: true });
      await expect(domain).toBeVisible();
      await expect(cidr).toBeVisible();
      await expect(
        page.getByRole('button', { name: 'Update', exact: true }),
      ).toHaveCount(0);
      expect(contents()).toHaveLength(1);
      const search = page.getByRole('searchbox', { name: 'Search rules...' });
      await search.fill('198.51.100');
      await expect(domain).toHaveCount(0);
      await expect(cidr).toBeVisible();
      await expect(page.getByText('no-resolve', { exact: true })).toBeVisible();
      expect(contents()).toHaveLength(2);
      await toggle.click();
      await expect(search).toHaveCount(0);
      await expect(cidr).toHaveCount(0);
      expect(contents()).toHaveLength(2);
    },
  );
}
