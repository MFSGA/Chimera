import assert from 'node:assert/strict';
import { openMainRoute } from './main-window.js';

async function assertConnectSourcesAreAvailable(windowName: string) {
  const result = await browser.execute(async () => {
    const readResponse = async (url: string, mode?: RequestMode) => {
      try {
        const response = await fetch(url, {
          cache: 'no-store',
          mode,
          signal: AbortSignal.timeout(5_000),
        });
        return {
          status: response.status,
          ok: response.ok,
          type: response.type,
          body: (await response.text()).slice(0, 80),
        };
      } catch (error) {
        return { error: String(error) };
      }
    };

    return {
      sameOrigin: await readResponse(window.location.href),
      data: await readResponse('data:text/plain,chimera-csp-probe', 'no-cors'),
    };
  });

  if ('error' in result.sameOrigin) {
    assert.fail(
      `${windowName} same-origin request was blocked: ${result.sameOrigin.error}`,
    );
  }
  assert.equal(result.sameOrigin.ok, true);
  if ('error' in result.data) {
    assert.fail(
      `${windowName} data URL request was blocked: ${result.data.error}`,
    );
  }
  if (result.data.type === 'opaque') {
    assert.equal(result.data.ok, false);
    assert.equal(result.data.status, 0);
    assert.equal(result.data.body, '');
  } else {
    assert.equal(result.data.type, 'basic');
    assert.equal(result.data.ok, true);
    assert.equal(result.data.status, 200);
    assert.equal(result.data.body, 'chimera-csp-probe');
  }
}

describe('Chimera desktop smoke test', () => {
  before(async () => {
    await browser.waitUntil(
      // The toast viewport mounts before the route and can be the only
      // child of #root. Wait for the visible control used by this flow.
      async () =>
        (await $('[data-testid="sidebar-route-settings"]').isDisplayed()) &&
        browser.execute(() => {
          const root = document.getElementById('root');
          return (
            document.readyState === 'complete' &&
            (root?.childElementCount ?? 0) > 0 &&
            (root?.innerText.trim().length ?? 0) > 0
          );
        }),
      { timeout: 30_000, timeoutMsg: 'The Chimera frontend did not render.' },
    );
  });

  it('loads the bundled frontend', async () => {
    const state = await browser.execute(() => ({
      href: window.location.href,
      title: document.title,
      rootExists: document.getElementById('root') !== null,
    }));

    const url = new URL(state.href);
    const expectedHostname =
      process.platform === 'darwin' ? 'localhost' : 'tauri.localhost';
    assert.equal(url.hostname, expectedHostname);
    assert.notEqual(url.protocol, 'chrome-error:');
    assert.equal(state.title, 'Clash Chimera');
    assert.equal(state.rootExists, true);
  });

  it('renders application content', async () => {
    const state = await browser.execute(() => ({
      rootChildCount: document.getElementById('root')?.childElementCount ?? 0,
      bodyText: document.body?.innerText.trim() ?? '',
    }));

    assert.ok(state.rootChildCount > 0);
    assert.ok(state.bodyText.length > 0);
  });

  it('loads the bundled country flag emoji font', async () => {
    const state = await browser.execute(async () => {
      const flag = String.fromCodePoint(0x1f1fa, 0x1f1f8);
      const family = 'Color Emoji Flags';
      const registeredFamilies = Array.from(document.fonts).map(
        (font) => font.family,
      );

      await document.fonts.load(`48px "${family}"`, flag);

      return {
        isRegistered: registeredFamilies.includes(family),
        isLoaded: document.fonts.check(`48px "${family}"`, flag),
      };
    });

    assert.equal(state.isRegistered, true);
    assert.equal(state.isLoaded, true);
  });

  it('navigates from the sidebar to settings', async () => {
    // Update checks can open a legitimate blocking dialog on startup.
    // Dismiss it via its visible button, never by changing app state or DOM.
    const updaterClose = await $('[data-testid="updater-dialog-close"]');
    if (await updaterClose.isExisting()) {
      await updaterClose.waitForClickable({ timeout: 15_000 });
      await updaterClose.click();
      await updaterClose.waitForDisplayed({
        reverse: true,
        timeout: 15_000,
      });
    }

    const settings = await $('[data-testid="sidebar-route-settings"]');
    await settings.waitForClickable({ timeout: 15_000 });
    await settings.click();
    await browser.waitUntil(
      async () =>
        browser.execute(() => window.location.pathname === '/settings'),
      { timeout: 15_000, timeoutMsg: 'Settings navigation did not complete.' },
    );
  });

  // Contract: from each supported desktop window, same-origin fetch is readable
  // and a data: no-cors fetch resolves, whether this WebView exposes its
  // readable payload or an opaque response. The prior policy
  // blocked data: requests; bundled non-macOS WebViews also need 'self'.
  it('allows same-origin and data URL fetches in both desktop windows', async () => {
    await browser.switchToWindow('legacy');
    await assertConnectSourcesAreAvailable('Legacy');

    // This contract checks fetch access, not rendered layout; WebKit may pause
    // route animations while the test-created main window is hidden.
    await openMainRoute('/main/dashboard', { waitForRouteAnimation: false });
    await assertConnectSourcesAreAvailable('Main');
  });
});
