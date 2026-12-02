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

  it('matches the ref title, full-width version hero, and help links', async () => {
    const card = await $('[data-slot="about-version-card"]');
    await card.waitForDisplayed({ timeout: 15_000 });

    const state = await browser.execute(() => {
      const titleSlots = Array.from(
        document.querySelectorAll<HTMLElement>('[data-slot="settings-title"]'),
      );
      const stickyTitle = titleSlots[0];
      const mainTitle = titleSlots[1];
      const visibleTitle = mainTitle?.querySelector<HTMLElement>('p');
      const versionCard = document.querySelector<HTMLElement>(
        '[data-slot="about-version-card"]',
      );
      const hero = versionCard?.querySelector<HTMLElement>(
        '[data-slot="about-version-hero"]',
      );
      const pageContent = versionCard?.parentElement;
      const help = pageContent?.querySelector<HTMLElement>(
        '[data-slot="about-help-links"]',
      );

      if (
        !stickyTitle ||
        !mainTitle ||
        !visibleTitle ||
        !versionCard ||
        !hero ||
        !help ||
        !pageContent
      ) {
        throw new Error('About settings reference DOM is incomplete.');
      }

      const stickyStyle = getComputedStyle(stickyTitle);
      const mainStyle = getComputedStyle(mainTitle);
      const titleStyle = getComputedStyle(visibleTitle);
      const heroStyle = getComputedStyle(hero);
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
        hero: {
          display: heroStyle.display,
          direction: heroStyle.flexDirection,
          alignItems: heroStyle.alignItems,
          gap: heroStyle.gap,
        },
        helpLinks: help.querySelectorAll('[data-slot="about-help-link"]')
          .length,
        fullWidth:
          Math.abs(
            versionCard.getBoundingClientRect().width -
              help.getBoundingClientRect().width,
          ) < 2,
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
    assert.deepEqual(state.hero, {
      display: 'flex',
      direction: 'column',
      alignItems: 'center',
      gap: '12px',
    });
    assert.equal(state.helpLinks, 3);
    assert.equal(state.fullWidth, true);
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
      '[data-slot="about-version-card"] a[href="/main/settings/chimera/updates"]',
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
