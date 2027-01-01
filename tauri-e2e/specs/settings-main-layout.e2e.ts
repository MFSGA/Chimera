import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { Key } from 'webdriverio';
import { clickElement, displayedElement } from './interaction.js';
import { ensureMainWindow, openMainRoute } from './main-window.js';

// See docs/testing/contracts/settings-navigation.md.
const expectedGroups = [
  ['system/proxy', 'system/service'],
  [
    'clash/core-manager',
    'clash/core',
    'clash/network',
    'clash/dns',
    'clash/control',
    'clash/runtime',
  ],
  [
    'chimera/interface',
    'chimera/tray',
    'chimera/widget',
    'chimera/shortcuts',
    'chimera/logs',
    'chimera/remote-access',
    'chimera/integrations',
    'chimera/public-ip',
    'chimera',
    'debug',
  ],
  ['chimera/updates', 'about'],
].map((group) => group.map((route) => `/main/settings/${route}`));

const targetPath = '/main/settings/system/proxy';
type ThemeMode = 'light' | 'dark' | 'system';

let originalThemeMode: ThemeMode = 'system';
let themeModeOverrideInstalled = false;

async function readThemeMode(): Promise<ThemeMode> {
  return browser.execute(async () => {
    const internals = (
      window as Window & {
        __TAURI_INTERNALS__?: {
          invoke: <T>(command: string) => Promise<T>;
        };
      }
    ).__TAURI_INTERNALS__;
    if (!internals) throw new Error('Tauri page internals are unavailable.');
    const config = await internals.invoke<{ theme_mode?: ThemeMode }>(
      'get_verge_config',
    );
    return config.theme_mode ?? 'system';
  });
}

async function writeThemeMode(themeMode: ThemeMode) {
  await browser.execute(async (mode) => {
    const internals = (
      window as Window & {
        __TAURI_INTERNALS__?: {
          invoke: <T>(
            command: string,
            args?: Record<string, unknown>,
          ) => Promise<T>;
        };
      }
    ).__TAURI_INTERNALS__;
    if (!internals) throw new Error('Tauri page internals are unavailable.');
    await internals.invoke<null>('patch_verge_config', {
      payload: { theme_mode: mode },
    });
  }, themeMode);
}

async function openSettingsSection(href: string) {
  const link = await displayedElement(
    `[data-slot="settings-sidebar-scroll-area"] a[href="${href}"]`,
  );
  await link.click();
  await waitForActiveSettingsLink(href);
  return (slot: string) =>
    displayedElement(`[data-slot="${slot}"]`, 15_000, href);
}

async function waitForActiveSettingsLink(href: string) {
  try {
    await browser.waitUntil(
      async () =>
        browser.execute((target) => {
          const link = Array.from(
            document.querySelectorAll<HTMLElement>(
              '[data-slot="settings-sidebar-scroll-area"] a',
            ),
          ).find(
            (candidate) =>
              candidate.getAttribute('href') === target &&
              candidate.getClientRects().length > 0 &&
              candidate.getAttribute('data-active') === 'true' &&
              candidate.getAttribute('aria-current') === 'page',
          );
          return location.pathname === target && link !== undefined;
        }, href),
      { timeout: 15_000 },
    );
  } catch (error) {
    const state = await browser.execute(() => ({
      pathname: location.pathname,
      href: location.href,
      links: Array.from(
        document.querySelectorAll<HTMLElement>(
          '[data-slot="settings-sidebar-scroll-area"] a',
        ),
      )
        .filter((link) => link.getClientRects().length > 0)
        .map((link) => ({
          href: link.getAttribute('href'),
          active: link.getAttribute('data-active'),
          current: link.getAttribute('aria-current'),
        })),
    }));
    throw new Error(
      `The visible settings link did not become active: ${href}; state=${JSON.stringify(state)}`,
      { cause: error },
    );
  }
}

describe('main settings reference layout', () => {
  let originalWindowSize: { width: number; height: number } | undefined;
  let originalLanguage: string | null | undefined;

  before(async () => {
    await ensureMainWindow();
    originalWindowSize = await browser.getWindowSize();
    originalLanguage = await browser.execute(() =>
      localStorage.getItem(btoa('paraglide-language-cache')),
    );
    await browser.setWindowSize(1240, 638);
    await browser.execute(() => {
      localStorage.setItem(btoa('paraglide-language-cache'), 'zh-cn');
    });
    await openMainRoute(targetPath);
    originalThemeMode = await readThemeMode();
    await writeThemeMode('light');
    themeModeOverrideInstalled = true;
    await browser.waitUntil(
      async () =>
        browser.execute(() =>
          document.documentElement.classList.contains('light'),
        ),
      {
        timeout: 15_000,
        timeoutMsg: 'The settings layout did not enter light theme.',
      },
    );
    await browser.execute(async () => {
      await document.fonts.ready;
    });
  });

  after(async () => {
    const cleanupErrors: Error[] = [];
    const attemptCleanup = async (
      label: string,
      cleanup: () => Promise<void>,
    ) => {
      try {
        await cleanup();
      } catch (error) {
        cleanupErrors.push(new Error(`Failed to ${label}.`, { cause: error }));
      }
    };

    await attemptCleanup('focus the main window', ensureMainWindow);
    if (themeModeOverrideInstalled) {
      await attemptCleanup('restore the original theme', async () => {
        await writeThemeMode(originalThemeMode);
        await browser.waitUntil(
          async () =>
            browser.execute((mode) => {
              const theme =
                mode === 'system'
                  ? window.matchMedia('(prefers-color-scheme: dark)').matches
                    ? 'dark'
                    : 'light'
                  : mode;
              return document.documentElement.classList.contains(theme);
            }, originalThemeMode),
          {
            timeout: 15_000,
            timeoutMsg: 'The original settings theme was not restored.',
          },
        );
      });
    }
    const language = originalLanguage;
    if (language !== undefined) {
      await attemptCleanup('restore the original language', async () => {
        await browser.execute((language) => {
          const key = btoa('paraglide-language-cache');
          if (language === null) localStorage.removeItem(key);
          else localStorage.setItem(key, language);
        }, language);
      });
    }
    const windowSize = originalWindowSize;
    if (windowSize) {
      await attemptCleanup('restore the original window size', async () => {
        await browser.setWindowSize(windowSize.width, windowSize.height);
        assert.deepEqual(await browser.getWindowSize(), windowSize);
      });
    }
    if (cleanupErrors.length) {
      throw new AggregateError(
        cleanupErrors,
        'Settings layout cleanup failed.',
      );
    }
  });

  it('renders grouped reference navigation and retains the full-height content layout', async () => {
    await waitForActiveSettingsLink(targetPath);

    const state = await browser.execute(() => {
      const proxyLink =
        Array.from(
          document.querySelectorAll<HTMLElement>(
            '[data-slot="settings-sidebar-scroll-area"] a[href="/main/settings/system/proxy"]',
          ),
        ).find(
          (link) =>
            link.getClientRects().length > 0 &&
            link.getAttribute('data-active') === 'true' &&
            link.getAttribute('aria-current') === 'page',
        ) ?? null;
      const container =
        proxyLink?.closest<HTMLElement>('[data-slot="settings-container"]') ??
        null;
      const sidebar =
        container?.querySelector<HTMLElement>(
          '[data-slot="settings-sidebar-scroll-area"]',
        ) ?? null;
      const content =
        container?.querySelector<HTMLElement>(
          '[data-slot="settings-content"]',
        ) ?? null;
      const animatedOutlet = content?.firstElementChild as HTMLElement | null;
      const routeContent =
        animatedOutlet?.firstElementChild as HTMLElement | null;
      const nav = sidebar?.querySelector<HTMLElement>(
        '[data-slot="navigation-list"]',
      );
      const rect = (element: HTMLElement | null) => {
        if (!element) return null;
        const bounds = element.getBoundingClientRect();
        return {
          x: Math.round(bounds.x),
          y: Math.round(bounds.y),
          width: Math.round(bounds.width),
          height: Math.round(bounds.height),
        };
      };

      return {
        viewport: { width: innerWidth, height: innerHeight },
        container: rect(container),
        sidebar: rect(sidebar),
        content: rect(content),
        animatedOutlet: rect(animatedOutlet),
        routeContent: rect(routeContent),
        outletDisplay:
          animatedOutlet && getComputedStyle(animatedOutlet).display,
        outletDirection:
          animatedOutlet && getComputedStyle(animatedOutlet).flexDirection,
        outletGrow: animatedOutlet && getComputedStyle(animatedOutlet).flexGrow,
        navigation: rect(nav ?? null),
        navigationGroups: Array.from(
          nav?.querySelectorAll('[data-slot="navigation-list-group"]') ?? [],
          (group) =>
            Array.from(
              group.querySelectorAll('[data-slot="navigation-list-item"]'),
              (item) => item.getAttribute('href'),
            ),
        ),
        navigationItems:
          nav?.querySelectorAll('[data-slot="navigation-list-item"]').length ??
          0,
        proxyLink: rect(proxyLink ?? null),
        proxyActive: proxyLink?.getAttribute('data-active'),
        proxyCurrent: proxyLink?.getAttribute('aria-current'),
      };
    });

    assert.ok(state.viewport.width >= 1200, JSON.stringify(state));
    assert.ok(state.viewport.height >= 600, JSON.stringify(state));
    assert.ok(
      state.container && state.sidebar && state.content,
      JSON.stringify(state),
    );
    assert.ok(state.navigation && state.proxyLink, JSON.stringify(state));
    assert.deepEqual(state.navigationGroups, expectedGroups);
    assert.equal(
      state.navigationItems,
      expectedGroups.flat().length,
      JSON.stringify(state),
    );
    assert.equal(state.proxyActive, 'true', JSON.stringify(state));
    assert.equal(state.proxyCurrent, 'page', JSON.stringify(state));
    assert.equal(state.outletDisplay, 'flex', JSON.stringify(state));
    assert.equal(state.outletDirection, 'column', JSON.stringify(state));
    assert.equal(state.outletGrow, '1', JSON.stringify(state));
    assert.ok(
      (state.animatedOutlet?.height ?? 0) >= (state.container?.height ?? 0) - 2,
      JSON.stringify(state),
    );
    assert.ok(state.routeContent, JSON.stringify(state));

    const evidencePath = process.env.CHIMERA_E2E_EVIDENCE_PATH;
    if (evidencePath) {
      fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
      await browser.saveScreenshot(evidencePath);
    }
  });

  it('navigates from proxy settings to service settings and back through visible links', async () => {
    const service = await openSettingsSection('/main/settings/system/service');
    await service('system-launch-container');

    const proxy = await openSettingsSection('/main/settings/system/proxy');
    await proxy('proxy-mode-container');
  });

  it('opens the reference control-channel settings through the sidebar', async () => {
    const section = await openSettingsSection('/main/settings/clash/control');

    for (const slot of [
      'control-channel-settings-container',
      'control-channel-selector-card',
      'disable-http-controller-card',
      'external-controller-settings-container',
    ]) {
      await section(slot);
    }

    assert.equal(
      new URL(await browser.getUrl()).pathname,
      '/main/settings/clash/control',
    );
  });

  it('opens network settings and displays the existing port controls', async () => {
    const section = await openSettingsSection('/main/settings/clash/network');

    await section('port-settings-container');
    for (const slot of [
      'mixed-port-config-card',
      'socks_port-config-card',
      'http_port-config-card',
      'tun-settings-container',
    ]) {
      await section(slot);
    }

    assert.equal(
      new URL(await browser.getUrl()).pathname,
      '/main/settings/clash/network',
    );
  });

  it('opens the tray and window settings from the new reference navigation', async () => {
    const section = await openSettingsSection('/main/settings/chimera/tray');

    await section('tray-settings-container');
    await section('window-settings-container');

    assert.equal(
      new URL(await browser.getUrl()).pathname,
      '/main/settings/chimera/tray',
    );
  });

  it('opens the reference log settings and exposes labeled storage inputs and presets', async () => {
    const section = await openSettingsSection('/main/settings/chimera/logs');
    for (const slot of [
      'app-log-settings-container',
      'core-log-settings-container',
      'traffic-settings-container',
      'log-file-config-card',
      'core-log-compression-selector',
    ]) {
      await section(slot);
    }
    const storage = await section('core-log-settings-container');
    const inputs = await storage.$$('input[role="combobox"]');
    assert.equal(await inputs.length, 2);
    const labels = ['内核日志轮转大小', '内核日志存储上限'];
    const values: number[] = [];
    for (const [index, label] of labels.entries()) {
      const input = inputs[index];
      await input.waitForDisplayed();
      await input.waitForEnabled();
      assert.equal(await input.getAttribute('aria-label'), label);
      const value = await input.getValue();
      assert.match(value, /^\d+$/);
      values.push(Number(value));
    }
    assert.ok(values[0] >= 4);
    assert.ok(values[1] >= 2 * values[0]);

    const toggle = await storage.$('[data-slot="input-select-toggle"]');
    await clickElement(toggle);
    const presets = await displayedElement(
      '[data-slot="input-select-content"]',
    );
    const options = await presets.$$('[data-slot="input-select-option"]');
    const sizes = await options.map(async (option) =>
      (await option.getText()).trim(),
    );
    assert.ok(
      sizes.some((size) => /^16\s+MiB(?:\s*默认)?$/.test(size)),
      JSON.stringify(sizes),
    );
    await browser.keys(Key.Escape);
    await presets.waitForDisplayed({ reverse: true });
  });

  for (const [route, title, slot] of [
    ['remote-access', '远程访问', 'remote-access-server-container'],
    ['integrations', '集成', 'integrations-cli-section'],
  ] as const) {
    it(`opens desktop ${route} settings from the sidebar`, async () => {
      const href = `/main/settings/chimera/${route}`;
      assert.notEqual(new URL(await browser.getUrl()).pathname, href);
      const section = await openSettingsSection(href);
      await section(slot);
      await browser.waitUntil(
        async () => {
          for (const heading of await $$(
            '[data-slot="settings-title"][data-show-title="true"] p',
          )) {
            if (
              (await heading.isDisplayed()) &&
              (await heading.getText()) === title
            ) {
              return true;
            }
          }
          return false;
        },
        {
          timeout: 15_000,
          timeoutMsg: `Missing visible settings title: ${title}`,
        },
      );
    });
  }

  it('opens public IP settings while retaining the original controls', async () => {
    const section = await openSettingsSection(
      '/main/settings/chimera/public-ip',
    );

    await section('public-ip-settings');

    assert.equal(
      new URL(await browser.getUrl()).pathname,
      '/main/settings/chimera/public-ip',
    );
  });
});
