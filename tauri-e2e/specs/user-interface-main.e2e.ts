import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { Key } from 'webdriverio';
import { clickElement, displayedElement } from './interaction.js';
import { openMainRoute } from './main-window.js';

const targetPath = '/main/settings/user-interface';

async function invoke<T>(command: string, args?: Record<string, unknown>) {
  return browser.execute(
    async (name, parameters) => {
      const internals = (
        window as typeof window & {
          __TAURI_INTERNALS__: {
            invoke: <R>(
              command: string,
              args?: Record<string, unknown>,
            ) => Promise<R>;
          };
        }
      ).__TAURI_INTERNALS__;
      return internals.invoke<T>(name, parameters);
    },
    command,
    args,
  );
}

async function openMainWindow() {
  await invoke('create_main_window');
  await browser.waitUntil(
    async () => (await browser.getWindowHandles()).includes('main'),
    { timeout: 15_000, timeoutMsg: 'The main window was not created.' },
  );
  await browser.switchToWindow('main');
}

describe('main user interface settings reference layout', () => {
  it('matches the ref group hierarchy without an extra wrapper', async () => {
    await browser.setWindowSize(1240, 638);
    await browser.execute(() => {
      localStorage.setItem(btoa('paraglide-language-cache'), 'zh-cn');
    });
    await openMainWindow();
    await browser.setWindowSize(1240, 638);

    await browser.execute((target) => {
      history.pushState({}, '', target);
      window.dispatchEvent(new PopStateEvent('popstate'));
    }, targetPath);
    await browser.waitUntil(
      async () =>
        browser.execute((target) => location.pathname === target, targetPath),
      {
        timeout: 15_000,
        timeoutMsg: 'User interface settings route did not open.',
      },
    );

    const language = await $('[data-slot="language-settings-container"]');
    await language.waitForDisplayed({ timeout: 15_000 });

    const state = await browser.execute(() => {
      const slots = [
        'language-settings-container',
        'theme-mode-settings-container',
        'custom-css-settings-container',
      ];
      const containers = slots.map((slot) =>
        document.querySelector<HTMLElement>(`[data-slot="${slot}"]`),
      );
      const parent = containers[0]?.parentElement ?? null;

      return {
        allContainersPresent: containers.every(Boolean),
        containerTags: containers.map(
          (container) => container?.tagName ?? null,
        ),
        sameParent: containers.every(
          (container) => container?.parentElement === parent,
        ),
        directChildCount: parent?.children.length ?? 0,
        nestedSpaceWrapper: Boolean(
          parent?.querySelector(':scope > .space-y-4 > [data-slot]'),
        ),
        firstMarginBlockEnd: containers[0]
          ? getComputedStyle(containers[0]).marginBlockEnd
          : null,
        secondMarginBlockEnd: containers[1]
          ? getComputedStyle(containers[1]).marginBlockEnd
          : null,
        thirdMarginBlockEnd: containers[2]
          ? getComputedStyle(containers[2]).marginBlockEnd
          : null,
        viewport: { width: innerWidth, height: innerHeight },
      };
    });

    assert.equal(
      state.allContainersPresent,
      true,
      JSON.stringify(state, null, 2),
    );
    assert.deepEqual(state.containerTags, ['DIV', 'DIV', 'DIV']);
    assert.equal(state.sameParent, true, JSON.stringify(state, null, 2));
    assert.equal(state.directChildCount, 3, JSON.stringify(state, null, 2));
    assert.equal(
      state.nestedSpaceWrapper,
      false,
      JSON.stringify(state, null, 2),
    );
    assert.equal(
      state.firstMarginBlockEnd,
      '16px',
      JSON.stringify(state, null, 2),
    );
    assert.equal(
      state.secondMarginBlockEnd,
      '16px',
      JSON.stringify(state, null, 2),
    );
    assert.equal(
      state.thirdMarginBlockEnd,
      '0px',
      JSON.stringify(state, null, 2),
    );

    const evidencePath = process.env.CHIMERA_E2E_EVIDENCE_PATH;
    if (evidencePath) {
      fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
      await browser.saveScreenshot(evidencePath);
    }
  });
  it('previews a reference HCT color and discards it when the picker closes', async () => {
    await openMainRoute('/main/settings/chimera/interface');
    const trigger = await $('[data-slot="theme-color-config-trigger"]');
    await trigger.waitForDisplayed({ timeout: 15_000 });
    const readCss = () =>
      browser.execute(
        () => document.getElementById('custom-theme')?.textContent ?? '',
      );
    const before = await readCss();
    assert.ok(before);
    await clickElement(trigger);
    const picker = await $('[data-slot="hct-color-picker"]');
    await picker.waitForDisplayed({ timeout: 15_000 });
    const presets = await picker.$$('[data-slot="hct-color-picker-preset"]');
    assert.ok((await presets.length) > 1);
    let changed = false;
    for (let i = 0; i < 2; i++) {
      await clickElement(presets[i]);
      const apply = await $('[data-slot="theme-color-config-apply"]');
      if (await apply.isEnabled()) {
        changed = true;
        break;
      }
    }
    assert.equal(changed, true);
    await browser.waitUntil(async () => (await readCss()) !== before, {
      timeout: 15_000,
      timeoutMsg: 'HCT preview did not change the rendered theme',
    });
    await browser.keys(Key.Escape);
    await picker.waitForDisplayed({ reverse: true, timeout: 15_000 });
    await browser.waitUntil(async () => (await readCss()) === before, {
      timeout: 15_000,
      timeoutMsg: 'Closing the preview did not restore the saved theme',
    });
  });
  it('opens the CSS item list and bundled presets through their reference entry rows', async () => {
    await openMainRoute('/main/settings/chimera/interface');
    const itemsEntry = await $('[data-slot="custom-css-items-entry"]');
    await itemsEntry.waitForDisplayed({ timeout: 15_000 });
    await clickElement(itemsEntry);
    const addButton = await $('[data-slot="custom-css-add"]');
    await addButton.waitForDisplayed({ timeout: 15_000 });
    assert.equal(
      new URL(await browser.getUrl()).pathname,
      '/main/settings/chimera/interface/custom-css',
    );

    await openMainRoute('/main/settings/chimera/interface');
    const presetsEntry = await displayedElement(
      'a[data-slot="custom-css-presets-entry"]',
    );
    await presetsEntry.waitForClickable({ timeout: 15_000 });
    await presetsEntry.click();
    const presets = await $('[data-slot="custom-css-presets-container"]');
    await presets.waitForDisplayed({ timeout: 15_000 });
    assert.ok(
      (await presets.$$('[data-slot="custom-css-preset"]').length) >= 2,
    );
    assert.equal(
      new URL(await browser.getUrl()).pathname,
      '/main/settings/chimera/interface/presets',
    );
  });
});
