import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import type { UpdateSource } from '../../frontend/interface/src/ipc/bindings.js';
import { clickElement } from './interaction.js';
import { openMainRoute } from './main-window.js';
import { invoke, withCleanup } from './profile-fixtures.js';

const aboutPath = '/main/settings/chimera/updates';
const legacySettingsPath = '/settings';
const switchSelector = '[data-slot="auto-check-updates-switch"][role="switch"]';

interface AppConfig {
  enable_auto_check_update: boolean;
  update_sources: UpdateSource[];
}

async function waitForApp() {
  await browser.waitUntil(
    async () =>
      browser.execute(
        () => (document.getElementById('root')?.childElementCount ?? 0) > 0,
      ),
    { timeout: 30_000, timeoutMsg: 'The Chimera frontend did not render.' },
  );
}

async function openAboutSettings() {
  await openMainRoute(aboutPath);
}

async function openLegacySettings() {
  await browser.switchToWindow('legacy');
  const currentHref = await browser.getUrl();
  await browser.url(new URL(legacySettingsPath, currentHref).href);
  await browser.waitUntil(
    async () =>
      browser.execute(
        (path) => window.location.pathname === path,
        legacySettingsPath,
      ),
    {
      timeout: 15_000,
      timeoutMsg: 'Legacy settings navigation did not complete.',
    },
  );
  await waitForApp();
  await waitForSourceControl('chimera');
}

// See docs/testing/contracts/auto-update-preference.md. A route transition
// can replace the switch while a previous WebDriver element is still cached.
async function readAutoUpdate() {
  const matches = await $$(switchSelector);
  const count = await matches.length;
  if (count !== 1) return { count };

  const toggle = await matches[0].getElement();
  const clickable = await toggle.isClickable();
  const checked = await toggle.getAttribute('aria-checked');
  // Capture transient detachment or obstruction before afterTest sees a later frame.
  const blocked = clickable
    ? undefined
    : await browser.execute((node: Element) => {
        const { x, y, width, height } = node.getBoundingClientRect();
        const hit = document.elementFromPoint(x + width / 2, y + height / 2);
        return {
          connected: node.isConnected,
          disabled: node.matches(':disabled'),
          centerHit: node.contains(hit),
          hitTag: hit?.tagName,
        };
      }, toggle);
  const { enable_auto_check_update: configured } =
    await invoke<AppConfig>('get_app_config');
  return { count, clickable, checked, blocked, configured, toggle };
}

async function observeAutoUpdate() {
  try {
    const { toggle, ...state } = await readAutoUpdate();
    const control =
      toggle &&
      state.clickable &&
      typeof state.configured === 'boolean' &&
      state.checked === String(state.configured)
        ? { toggle, checked: state.configured }
        : undefined;
    return { control, diagnostic: JSON.stringify(state) };
  } catch (error) {
    if (error instanceof Error && error.name === 'stale element reference') {
      return { control: undefined, diagnostic: error.name };
    }
    throw error;
  }
}

async function waitForAutoUpdate(expected?: boolean) {
  let last = 'no observation';
  const result = await browser.waitUntil(
    async () => {
      try {
        const { control, diagnostic } = await observeAutoUpdate();
        last = diagnostic;
        if (
          !control ||
          (expected !== undefined && control.checked !== expected)
        ) {
          return false;
        }
        return control;
      } catch (error) {
        // waitUntil retries thrown errors. Propagate non-transient errors once.
        return { error };
      }
    },
    {
      timeout: 15_000,
      interval: 250,
      timeoutMsg: () =>
        `Auto-update switch did not settle (expected ${expected ?? 'initial value'}). Last observation: ${last}`,
    },
  );
  if ('error' in result) throw result.error;
  return result;
}

async function reloadUpdateSettings() {
  const previous = await browser.execute(() => performance.timeOrigin);
  await browser.refresh();
  let last = 'no observation';
  await browser.waitUntil(
    async () => {
      const state = await browser.execute(
        (origin, route) => ({
          newDocument: performance.timeOrigin !== origin,
          ready: document.readyState,
          correctRoute: location.pathname === route,
        }),
        previous,
        aboutPath,
      );
      last = JSON.stringify(state);
      return (
        state.newDocument && state.ready === 'complete' && state.correctRoute
      );
    },
    {
      timeout: 30_000,
      timeoutMsg: () =>
        `Update settings did not load in a new document. Last observation: ${last}`,
    },
  );
}

async function verifyReload(expected: boolean) {
  await reloadUpdateSettings();
  await waitForAutoUpdate(expected);
}

async function captureBeforeRestore() {
  const directory = process.env.CHIMERA_E2E_ARTIFACT_DIR;
  if (!directory) return;
  fs.mkdirSync(directory, { recursive: true });
  await browser.saveScreenshot(
    path.join(directory, `auto-update-before-restore-${Date.now()}.png`),
  );
}

// Main renders a Radix switch, legacy renders a native checkbox.
function sourceControl(source: UpdateSource) {
  return $(
    `[data-slot="about-package-source-item"][data-source="${source}"] [role="switch"], [data-slot="app-update-source-${source}"]`,
  );
}

async function waitForSourceControl(source: UpdateSource) {
  await browser.waitUntil(
    async () => (await sourceControl(source)).isDisplayed(),
    {
      timeout: 15_000,
      timeoutMsg: `Update source control ${source} did not appear.`,
    },
  );
}

async function isSourceSelected(source: UpdateSource) {
  await waitForSourceControl(source);
  const input = await sourceControl(source);
  if ((await input.getAttribute('role')) === 'switch') {
    const checked = await input.getAttribute('aria-checked');
    assert.ok(checked === 'true' || checked === 'false');
    return checked === 'true';
  }
  return input.isSelected();
}

async function setSourceSelected(source: UpdateSource, expected: boolean) {
  const input = await sourceControl(source);
  await input.waitForDisplayed({ timeout: 15_000 });
  await input.waitForEnabled({ timeout: 15_000 });
  if ((await isSourceSelected(source)) !== expected) await clickElement(input);
  await browser.waitUntil(
    async () => (await isSourceSelected(source)) === expected,
    {
      timeout: 15_000,
      timeoutMsg: `Update source ${source} did not become ${String(expected)}.`,
    },
  );
}

async function readPersistedSources() {
  const config = await invoke<AppConfig>('get_app_config');
  assert.ok(Array.isArray(config.update_sources));
  return config.update_sources;
}

async function waitForPersistedSources(expected: UpdateSource[]) {
  let observed: UpdateSource[] = [];
  try {
    await browser.waitUntil(
      async () => {
        observed = await readPersistedSources();
        return JSON.stringify(observed) === JSON.stringify(expected);
      },
      {
        timeout: 15_000,
        interval: 250,
        timeoutMsg: `Persisted update sources did not become ${JSON.stringify(expected)}.`,
      },
    );
  } catch (cause) {
    throw new Error(
      `Persisted update sources differ; expected ${JSON.stringify(expected)}, observed ${JSON.stringify(observed)}.`,
      { cause },
    );
  }
}

describe('Chimera auto-update preference', () => {
  it('keeps the setting across a page reload and restores the original value', async () => {
    await openAboutSettings();
    const { toggle, checked: original } = await waitForAutoUpdate();

    await withCleanup('auto-update preference', async (defer) => {
      let verified = false;
      // withCleanup runs in registration order, even if capture fails.
      defer('capture the failed check before restoring', async () => {
        if (!verified) await captureBeforeRestore();
      });
      defer('restore the original setting and verify reload', async () => {
        // Recover the route and any UI/backend mismatch after capturing the
        // failure. A broken refresh must not prevent an otherwise possible restore.
        if (!verified) {
          await openAboutSettings();
          if (!(await observeAutoUpdate()).control) {
            await reloadUpdateSettings();
          }
        }
        const current = await waitForAutoUpdate();
        if (current.checked !== original) {
          await clickElement(current.toggle);
          await waitForAutoUpdate(original);
        }
        await verifyReload(original);
      });

      await clickElement(toggle);
      await waitForAutoUpdate(!original);
      await verifyReload(!original);
      verified = true;
    });
  });

  // Contract (T01/T02/T06/T14): with both WebViews mounted, clicking the
  // visible source control in one UI must persist the selected order and update
  // the other UI without reload. A missing typed commit or state event leaves
  // either the backend value or the other window's visible checkbox incorrect.
  // IPC is used only to read the authoritative typed setting; cleanup restores
  // the original value through the visible controls. This is not a cold-start
  // or package download/install test.
  it('shares update-source changes between the main and legacy settings UIs', async () => {
    await withCleanup('shared application update sources', async (defer) => {
      await openLegacySettings();
      const originalSources = await readPersistedSources();
      assert.ok(originalSources.length > 0);
      // Re-enabling appends the source. Toggle the last one to restore priority.
      const source =
        originalSources.length > 1
          ? originalSources.at(-1)
          : (['chimera', 'github', 'ghfast', 'sourceforge'] as const).find(
              (candidate) => !originalSources.includes(candidate),
            );
      assert.ok(
        source,
        'At least one source can be toggled without an empty set.',
      );
      const originalSelected = originalSources.includes(source);
      const changedSources = originalSelected
        ? originalSources.filter((item) => item !== source)
        : [...originalSources, source];

      await openAboutSettings();
      assert.equal(await isSourceSelected(source), originalSelected);

      defer(
        'restore update source selection through both visible UIs',
        async () => {
          await browser.switchToWindow('main');
          await setSourceSelected(source, originalSelected);
          await waitForPersistedSources(originalSources);
          await browser.switchToWindow('legacy');
          await setSourceSelected(source, originalSelected);
          await waitForPersistedSources(originalSources);
          await browser.switchToWindow('main');
          assert.equal(await isSourceSelected(source), originalSelected);
        },
      );

      await setSourceSelected(source, !originalSelected);
      await waitForPersistedSources(changedSources);

      await browser.switchToWindow('legacy');
      await browser.waitUntil(
        async () => (await isSourceSelected(source)) !== originalSelected,
        {
          timeout: 15_000,
          interval: 250,
          timeoutMsg:
            'Legacy update-source control did not receive the shared state change.',
        },
      );
      assert.deepEqual(await readPersistedSources(), changedSources);

      await setSourceSelected(source, originalSelected);
      await waitForPersistedSources(originalSources);
      await browser.switchToWindow('main');
      await browser.waitUntil(
        async () => (await isSourceSelected(source)) === originalSelected,
        {
          timeout: 15_000,
          interval: 250,
          timeoutMsg:
            'Main update-source control did not receive the restored state.',
        },
      );
    });
  });
});
