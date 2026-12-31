import assert from 'node:assert/strict';
import { readClashInfo, readClashRuntimeConfig } from '../clash-runtime.js';

const settingsPath = '/main/settings/clash';
const occupiedControllerPort = process.env.CHIMERA_E2E_OCCUPY_CONTROLLER_PORT
  ? Number(process.env.CHIMERA_E2E_OCCUPY_CONTROLLER_PORT)
  : null;
const ipv6SwitchSelector =
  '[data-slot="ipv6-switch-container"] [role="switch"]';

interface ClashRuntimeState {
  ipv6: boolean;
}

// runtime-ipv6-sync | Windows controller fallback suite, real desktop and core.
// Start from the live IPv6 setting. Click the visible switch and verify both
// the switch and independent runtime read after reload, including restoration.
// The root pending page is not readiness. No host connectivity claim or mock.
async function waitForIPv6Switch(expected?: boolean) {
  await browser.waitUntil(
    async () => {
      const state = await readIPv6Switch();
      return state !== null && (expected === undefined || state === expected);
    },
    { timeout: 15_000, timeoutMsg: 'The IPv6 switch did not render a state.' },
  );
}

async function readClashRuntimeState(): Promise<ClashRuntimeState> {
  const config = await readClashRuntimeConfig<{ ipv6: boolean }>();
  return { ipv6: config.ipv6 };
}

async function openClashSettings() {
  const currentHref = await browser.getUrl();
  await browser.url(new URL(settingsPath, currentHref).href);
  await waitForIPv6Switch();
}

async function readIPv6Switch(): Promise<boolean | null> {
  const toggle = await $(ipv6SwitchSelector);
  if (!(await toggle.isDisplayed())) return null;
  const state = await toggle.getAttribute('aria-checked');
  if (state === 'true') return true;
  if (state === 'false') return false;
  return null;
}

async function setIPv6(enabled: boolean) {
  const runtime = await readClashRuntimeState();
  const ui = await readIPv6Switch();

  if (runtime.ipv6 === enabled && ui === enabled) return;

  if (runtime.ipv6 === enabled && ui !== enabled) {
    await browser.refresh();
    await waitForIPv6Switch();
  } else {
    await $(ipv6SwitchSelector).click();
  }

  await browser.waitUntil(
    async () => {
      const current = await readClashRuntimeState();
      return current.ipv6 === enabled && (await readIPv6Switch()) === enabled;
    },
    {
      timeout: 15_000,
      timeoutMsg: `IPv6 runtime and UI state did not become ${String(enabled)}.`,
    },
  );
}

describe('Chimera IPv6 runtime setting', () => {
  it('persists through the typed runtime transaction and restores the original value', async () => {
    await openClashSettings();

    if (occupiedControllerPort !== null) {
      const info = await readClashInfo();
      const actualPort = Number(new URL(`http://${info.server}`).port);
      assert.notEqual(
        actualPort,
        occupiedControllerPort,
        `Clash should fall back from occupied controller port ${occupiedControllerPort}.`,
      );
    }

    const original = (await readClashRuntimeState()).ipv6;
    const changed = !original;

    try {
      await setIPv6(changed);
      await browser.refresh();
      await waitForIPv6Switch();

      await browser.waitUntil(
        async () => {
          const current = await readClashRuntimeState();
          return (
            current.ipv6 === changed && (await readIPv6Switch()) === changed
          );
        },
        {
          timeout: 15_000,
          timeoutMsg: 'IPv6 did not remain persisted after a page reload.',
        },
      );
    } finally {
      await setIPv6(original);
      await browser.refresh();
      await waitForIPv6Switch(original);
      assert.equal((await readClashRuntimeState()).ipv6, original);
      assert.equal(await readIPv6Switch(), original);
    }
  });
});
