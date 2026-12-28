// Test contract: docs/testing/contracts/rule-provider-content.md
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {
  readAppMessageCatalog,
  waitForLocaleSynchronization,
} from './app-message-catalog.js';
import { displayedElement } from './current-element.js';
import { refreshApplicationRoot } from './dashboard-refresh.js';
import { clickStableElement } from './interaction.js';
import { ensureMainWindow, useMainLayoutWindow } from './main-window.js';
import {
  appliedValue,
  committedValue,
  createProfile,
  invoke,
  localConfigProfileRequest,
  readProfiles,
  runCleanupActions,
} from './profile-fixtures.js';

const profileName = `TDD Provider Details ${Date.now()}`;
const proxyProviderName = 'e2e-proxy-provider';
const ruleProviderName = 'e2e-rule-provider';
const proxyNodeName = 'E2E Provider SOCKS';
const providerLink = (kind: 'proxies' | 'rules', name: string) =>
  `[data-slot="providers-sections"] a[href="/main/providers/${kind}/${encodeURIComponent(name)}"]`;
const readAppConfig = () =>
  invoke<{ language?: string | null }>('get_app_config');

const renderFixture = (
  proxyFile: string,
  ruleFile: string,
) => `mixed-port: 27895
allow-lan: false
mode: rule
log-level: silent
tun:
  enable: false
proxy-providers:
  ${proxyProviderName}:
    type: file
    path: ${JSON.stringify(proxyFile)}
    health-check:
      enable: false
rule-providers:
  ${ruleProviderName}:
    type: file
    behavior: classical
    format: yaml
    path: ${JSON.stringify(ruleFile)}
proxy-groups:
  - name: E2E Providers Group
    type: select
    use:
      - ${proxyProviderName}
    proxies:
      - DIRECT
rules:
  - RULE-SET,${ruleProviderName},DIRECT
  - MATCH,DIRECT
`;

describe('main provider details with isolated native file providers', () => {
  let providerDir: string | undefined;
  let initialLanguage: string | null | undefined;
  let profileUid: string | undefined;
  let previousCurrent: string | null = null;
  let selectionMayHaveChanged = false;

  before(async () => {
    await ensureMainWindow();
    initialLanguage = (await readAppConfig()).language ?? null;

    assert.ok(
      process.env.CHIMERA_E2E_RUNTIME_DIR,
      'The provider fixture requires an isolated E2E runtime directory.',
    );
    // Core's config-check SAFE_PATHS explicitly include the isolated app data
    // directory, not arbitrary files under the temporary config directory.
    const dataDir = path.join(process.env.CHIMERA_E2E_RUNTIME_DIR, 'data');
    fs.mkdirSync(dataDir, { recursive: true });
    providerDir = fs.mkdtempSync(
      path.join(dataDir, 'providers-detail-fixture-'),
    );
    const proxyFile = path.join(providerDir, 'proxy.yaml');
    const ruleFile = path.join(providerDir, 'rules.yaml');
    fs.writeFileSync(
      proxyFile,
      `proxies:
  - name: ${proxyNodeName}
    type: socks5
    server: 127.0.0.1
    port: 65535
    udp: false
`,
    );
    fs.writeFileSync(
      ruleFile,
      'payload:\n  - DOMAIN-SUFFIX,isolated.example.invalid\n  - IP-CIDR,198.51.100.0/24,no-resolve\n',
    );

    const initial = await readProfiles();
    previousCurrent = initial.current ?? null;
    selectionMayHaveChanged = true;
    const created = await createProfile(
      localConfigProfileRequest(profileName),
      renderFixture(proxyFile, ruleFile),
    );
    profileUid = created.value;
    committedValue(created, 'test provider Profile creation');

    const profiles = await readProfiles();
    profileUid ??= profiles.items.find((p) => p.name === profileName)?.uid;
    assert.ok(profileUid, 'Test provider Profile was not created.');

    if (profiles.current === profileUid) {
      const applied = created.commits.some(
        (receipt) => receipt.runtime === 'applied',
      );
      if (!applied) {
        assert.ok(
          created.commits.every(
            (receipt) =>
              receipt.runtime === 'unchanged' ||
              receipt.runtime === 'saved_inactive',
          ),
          'Unexpected no-Core Profile creation receipts.',
        );
        await invoke('restart_sidecar');
      }
    } else {
      await appliedValue(
        await invoke('activate_profile', { uid: profileUid }),
        'test provider Profile activation',
        profileUid,
      );
    }

    let lastStatus: unknown;
    try {
      const result = await browser.waitUntil(
        async () => {
          try {
            const [status] =
              await invoke<[unknown, number, string]>('get_core_status');
            lastStatus = status;
            return status === 'Running';
          } catch (error) {
            return { error };
          }
        },
        {
          timeout: 30_000,
          timeoutMsg: 'Provider fixture Core did not reach Running.',
        },
      );
      if (typeof result === 'object') throw result.error;
    } catch (cause) {
      throw new Error(
        `Provider fixture Core status: ${JSON.stringify(lastStatus)}`,
        {
          cause,
        },
      );
    }
  });

  before(async () => {
    await refreshApplicationRoot(
      () =>
        browser.execute(() => ({
          readyState: document.readyState,
          timeOrigin: performance.timeOrigin,
        })),
      '[data-slot="app-root"]',
    );
    await waitForLocaleSynchronization('main', readAppConfig);
  });

  after(async () => {
    const actions = [
      {
        label: 'restore previous Profile selection',
        run: async () => {
          if (!selectionMayHaveChanged) return;
          if (((await readProfiles()).current ?? null) === previousCurrent) {
            return;
          }
          await appliedValue(
            await invoke('activate_profile', { uid: previousCurrent }),
            'restore previous Profile',
            previousCurrent,
          );
        },
      },
      {
        label: 'delete only test Profile',
        run: async () => {
          if (!selectionMayHaveChanged) return;
          const uid =
            profileUid ??
            (await readProfiles()).items.find(
              (item) => item.name === profileName,
            )?.uid;
          if (uid) {
            committedValue(
              await invoke('delete_profile', { uid }),
              'delete test Profile',
            );
          }
        },
      },
      {
        label: 'remove only test-owned provider files',
        run: async () => {
          if (providerDir) {
            fs.rmSync(providerDir, { recursive: true, force: true });
            assert.equal(fs.existsSync(providerDir), false);
          }
        },
      },
      {
        label: 'verify Profile selection and fixture cleanup',
        run: async () => {
          if (!selectionMayHaveChanged) return;
          const restored = await readProfiles();
          assert.equal(restored.current ?? null, previousCurrent);
          assert.ok(
            !restored.items.some(
              (item) => item.uid === profileUid || item.name === profileName,
            ),
          );
        },
      },
      {
        label: 'verify the saved language did not change',
        run: async () => {
          if (initialLanguage !== undefined) {
            assert.equal(
              (await readAppConfig()).language ?? null,
              initialLanguage,
            );
          }
        },
      },
    ];
    await runCleanupActions('Providers detail local fixture', actions);
  });

  // A failing Mocha after hook stops the other hooks in the same suite.
  // Snapshot the layout only after startup has resolved the saved language.
  // The parent still restores the fixture if this suite or its hooks fail.
  describe('viewing the loaded providers', () => {
    const openMainRoute = useMainLayoutWindow();
    before(async () => {
      await openMainRoute('/main/providers');

      for (const [kind, name] of [
        ['proxies', proxyProviderName],
        ['rules', ruleProviderName],
      ] as const) {
        const link = await displayedElement(providerLink(kind, name), 30_000);
        assert.ok(
          (await link.getText()).includes(name),
          `Expected the file provider ${name} in the list.`,
        );
      }
    });

    it('opens a populated proxy provider detail showing the ref health-check action', async () => {
      await openMainRoute('/main/providers');
      const link = providerLink('proxies', proxyProviderName);
      await clickStableElement(await displayedElement(link), link);
      const card = await $('[data-slot="providers-proxy-info-card"]');
      await card.waitForDisplayed({ timeout: 15_000 });
      const update = await card.$('[data-slot="providers-detail-update"]');
      await update.waitForDisplayed({ timeout: 10_000 });
      // The profile can still be loading after the provider becomes visible.
      const healthcheck = await displayedElement(
        '[data-slot="providers-proxy-info-card"] [data-slot="providers-detail-healthcheck"]:enabled',
        10_000,
      );
      assert.equal(await healthcheck.isEnabled(), true);
      const locale = await browser.execute(() => document.documentElement.lang);
      assert.ok(locale, 'The interface locale must be defined.');
      // The canonical ref label is a *health check*, not a group delay test.
      const label = (await healthcheck.getText()).trim();
      const catalog = await readAppMessageCatalog();
      assert.equal(
        label,
        catalog.providers_healthcheck_provider,
        'The detail action must use the ref health-check translation, not the previous delay-test label.',
      );
      assert.notEqual(label, (await update.getText()).trim());
      const updated = await card.$('[data-slot="providers-detail-updated-at"]');
      await updated.waitForDisplayed({ timeout: 10_000 });
      const time = (await updated.getText()).trim();
      assert.ok(time.length > 0 && time !== 'Invalid Date');
      const count = await card.$('[data-slot="providers-proxy-count"]');
      await count.waitForDisplayed({ timeout: 10_000 });
      assert.ok(
        typeof catalog.providers_proxies_proxy_count_label === 'string',
      );
      assert.equal(
        (await count.getText()).trim(),
        catalog.providers_proxies_proxy_count_label.replace('{count}', '1'),
      );

      const row =
        '[data-slot="providers-nodes-list"] [data-slot="proxy-node-card"]';
      const node = row + ' [data-slot="proxy-node-name"]';
      const name = await displayedElement(node);
      assert.equal((await name.getText()).trim(), proxyNodeName);
      // A provider node is informational. Exercise the label without starting a
      // network test, and check that the user is still on the provider page.
      await clickStableElement(name, node);
      const visibleNode = await displayedElement(node);
      assert.ok(await visibleNode.isDisplayed({ withinViewport: true }));
      const delay = await displayedElement(
        row + ' [data-slot="proxy-node-delay-test-trigger"]:enabled',
      );
      assert.ok(await delay.isEnabled());
      assert.equal(
        new URL(await browser.getUrl()).pathname,
        `/main/providers/proxies/${proxyProviderName}`,
      );
      assert.ok(await healthcheck.isDisplayed());
    });

    it('opens a rule provider, reads both rules, filters and clears without reloading', async () => {
      await openMainRoute('/main/providers');
      const link = providerLink('rules', ruleProviderName);
      await clickStableElement(await displayedElement(link), link);

      const detail = await displayedElement(
        '[data-slot="providers-rules-detail"]',
      );
      const card = await detail.$('[data-slot="providers-info-card"]');
      await card.waitForDisplayed({ timeout: 15_000 });
      const update = await detail.$(
        '[data-slot="providers-rules-update-button"]',
      );
      await update.waitForDisplayed({ timeout: 10_000 });
      assert.equal(await update.isEnabled(), true);
      const updated = await card.$('[data-slot="providers-detail-updated-at"]');
      await updated.waitForDisplayed({ timeout: 10_000 });
      const time = (await updated.getText()).trim();
      assert.ok(
        time.length > 0 && time !== 'Invalid Date',
        'Expected a relative update time or the missing-time placeholder.',
      );
      assert.equal(
        (await detail.$$('[data-slot="providers-detail-healthcheck"]')).length,
        0,
      );

      const search = '[data-slot="providers-rules-search"]';
      const input = await displayedElement(
        search + ' [data-slot="search-field-input"]',
      );
      await waitForRulePayloads(false);
      await input.setValue('198.51.100');
      await waitForRulePayloads(true);
      assert.equal(await input.getValue(), '198.51.100');

      const clear = search + ' [data-slot="search-field-clear"]';
      await clickStableElement(await displayedElement(clear), clear);
      await waitForRulePayloads(false);
      assert.equal(await input.getValue(), '');
    });
  });
});

// This driver can include hidden text in getText. Check each field's
// visibility and its own text, including virtualized rows, before accepting it.
async function showsRule(
  row: WebdriverIO.Element,
  expected: readonly string[],
) {
  if (!(await row.isDisplayed({ withinViewport: true }))) return false;
  const fields = await row
    .$$(
      '[data-slot="providers-rule-index"], [data-slot="badge"], [data-slot="providers-rule-payload"]',
    )
    .getElements();
  if (fields.length !== expected.length) return false;
  for (const [index, text] of expected.entries()) {
    const field = fields[index];
    if (!(await field.isDisplayed({ withinViewport: true }))) return false;
    if ((await field.getText()).trim() !== text) return false;
  }
  return true;
}

async function waitForRulePayloads(filtered: boolean) {
  const domain = ['#1', 'DOMAIN-SUFFIX', 'isolated.example.invalid'];
  const cidr = ['#2', 'IP-CIDR', '198.51.100.0/24', 'no-resolve'];
  const expected = filtered ? [cidr] : [domain, cidr];
  let last = { rows: 0, matching: 0 };
  let stale: Error | undefined;
  const result = await browser.waitUntil(
    async () => {
      try {
        const list = await $('[data-slot="providers-rules-list"]');
        if (!(await list.isDisplayed())) return false;
        const rows = await list
          .$$('[data-slot="providers-rule-entry"]')
          .getElements();
        last = { rows: rows.length, matching: 0 };
        if (rows.length !== expected.length) return false;
        for (const [i, rule] of expected.entries()) {
          if (!(await showsRule(rows[i], rule))) return false;
          last.matching++;
        }
        return true;
      } catch (error) {
        // Filtering replaces virtual rows. Only a detached row can be retried.
        if (
          error instanceof Error &&
          error.name === 'stale element reference'
        ) {
          stale = error;
          return false;
        }
        return { error };
      }
    },
    {
      timeout: 10_000,
      timeoutMsg: () =>
        `Unexpected visible rule set (filtered=${filtered}): ${JSON.stringify(last)}${stale ? ' (last stale reference: ' + stale.message + ')' : ''}`,
    },
  );
  if (typeof result === 'object') throw result.error;
}
