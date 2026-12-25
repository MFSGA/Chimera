import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import { createServer, type Server } from 'node:http';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { readAppMessageCatalog } from './app-message-catalog.js';
import { openMainRoute } from './main-window.js';
import {
  appliedValue,
  committedValue,
  createProfile,
  invoke,
  localConfigProfileRequest,
  readProfiles,
  runCleanupActions,
} from './profile-fixtures.js';

/**
 * Contract: real UI -> Native IPC -> live Mihomo HTTP provider download.
 * Each path has an isolated request counter and mutable response version.
 * A successful button click alone is not sufficient: verify a new HTTP
 * request, the Core's authoritative provider count, and the live UI count.
 *
 * See docs/testing/contracts/subscription-tasks.md.
 * provider-batch-retry (main / hermetic). With two healthy loopback sources,
 * Update All receives four nodes and an HTTP 503. The failed card must retain
 * three nodes and offer Retry. Recovery must show five nodes without fetching
 * the successful sibling again. IPC is for fixture setup, readback and teardown.
 * Check the mounted page before cleanup, without reload or native input claims.
 */
const runId = `${process.pid}-${Date.now()}`;
const profileName = `E2E Remote Providers ${runId}`;
const proxyProviderName = 'e2e-http-proxy-provider';
const retryProviderName = 'e2e-http-retry-provider';
const ruleProviderName = 'e2e-http-rule-provider';
const proxyNodeBase = 'E2E HTTP SOCKS';
const fixtureDir = path.join(
  process.env.CHIMERA_E2E_RUNTIME_DIR ?? '',
  'data',
  `remote-providers-fixture-${runId}`,
);

type NativeProxyProvider = { proxyCount: number };
type NativeRuleProvider = { ruleCount: number | null };
type NativeRuleProviderResponse = {
  providers: Record<string, NativeRuleProvider>;
};

const requestCounts = { proxies: 0, retry: 0, rules: 0 };
let proxyVersion = 1;
let retryVersion = 3;
let ruleVersion = 1;
let proxyHttpStatus = 200;
let retryHttpStatus = 200;
let server: Server | null = null;

const proxyYaml = (count: number, base = proxyNodeBase) =>
  `proxies:\n${Array.from(
    { length: count },
    (_, index) => `  - name: ${base} ${index + 1}
    type: socks5
    server: 127.0.0.1
    port: 65535
    udp: false
`,
  ).join('')}`;
const ruleYaml = (count: number) =>
  `payload:\n${Array.from(
    { length: count },
    (_, index) => `  - DOMAIN-SUFFIX,e2e-${index + 1}.invalid\n`,
  ).join('')}`;

function fixture(port: number, proxyPath: string, rulePath: string) {
  return `mixed-port: 27896
allow-lan: false
mode: rule
log-level: silent
tun:
  enable: false
proxy-providers:
  ${proxyProviderName}:
    type: http
    url: "http://127.0.0.1:${port}/${runId}/proxies.yaml"
    interval: 86400
    path: ${JSON.stringify(proxyPath)}
    health-check:
      enable: false
  ${retryProviderName}:
    type: http
    url: "http://127.0.0.1:${port}/${runId}/retry.yaml"
    interval: 86400
    path: ${JSON.stringify(path.join(fixtureDir, 'retry.yaml'))}
    health-check:
      enable: false
rule-providers:
  ${ruleProviderName}:
    type: http
    url: "http://127.0.0.1:${port}/${runId}/rules.yaml"
    interval: 86400
    behavior: classical
    format: yaml
    path: ${JSON.stringify(rulePath)}
proxy-groups:
  - name: E2E HTTP Provider Group
    type: select
    use:
      - ${proxyProviderName}
      - ${retryProviderName}
    proxies:
      - DIRECT
rules:
  - RULE-SET,${ruleProviderName},DIRECT
  - MATCH,DIRECT
`;
}

async function closeServer() {
  if (!server?.listening) return;
  await new Promise<void>((resolve, reject) =>
    server?.close((error) => (error ? reject(error) : resolve())),
  );
}

async function proxyCount(
  name = proxyProviderName,
): Promise<number | undefined> {
  const providers = await invoke<Record<string, NativeProxyProvider>>(
    'clash_api_get_providers_proxies',
  );
  return providers[name]?.proxyCount;
}

async function ruleCount(): Promise<number | null | undefined> {
  const providers = await invoke<NativeRuleProviderResponse>(
    'clash_api_get_providers_rules',
  );
  return providers.providers[ruleProviderName]?.ruleCount;
}

async function waitForRealRefresh(
  kind: keyof typeof requestCounts,
  previousCount: number,
  currentCount: () => Promise<number | null | undefined>,
  expected: number,
) {
  let lastObserved: unknown;
  try {
    await browser.waitUntil(
      async () => {
        const observedCount = await currentCount();
        lastObserved = {
          requests: requestCounts[kind],
          observedCount,
        };
        return (
          requestCounts[kind] > previousCount && observedCount === expected
        );
      },
      { timeout: 30_000, timeoutMsg: `${kind} update was not verified.` },
    );
  } catch (cause) {
    throw new Error(
      `${kind} did not fetch new content and expose count ${expected}: ${JSON.stringify(lastObserved)}`,
      { cause },
    );
  }
}

const batchSelector = (group: 'proxies' | 'rules') =>
  `[data-slot="providers-update-all-${group}"]`;
const cardSelector = (slot: string, name: string) =>
  `[data-slot="providers-${slot}"][data-provider-name="${name}"]`;

async function visibleText(selector: string) {
  const matches = await $$(selector);
  const count = await matches.length;
  assert.ok(count <= 1, `Duplicate provider control: ${selector}`);
  if (!count || !(await matches[0].isDisplayed())) return null;
  return (await matches[0].getText()).trim();
}

async function providerLabels() {
  const messages = await readAppMessageCatalog();
  return (key: string) => {
    const text = messages[key];
    assert.ok(typeof text === 'string' && text.length > 0, key);
    return text;
  };
}

async function waitForProxyDetail(count: number, failed = false) {
  const label = await providerLabels();
  const expected = label('providers_proxies_proxy_count_label').replace(
    '{count}',
    String(count),
  );
  const card = '[data-slot="providers-proxy-info-card"]';
  let lastState: unknown;
  await browser.waitUntil(
    async () => {
      const text = await visibleText(
        `${card} ${cardSelector('proxy-count', proxyProviderName)}`,
      );
      const action = await $(`${card} [data-slot="providers-detail-update"]`);
      const error = await action.getAttribute('data-error');
      const loading = await action.getAttribute('data-loading');
      lastState = { text, error, loading };
      return (
        text === expected && error === String(failed) && loading === 'false'
      );
    },
    {
      timeout: failed ? 10_000 : 15_000,
      timeoutMsg: () =>
        `Expected ${expected} with error=${failed}, observed ${JSON.stringify(lastState)}`,
    },
  );
  assert.equal(
    new URL(await browser.getUrl()).pathname,
    `/main/providers/proxies/${proxyProviderName}`,
  );
}

async function readProviderCard(name: string, countSlot: string) {
  return {
    status: await visibleText(cardSelector('update-result', name)),
    count: await visibleText(cardSelector(countSlot, name)),
    retry: await visibleText(cardSelector('item-retry', name)),
  };
}

async function waitForBatchResult(
  group: 'proxies' | 'rules',
  counts: Record<string, number>,
  failedProvider?: string,
) {
  const label = await providerLabels();
  const names = Object.keys(counts);
  const failed = failedProvider !== undefined;
  const summarySelector = `[data-slot="providers-update-summary"][data-provider-kind="${group}"]`;
  const countSlot = group === 'proxies' ? 'proxy-count' : 'rule-count';
  const count = label(
    group === 'proxies'
      ? 'providers_proxies_proxy_count_label'
      : 'providers_rules_rule_count_label',
  );
  const completed = label('activity_completed')
    .replace('{done}', String(names.length - Number(failed)))
    .replace('{total}', String(names.length));
  const partial = label('activity_partial');
  const expected = names.map((name) => ({
    status: label(
      name === failedProvider ? 'activity_failed' : 'activity_done',
    ),
    count: count.replace('{count}', String(counts[name])),
    retry: name === failedProvider ? label('activity_retry') : null,
  }));
  let lastState: unknown;
  await browser.waitUntil(
    async () => {
      const summary = await visibleText(summarySelector);
      const actual = [];
      for (const name of names) {
        actual.push(await readProviderCard(name, countSlot));
      }
      const loading = await $(batchSelector(group)).getAttribute(
        'data-loading',
      );
      lastState = { summary, names, actual, loading, requestCounts };
      return (
        loading === 'false' &&
        summary?.includes(completed) &&
        summary.includes(partial) === failed &&
        isDeepStrictEqual(actual, expected)
      );
    },
    {
      timeout: 10_000,
      timeoutMsg: () =>
        `Expected ${JSON.stringify({ expected, completed, failed })}, observed ${JSON.stringify(lastState)}`,
    },
  );
  assert.equal(
    await $(batchSelector(group)).getAttribute('data-error'),
    String(failed),
  );
  assert.equal(new URL(await browser.getUrl()).pathname, '/main/providers');
}

// Single-provider detail errors use a native dialog outside WebDriver. Only
// Linux/X11 with an actual xdotool binary has a proven dialog driver here;
// on other platforms success-path checks still run but this negative case
// is explicitly skipped until its native dialog driver is implemented.
const hasNativeDialogDriver =
  process.platform === 'linux' &&
  Boolean(process.env.DISPLAY) &&
  spawnSync('xdotool', ['--version'], { timeout: 1_500 }).status === 0;

async function acknowledgeNativeProviderErrorDialog(): Promise<void> {
  let dialogWindows: string[] = [];
  await browser.waitUntil(
    async () => {
      try {
        const output = execFileSync(
          'xdotool',
          ['search', '--onlyvisible', '--name', 'Clash Chimera.*Error'],
          { encoding: 'utf8', timeout: 1_500 },
        );
        dialogWindows = output.trim().split('\n').filter(Boolean);
        return dialogWindows.length > 0;
      } catch {
        return false;
      }
    },
    {
      timeout: 15_000,
      timeoutMsg: 'A failed provider update showed no native error dialog.',
    },
  );
  assert.equal(dialogWindows.length, 1);
  const title = execFileSync('xdotool', ['getwindowname', dialogWindows[0]], {
    encoding: 'utf8',
    timeout: 2_000,
  }).trim();
  assert.match(title, /Clash Chimera.*Error/);
  // Explicit focus is required in Xvfb without a window manager; sending a
  // key --window to an unfocused GTK dialog does not acknowledge it.
  execFileSync('xdotool', ['windowfocus', '--sync', dialogWindows[0]], {
    timeout: 2_000,
  });
  execFileSync('xdotool', ['key', '--clearmodifiers', 'Return'], {
    timeout: 2_000,
  });
}

describe('main Providers update buttons download real isolated HTTP resources', () => {
  let profileUid: string | undefined;
  let previousCurrent: string | null = null;
  let selectionMayHaveChanged = false;

  before(async () => {
    await browser.setWindowSize(1270, 700);
    await openMainRoute('/main/providers');

    assert.ok(process.env.CHIMERA_E2E_RUNTIME_DIR);
    fs.mkdirSync(fixtureDir, { recursive: true });
    server = createServer((request, response) => {
      const pathname = new URL(request.url ?? '/', 'http://127.0.0.1').pathname;
      let body: string;
      let status = 200;
      if (pathname === `/${runId}/proxies.yaml`) {
        requestCounts.proxies++;
        body = proxyYaml(proxyVersion);
        status = proxyHttpStatus;
      } else if (pathname === `/${runId}/retry.yaml`) {
        requestCounts.retry++;
        body = proxyYaml(retryVersion, 'E2E Retry SOCKS');
        status = retryHttpStatus;
      } else if (pathname === `/${runId}/rules.yaml`) {
        requestCounts.rules++;
        body = ruleYaml(ruleVersion);
      } else {
        response.writeHead(404);
        response.end('Unknown fixture URL');
        return;
      }
      response.writeHead(status, {
        'content-type': 'application/yaml',
        'cache-control': 'no-store',
        'content-length': String(Buffer.byteLength(body)),
      });
      response.end(body);
    });
    await new Promise<void>((resolve, reject) => {
      server?.once('error', reject);
      server?.listen(0, '127.0.0.1', resolve);
    });
    const address = server.address();
    assert.ok(address && typeof address !== 'string');

    const profiles = await readProfiles();
    previousCurrent = profiles.current ?? null;
    selectionMayHaveChanged = true;
    const created = await createProfile(
      localConfigProfileRequest(profileName),
      fixture(
        address.port,
        path.join(fixtureDir, 'proxies.yaml'),
        path.join(fixtureDir, 'rules.yaml'),
      ),
    );
    profileUid = created.value;
    committedValue(created, 'isolated HTTP Provider Profile creation');

    const current = await readProfiles();
    profileUid ??= current.items.find((p) => p.name === profileName)?.uid;
    assert.ok(profileUid, 'The HTTP Provider Profile was not persisted.');
    if (current.current === profileUid) {
      if (!created.commits.some((receipt) => receipt.runtime === 'applied')) {
        assert.ok(
          created.commits.every(
            (receipt) =>
              receipt.runtime === 'unchanged' ||
              receipt.runtime === 'saved_inactive',
          ),
        );
        await invoke('restart_sidecar');
      }
    } else {
      await appliedValue(
        await invoke('activate_profile', { uid: profileUid }),
        'activate isolated HTTP Provider Profile',
        profileUid,
      );
    }
    let lastState: unknown;
    try {
      await browser.waitUntil(
        async () => {
          const [status] =
            await invoke<[unknown, number, string]>('get_core_status');
          lastState = status;
          return status === 'Running';
        },
        {
          timeout: 30_000,
          timeoutMsg: 'The HTTP Provider fixture Core is not running.',
        },
      );
    } catch (cause) {
      throw new Error(
        `HTTP Provider Core did not start: ${String(lastState)}`,
        { cause },
      );
    }

    // Core must really load all resources before any UI update, which
    // prevents an unrelated Core failure from looking like a failed update.
    await browser.waitUntil(
      async () =>
        (await proxyCount()) === 1 &&
        (await proxyCount(retryProviderName)) === 3 &&
        (await ruleCount()) === 1,
      {
        timeout: 30_000,
        timeoutMsg: 'The initial HTTP Providers did not load into live Core.',
      },
    );
    assert.ok(requestCounts.proxies >= 1);
    assert.ok(requestCounts.retry >= 1);
    assert.ok(requestCounts.rules >= 1);

    await browser.refresh();
    await openMainRoute('/main/providers');
    const initial = [
      ['proxies', proxyProviderName],
      ['proxies', retryProviderName],
      ['rules', ruleProviderName],
    ];
    await browser.waitUntil(
      async () => {
        for (const [kind, name] of initial) {
          const link = await $(`a[href="/main/providers/${kind}/${name}"]`);
          if (
            !(await link.isDisplayed()) ||
            !(await link.getText()).includes(name)
          ) {
            return false;
          }
        }
        return true;
      },
      {
        timeout: 30_000,
        timeoutMsg: 'Loaded HTTP Providers were not visible in Main UI.',
      },
    );
  });

  after(async () => {
    await runCleanupActions('isolated HTTP provider update', [
      {
        label: 'restore previous Profile selection',
        run: async () => {
          if (!selectionMayHaveChanged) return;
          committedValue(
            await invoke('activate_profile', { uid: previousCurrent }),
            'restore previous selection',
          );
        },
      },
      {
        label: 'delete owned Profile',
        run: async () => {
          const uid =
            profileUid ??
            (await readProfiles()).items.find((p) => p.name === profileName)
              ?.uid;
          if (uid) {
            committedValue(
              await invoke('delete_profile', { uid }),
              'delete isolated HTTP Provider Profile',
            );
          }
        },
      },
      {
        label: 'verify restored selection and absence of the owned Profile',
        run: async () => {
          if (!selectionMayHaveChanged) return;
          const profiles = await readProfiles();
          assert.equal(profiles.current ?? null, previousCurrent);
          assert.ok(
            !profiles.items.some(
              (p) => p.name === profileName || p.uid === profileUid,
            ),
          );
        },
      },
      {
        label: 'close owned HTTP resource server',
        run: closeServer,
      },
      {
        label: 'remove owned data fixture files',
        run: async () => {
          if (process.env.CHIMERA_E2E_RUNTIME_DIR) {
            fs.rmSync(fixtureDir, { recursive: true, force: true });
            assert.equal(fs.existsSync(fixtureDir), false);
          }
        },
      },
    ]);
  });

  it('updates the proxy provider through the visible detail button and refreshes the UI count', async () => {
    await openMainRoute(
      `/main/providers/proxies/${encodeURIComponent(proxyProviderName)}`,
    );
    const action = await $('[data-slot="providers-detail-update"]');
    await action.waitForClickable({ timeout: 15_000 });
    assert.equal(await proxyCount(), 1);
    const previous = requestCounts.proxies;
    proxyVersion = 2;
    await action.click();
    await waitForRealRefresh('proxies', previous, proxyCount, 2);
    await waitForProxyDetail(2);
  });

  it('updates one rule provider from the listing without navigating into the detail', async () => {
    await openMainRoute('/main/providers');
    const action = await $(
      `[data-slot="providers-item-update"][data-provider-name="${ruleProviderName}"]`,
    );
    await action.waitForClickable({ timeout: 15_000 });
    assert.equal(await ruleCount(), 1);
    const previous = requestCounts.rules;
    ruleVersion = 2;
    await action.click();
    assert.equal(new URL(await browser.getUrl()).pathname, '/main/providers');
    await waitForRealRefresh('rules', previous, ruleCount, 2);
    await browser.waitUntil(
      async () =>
        (await action.getAttribute('data-error')) === 'false' &&
        (await action.getAttribute('data-loading')) !== 'true',
      {
        timeout: 15_000,
        timeoutMsg: 'The rule list update did not settle successfully.',
      },
    );
  });

  it('updates each non-empty group through its visible bulk button', async () => {
    await openMainRoute('/main/providers');
    const proxyAction = await $(batchSelector('proxies'));
    const ruleAction = await $(batchSelector('rules'));
    await proxyAction.waitForClickable({ timeout: 15_000 });
    await ruleAction.waitForClickable({ timeout: 15_000 });

    proxyVersion = 3;
    const before = { ...requestCounts };
    await proxyAction.click();
    await waitForRealRefresh('proxies', before.proxies, proxyCount, 3);
    await waitForBatchResult('proxies', {
      [proxyProviderName]: 3,
      [retryProviderName]: 3,
    });
    assert.ok(
      requestCounts.retry > before.retry,
      'Bulk update skipped its second proxy provider.',
    );
    assert.equal(await proxyCount(retryProviderName), 3);

    ruleVersion = 3;
    const beforeRule = requestCounts.rules;
    await ruleAction.click();
    await waitForRealRefresh('rules', beforeRule, ruleCount, 3);
    await waitForBatchResult('rules', { [ruleProviderName]: 3 });
  });

  it('keeps the last proxy count after HTTP 503 and recovers through a detail retry', async function () {
    if (!hasNativeDialogDriver) this.skip();
    await openMainRoute(
      `/main/providers/proxies/${encodeURIComponent(proxyProviderName)}`,
    );
    const action = await $('[data-slot="providers-detail-update"]');
    await action.waitForClickable({ timeout: 15_000 });
    // The fixture starts at one node when this case runs in isolation.
    const acceptedCount = proxyVersion;
    assert.equal(await proxyCount(), acceptedCount);
    assert.equal(await action.getAttribute('data-error'), 'false');
    const before = requestCounts.proxies;
    proxyVersion = 6;
    proxyHttpStatus = 503;

    try {
      await action.click();
      await browser.waitUntil(async () => requestCounts.proxies > before, {
        timeout: 20_000,
        timeoutMsg: 'The failed UI action never requested the HTTP resource.',
      });

      await acknowledgeNativeProviderErrorDialog();
      await waitForProxyDetail(acceptedCount, true);
      assert.equal(await proxyCount(), acceptedCount);
    } finally {
      proxyHttpStatus = 200;
    }

    const beforeRetry = requestCounts.proxies;
    await action.waitForClickable({ timeout: 10_000 });
    await action.click();
    await waitForRealRefresh('proxies', beforeRetry, proxyCount, 6);
    await waitForProxyDetail(6);
  });

  it('shows partial success, keeps the last accepted nodes and retries only the failed proxy provider', async () => {
    await openMainRoute('/main/providers');
    assert.equal(await browser.getWindowHandle(), 'main');
    const action = await $(batchSelector('proxies'));
    await action.waitForClickable({ timeout: 15_000 });
    assert.equal(await action.getAttribute('data-error'), 'false');
    assert.equal(await proxyCount(retryProviderName), 3);
    const before = { ...requestCounts };
    proxyVersion = 4;
    retryVersion = 5;
    retryHttpStatus = 503;
    try {
      await action.click();
      await waitForRealRefresh('proxies', before.proxies, proxyCount, 4);
      await waitForBatchResult(
        'proxies',
        { [proxyProviderName]: 4, [retryProviderName]: 3 },
        retryProviderName,
      );
      assert.ok(
        requestCounts.retry > before.retry,
        'No request reached the 503 fixture.',
      );
      assert.equal(await proxyCount(retryProviderName), 3);
    } finally {
      retryHttpStatus = 200;
    }

    const retry = await $(cardSelector('item-retry', retryProviderName));
    await retry.waitForClickable({ timeout: 10_000 });
    const beforeRetry = { ...requestCounts };
    await retry.click();
    await waitForRealRefresh(
      'retry',
      beforeRetry.retry,
      () => proxyCount(retryProviderName),
      5,
    );
    await waitForBatchResult('proxies', {
      [proxyProviderName]: 4,
      [retryProviderName]: 5,
    });
    assert.equal(await proxyCount(), 4);
    assert.deepEqual(requestCounts, {
      ...beforeRetry,
      retry: beforeRetry.retry + 1,
    });
  });
});
