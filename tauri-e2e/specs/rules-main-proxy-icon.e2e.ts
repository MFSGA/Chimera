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

const profileName = `TDD Rules Icon ${Date.now()}`;
const groupName = 'TDD Square';
const targetPath = '/main/rules';
const rawSvg =
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><rect width="24" height="24" rx="2" fill="#ff4d4f"/></svg>';

const fixture = `mixed-port: 27891
allow-lan: false
mode: rule
log-level: silent
proxies:
  - name: TDD Node
    type: socks5
    server: 127.0.0.1
    port: 65535
proxy-groups:
  - name: ${groupName}
    type: select
    icon: '${rawSvg}'
    proxies:
      - TDD Node
      - DIRECT
rules:
  - MATCH,${groupName}
`;

type ProxiesResponse = {
  groups: Array<{ name: string; icon?: string | null }>;
};

type ProxyIconState = {
  itemFound: boolean;
  imageFound: boolean;
  imageComplete: boolean;
  imageSrc: string;
  imageClass: string;
  naturalWidth: number;
  naturalHeight: number;
};

async function waitForRuntimeProxyGroup(): Promise<void> {
  let lastObservedGroups = 'none';
  try {
    await browser.waitUntil(
      async () => {
        const proxies = await invoke<ProxiesResponse>('get_proxies');
        lastObservedGroups = JSON.stringify(
          proxies.groups.map(({ name, icon }) => ({ name, icon })),
        );
        const group = proxies.groups.find((item) => item.name === groupName);
        if (!group || group.icon != null) return false;
        const icons = await invoke<Record<string, string>>(
          'get_proxy_group_icons',
        );
        return icons[groupName] === rawSvg;
      },
      {
        timeout: 15_000,
        interval: 250,
        timeoutMsg:
          'The raw-SVG proxy group did not become active in the Clash runtime.',
      },
    );
  } catch (cause) {
    throw new Error(
      `The raw-SVG proxy group did not become active in the Clash runtime. Last groups: ${lastObservedGroups}`,
      { cause },
    );
  }
}

async function waitForProxyGroupIcon(): Promise<ProxyIconState> {
  let lastObserved = 'not observed';
  const readState = () =>
    browser.execute((expectedGroup) => {
      const sidebar = document.querySelector<HTMLElement>(
        '[data-slot="navigation-sidebar"]',
      );
      const label = Array.from(
        sidebar?.querySelectorAll<HTMLElement>('*') ?? [],
      ).find((element) => element.textContent?.trim() === expectedGroup);
      const item = label?.closest('a');
      const image = item?.querySelector<HTMLImageElement>('img');

      return {
        itemFound: Boolean(item),
        imageFound: Boolean(image),
        imageComplete: image?.complete ?? false,
        imageSrc: image?.src ?? '',
        imageClass: image?.className ?? '',
        naturalWidth: image?.naturalWidth ?? 0,
        naturalHeight: image?.naturalHeight ?? 0,
      };
    }, groupName);

  try {
    await browser.waitUntil(
      async () => {
        const state = await readState();
        lastObserved = JSON.stringify(state);
        return (
          state.itemFound &&
          state.imageFound &&
          state.imageComplete &&
          state.naturalWidth > 0
        );
      },
      {
        timeout: 30_000,
        interval: 250,
        timeoutMsg: 'Rules proxy-group icon did not load.',
      },
    );
  } catch (cause) {
    throw new Error(
      `Rules proxy-group icon did not load. Last state: ${lastObserved}`,
      { cause },
    );
  }

  return readState();
}

describe('main rules proxy icon reference behavior', () => {
  let profileUid: string | undefined;
  let previousCurrent: string | null = null;
  let selectionMayHaveChanged = false;

  before(async () => {
    await browser.setWindowSize(1240, 638);
    await browser.execute(() => {
      localStorage.setItem(btoa('paraglide-language-cache'), 'zh-cn');
    });
    // Keep the existing main window's proxy query mounted on the old profile.
    // Activating the fixture must invalidate that cached snapshot in place.
    await openMainRoute(targetPath, { waitForNestedOutlets: false });

    const initial = await readProfiles();
    previousCurrent = initial.current ?? null;
    const created = await createProfile(
      localConfigProfileRequest(profileName),
      fixture,
    );
    profileUid = created.value;
    committedValue(created, 'local rules-icon Profile creation');
    const profiles = await readProfiles();
    profileUid ??= profiles.items.find(
      (item) => item.name === profileName,
    )?.uid;
    assert.ok(profileUid, 'The isolated proxy-icon profile was not created.');

    selectionMayHaveChanged = true;
    await appliedValue(
      await invoke('activate_profile', { uid: profileUid }),
      'rules-icon Profile activation',
      profileUid,
    );
    await waitForRuntimeProxyGroup();
    await browser.setWindowSize(1240, 638);
  });

  after(async () => {
    await runCleanupActions('main rules proxy-icon fixture', [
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

  // Contract: activating a test-owned typed local Profile makes its raw SVG
  // proxy-group icon visible through the runtime proxy API, then the main Rules
  // UI renders that icon without a page reload. Runtime response and loaded
  // image state are separate checks; stale Profile IPC or UI cache invalidation
  // fails the setup or test.
  it('renders raw SVG proxy-group icons without forcing the loaded image round', async () => {
    const state = await waitForProxyGroupIcon();

    const evidencePath = process.env.CHIMERA_E2E_EVIDENCE_PATH;
    if (evidencePath) {
      fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
      await browser.saveScreenshot(evidencePath);
    }

    assert.equal(state.itemFound, true, JSON.stringify(state, null, 2));
    assert.equal(state.imageFound, true, JSON.stringify(state, null, 2));
    assert.ok(state.naturalWidth > 0, JSON.stringify(state, null, 2));
    assert.ok(state.naturalHeight > 0, JSON.stringify(state, null, 2));
    assert.ok(
      state.imageSrc.startsWith('data:image/svg+xml;base64,'),
      JSON.stringify(state, null, 2),
    );
    assert.equal(
      state.imageClass.includes('rounded-full'),
      false,
      JSON.stringify(state, null, 2),
    );
  });
});
