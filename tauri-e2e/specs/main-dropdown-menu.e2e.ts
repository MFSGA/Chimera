import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { useLayoutPopup } from './main-layout-popup.js';
import { useMainLayoutWindow } from './main-window.js';

describe('main ref menubar', () => {
  const openLayout = useMainLayoutWindow();
  const trigger = '[data-slot="header-settings-menu"]';
  const prepareMenu = useLayoutPopup(trigger, '[data-slot="menubar-content"]');

  it('uses the ref menu geometry without changing the legacy primitive', async () => {
    await openLayout('/main/dashboard');
    const settingsButton = await $(trigger);
    await settingsButton.waitForDisplayed({ timeout: 15_000 });
    await browser.execute((button) => button.focus(), settingsButton);
    await prepareMenu();
    await browser.keys('Enter');

    const content = await $('[data-slot="menubar-content"]');
    await content.waitForDisplayed({ timeout: 15_000 });
    assert.equal(await settingsButton.getAttribute('data-state'), 'open');
    await browser.waitUntil(
      async () =>
        browser.execute(() => {
          const menu = document.querySelector<HTMLElement>(
            '[data-slot="menubar-content"]',
          );
          const transform = menu ? getComputedStyle(menu).transform : '';
          return (
            transform === 'none' || transform === 'matrix(1, 0, 0, 1, 0, 0)'
          );
        }),
      { timeout: 15_000, timeoutMsg: 'Menubar animation did not settle.' },
    );

    const evidencePath = process.env.CHIMERA_E2E_EVIDENCE_PATH;
    if (evidencePath) {
      fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
      await browser.saveScreenshot(evidencePath);
    }

    const state = await browser.execute(() => {
      const menu = document.querySelector<HTMLElement>(
        '[data-slot="menubar-content"]',
      );
      const items = menu ? Array.from(menu.children) : [];
      const style = menu ? getComputedStyle(menu) : null;

      return {
        borderRadius: style?.borderRadius ?? '',
        backgroundColor: style?.backgroundColor ?? '',
        itemHeights: items.map((item) =>
          Math.round(Number.parseFloat(getComputedStyle(item).height)),
        ),
        viewport: { width: innerWidth, height: innerHeight },
      };
    });

    assert.ok(state.viewport.width >= 1200, JSON.stringify(state, null, 2));
    assert.ok(state.viewport.height >= 600, JSON.stringify(state, null, 2));
    // ref MenuSurface uses rounded-large (1rem at the default font size).
    assert.equal(state.borderRadius, '16px', JSON.stringify(state, null, 2));
    assert.notEqual(
      state.backgroundColor,
      'rgba(0, 0, 0, 0)',
      JSON.stringify(state, null, 2),
    );
    assert.deepEqual(
      state.itemHeights,
      [48, 48, 48],
      JSON.stringify(state, null, 2),
    );
  });
});
