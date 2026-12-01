import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { clickElement } from './interaction.js';
import { openMainRoute } from './main-window.js';

describe('main about settings reference layout', () => {
  before(async () => {
    await browser.setWindowSize(1240, 638);
    await browser.execute(() => {
      localStorage.setItem(btoa('paraglide-language-cache'), 'zh-cn');
    });
    await openMainRoute('/main/settings/about');
    await browser.setWindowSize(1240, 638);
  });

  it('matches the ref title, grid, and version-card CSS contract', async () => {
    const card = await $(
      '[data-route-present="true"][data-route-id$="/settings/about"] [data-slot="settings-card"]',
    );
    await card.waitForDisplayed({ timeout: 15_000 });

    const state = await browser.execute(() => {
      const route = document.querySelector<HTMLElement>(
        '[data-route-present="true"][data-route-id$="/settings/about"]',
      );
      if (!route) throw new Error('About route is not active');
      const titleSlots = Array.from(
        route.querySelectorAll<HTMLElement>('[data-slot="settings-title"]'),
      ).filter((element) => element.getBoundingClientRect().height > 0);
      const stickyTitle = titleSlots[0];
      const mainTitle = titleSlots[1];
      const visibleTitle = mainTitle?.querySelector<HTMLElement>('p');
      const versionCard = Array.from(
        route.querySelectorAll<HTMLElement>('[data-slot="settings-card"]'),
      ).find((candidate) => {
        const parent = candidate.parentElement;
        return (
          candidate.getClientRects().length > 0 &&
          parent &&
          getComputedStyle(parent).display === 'grid'
        );
      });
      const grid = versionCard?.parentElement;
      const pageContent = grid?.parentElement;

      if (
        !stickyTitle ||
        !mainTitle ||
        !visibleTitle ||
        !versionCard ||
        !grid ||
        !pageContent
      ) {
        throw new Error('About settings reference DOM is incomplete.');
      }

      const stickyStyle = getComputedStyle(stickyTitle);
      const mainStyle = getComputedStyle(mainTitle);
      const titleStyle = getComputedStyle(visibleTitle);
      const gridStyle = getComputedStyle(grid);
      const contentStyle = getComputedStyle(pageContent);
      const cardStyle = getComputedStyle(versionCard);

      return {
        path: location.pathname,
        viewport: { width: innerWidth, height: innerHeight },
        sticky: {
          height: stickyStyle.height,
          paddingLeft: stickyStyle.paddingLeft,
          paddingRight: stickyStyle.paddingRight,
          position: stickyStyle.position,
          top: stickyStyle.top,
          zIndex: stickyStyle.zIndex,
        },
        mainTitle: {
          height: mainStyle.height,
          paddingLeft: mainStyle.paddingLeft,
          paddingTop: mainStyle.paddingTop,
          paddingBottom: mainStyle.paddingBottom,
        },
        title: {
          fontSize: titleStyle.fontSize,
          fontWeight: titleStyle.fontWeight,
          lineHeight: titleStyle.lineHeight,
        },
        content: {
          paddingLeft: contentStyle.paddingLeft,
          paddingRight: contentStyle.paddingRight,
          paddingBottom: contentStyle.paddingBottom,
        },
        grid: {
          display: gridStyle.display,
          gap: gridStyle.gap,
          columns: gridStyle.gridTemplateColumns,
        },
        card: {
          borderRadius: cardStyle.borderRadius,
          width: cardStyle.width,
        },
      };
    });

    assert.equal(state.path, '/main/settings/about');
    assert.ok(state.viewport.width >= 1200, JSON.stringify(state, null, 2));
    assert.ok(state.viewport.height >= 600, JSON.stringify(state, null, 2));
    assert.deepEqual(state.sticky, {
      height: '64px',
      paddingLeft: '24px',
      paddingRight: '24px',
      position: 'sticky',
      top: '0px',
      zIndex: '10',
    });
    assert.deepEqual(state.mainTitle, {
      height: '96px',
      paddingLeft: '24px',
      paddingTop: '40px',
      paddingBottom: '16px',
    });
    assert.deepEqual(state.title, {
      fontSize: '30px',
      fontWeight: '700',
      lineHeight: '36px',
    });
    assert.deepEqual(state.content, {
      paddingLeft: '16px',
      paddingRight: '16px',
      paddingBottom: '16px',
    });
    assert.equal(state.grid.display, 'grid');
    assert.equal(state.grid.gap, '8px');
    assert.equal(state.grid.columns.split(' ').length, 2);
    assert.match(state.card.borderRadius, /^\d+(?:\.\d+)?px$/);

    const evidencePath = process.env.CHIMERA_E2E_EVIDENCE_PATH;
    if (evidencePath) {
      fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
      await browser.saveScreenshot(evidencePath);
    }
  });
  it('opens the independent reference Updates page from About', async () => {
    await openMainRoute('/main/settings/about');
    const link = await $(
      '[data-slot="settings-card"] a[href="/main/settings/chimera/updates"]',
    );
    await link.waitForDisplayed({ timeout: 15_000 });
    await clickElement(link);
    const masonry = await $('[data-slot="updates-masonry"]');
    await masonry.waitForDisplayed({ timeout: 15_000 });
    for (const slot of [
      'about-update-card',
      'about-package-source-card',
      'about-update-preferences-card',
    ]) {
      await (
        await masonry.$(`[data-slot="${slot}"]`)
      ).waitForDisplayed({ timeout: 15_000 });
    }
    assert.equal(
      await masonry.$$('[data-slot="updates-masonry-item"]').length,
      3,
    );
    assert.equal(
      new URL(await browser.getUrl()).pathname,
      '/main/settings/chimera/updates',
    );
    const primary = await masonry.$(
      '[data-slot="about-update-primary-action"]',
    );
    await primary.waitForDisplayed({ timeout: 15_000 });
  });
});
