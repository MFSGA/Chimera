import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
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

const profileName = `TDD Cache Icon Profile ${Date.now()}`;
const groupName = 'TDD Icon Group';
const iconUrl = 'https://example.com/chimera-cache-icon.png';
const svgGroupName = 'TDD SVG Group';
const rawSvg =
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><rect width="24" height="24" rx="2" fill="#ff4d4f"/></svg>';
const fixture = `mixed-port: 27891
allow-lan: false
mode: rule
log-level: silent
tun:
  enable: false
proxies:
  - name: TDD Icon Node
    type: socks5
    server: 127.0.0.1
    port: 65535
proxy-groups:
  - name: ${groupName}
    type: select
    icon: ${iconUrl}
    proxies:
      - TDD Icon Node
      - DIRECT
  - name: ${svgGroupName}
    type: select
    icon: '${rawSvg}'
    proxies:
      - TDD Icon Node
      - DIRECT
rules:
  - DOMAIN-SUFFIX,example.com,${svgGroupName}
  - MATCH,${groupName}
`;

describe('main cached proxy icons', () => {
  let profileUid: string | undefined;
  let previousCurrent: string | null = null;
  let selectionMayHaveChanged = false;

  before(async () => {
    await browser.setWindowSize(1240, 638);
    const initial = await readProfiles();
    previousCurrent = initial.current ?? null;
    const created = await createProfile(
      localConfigProfileRequest(profileName),
      fixture,
    );
    profileUid = created.value;
    committedValue(created, 'local icon Profile creation');

    const profiles = await readProfiles();
    profileUid ??= profiles.items.find(
      (item) => item.name === profileName,
    )?.uid;
    assert.ok(profileUid, 'The isolated icon profile was not created.');

    selectionMayHaveChanged = true;
    await appliedValue(
      await invoke('activate_profile', { uid: profileUid }),
      'icon Profile activation',
      profileUid,
    );

    await browser.execute(() => {
      localStorage.setItem(btoa('paraglide-language-cache'), 'zh-cn');
    });
    await openMainRoute('/main/proxies');
    await browser.setWindowSize(1240, 638);
  });

  after(async () => {
    await runCleanupActions('main cached proxy icon fixture', [
      {
        label: 'restore Profile selection',
        run: async () => {
          if (!selectionMayHaveChanged) return;
          committedValue(
            await invoke('activate_profile', { uid: previousCurrent }),
            'Profile selection restoration',
          );
        },
      },
      {
        label: 'delete test Profile',
        run: async () => {
          const uid =
            profileUid ??
            (await readProfiles()).items.find(
              (item) => item.name === profileName,
            )?.uid;
          if (!uid) return;
          committedValue(
            await invoke('delete_profile', { uid }),
            'Profile deletion',
          );
        },
      },
    ]);
  });

  // Contract: after IPC setup creates and activates this run's local Profile,
  // the dedicated icon API exposes its remote icon URL and the main UI renders the
  // proxy group artwork via the desktop cache URI. API data and image loading
  // are independent evidence; a stale create-profile wire fails fixture setup.
  it('routes remote group artwork through the local icon cache', async () => {
    const proxies = await invoke<{
      groups: Array<{ name: string; icon?: string | null }>;
    }>('get_proxies');
    const apiGroup = proxies.groups.find((group) => group.name === groupName);

    assert.ok(apiGroup, 'The activated icon group is missing');
    assert.equal(
      apiGroup.icon ?? null,
      null,
      'Legacy proxy payload must redact icon URLs',
    );
    const icons = await invoke<Record<string, string>>('get_proxy_group_icons');
    assert.equal(icons[groupName], iconUrl);

    await browser.waitUntil(
      async () =>
        browser.execute(
          (expected) => document.body.innerText.includes(expected),
          groupName,
        ),
      {
        timeout: 30_000,
        timeoutMsg: 'The proxy group with remote artwork did not render.',
      },
    );

    // Tauri maps the custom scheme to a localhost HTTPS/HTTP origin on Windows.
    // Compare the decoded URL, not the platform-specific wire spelling.
    const readState = () =>
      browser.execute((expectedIconUrl) => {
        const images = Array.from(document.images);
        const image = images.find((item) => {
          const url = new URL(item.src, document.baseURI);
          return (
            (url.protocol === 'chimera-icons:' ||
              (['http:', 'https:'].includes(url.protocol) &&
                url.hostname === 'chimera-icons.localhost')) &&
            url.pathname === '/cached' &&
            url.searchParams.get('url') === expectedIconUrl
          );
        });
        return {
          imageSrc: image?.src ?? null,
          viewport: { width: innerWidth, height: innerHeight },
        };
      }, iconUrl);

    await browser.waitUntil(async () => Boolean((await readState()).imageSrc), {
      timeout: 15_000,
      timeoutMsg: 'The proxy group did not render the cached icon URI.',
    });
    const state = await readState();
    assert.ok(state.viewport.width >= 1200, JSON.stringify(state, null, 2));
    assert.ok(state.viewport.height >= 600, JSON.stringify(state, null, 2));
    assert.ok(state.imageSrc, JSON.stringify(state, null, 2));

    const evidencePath = process.env.CHIMERA_E2E_EVIDENCE_PATH;
    if (evidencePath) {
      fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
      await browser.saveScreenshot(evidencePath);
    }
  });

  it('keeps loaded Rules proxy artwork square like ref', async () => {
    await openMainRoute('/main/rules');

    let lastState = 'not observed';
    const readState = () =>
      browser.execute((expectedGroup) => {
        const sidebar = document.querySelector<HTMLElement>(
          '[data-slot="navigation-sidebar"]',
        );
        const link = Array.from(
          sidebar?.querySelectorAll<HTMLAnchorElement>('a') ?? [],
        ).find((candidate) => candidate.textContent?.trim() === expectedGroup);
        const image = link?.querySelector<HTMLImageElement>('img');

        return {
          imageFound: Boolean(image),
          imageSrc: image?.src ?? '',
          imageClass: image?.className ?? '',
          width: image?.getBoundingClientRect().width ?? 0,
          height: image?.getBoundingClientRect().height ?? 0,
        };
      }, svgGroupName);

    try {
      await browser.waitUntil(
        async () => {
          const state = await readState();
          lastState = JSON.stringify(state);
          return state.imageFound && state.width > 0 && state.height > 0;
        },
        {
          timeout: 30_000,
          interval: 250,
          timeoutMsg: 'Rules proxy artwork did not load in the sidebar.',
        },
      );
    } catch (cause) {
      throw new Error(
        `Rules proxy artwork did not load in the sidebar. Last state: ${lastState}`,
        { cause },
      );
    }

    const state = await readState();

    assert.equal(state.imageFound, true, JSON.stringify(state, null, 2));
    assert.ok(
      state.imageSrc.startsWith('data:image/svg+xml;base64,'),
      JSON.stringify(state, null, 2),
    );
    assert.equal(
      state.imageClass.includes('rounded-full'),
      false,
      JSON.stringify(state, null, 2),
    );
    assert.ok(
      Math.abs(state.width - 24) < 0.01,
      JSON.stringify(state, null, 2),
    );
    assert.ok(
      Math.abs(state.height - 24) < 0.01,
      JSON.stringify(state, null, 2),
    );
  });
});
