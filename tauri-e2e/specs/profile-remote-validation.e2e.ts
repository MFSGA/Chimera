import assert from 'node:assert/strict';
import { clickElement, displayedElement } from './interaction.js';
import { ensureMainWindow, openMainRoute } from './main-window.js';

// See docs/testing/contracts/profile-remote-validation.md.
const importToggle = '[data-slot="profile-import-toggle"]';
const profilesPath = '/main/profiles/profile';

type ProfilesResponse = {
  items: Array<{ uid: string }>;
};

async function readProfileIds(): Promise<string[]> {
  return browser.execute(async () => {
    const internals = (
      window as typeof window & {
        __TAURI_INTERNALS__: {
          invoke: <T>(command: string) => Promise<T>;
        };
      }
    ).__TAURI_INTERNALS__;
    const profiles = await internals.invoke<ProfilesResponse>('get_profiles');
    return profiles.items.map((item) => item.uid).sort();
  });
}

async function openRemoteProfileForm() {
  // Clear any previous import action before waiting for the final route.
  const currentUrl = new URL(await browser.getUrl());
  currentUrl.pathname = profilesPath;
  currentUrl.search = '';
  await browser.url(currentUrl.href);
  await openMainRoute(profilesPath);

  // A plain $ lookup can predate the mounted trigger and leave pointerMove
  // without a WebDriver element id even after waitForDisplayed succeeds.
  await clickElement(await displayedElement(importToggle));
  await clickElement(
    await displayedElement('[data-slot="profile-import-remote-action"]'),
  );

  const urlInput = await displayedElement(
    '[data-slot="create-profile-modal"] input[name="url"]',
  );
  await urlInput.waitForDisplayed({ timeout: 15_000 });
  return urlInput;
}

async function expectProfileIds(expected: string[]) {
  assert.deepEqual(await readProfileIds(), expected);
}

describe('Chimera remote profile validation', () => {
  let originalSize: { width: number; height: number } | undefined;
  before(async () => {
    await ensureMainWindow();
    originalSize = await browser.getWindowSize();
    await browser.setWindowSize(1240, 638);
  });

  after(async () => {
    if (originalSize) {
      await browser.setWindowSize(originalSize.width, originalSize.height);
    }
  });

  // Contract: with the main Profile list loaded, choosing remote import and
  // submitting an empty URL must expose field validation without changing the
  // Profile UID set, including after reload. The selector assertions fail if
  // the import menu cannot be opened or validation is removed.
  it('rejects an empty remote URL and keeps profile IDs unchanged after reload', async () => {
    const urlInput = await openRemoteProfileForm();
    const initialProfileIds = await readProfileIds();
    await urlInput.setValue('');

    const okButton = await displayedElement(
      '[data-slot="create-profile-submit"]',
    );
    await okButton.waitForClickable({ timeout: 15_000 });
    await okButton.click();

    await browser.waitUntil(
      async () => (await urlInput.getAttribute('aria-invalid')) === 'true',
      {
        timeout: 15_000,
        timeoutMsg: 'The empty subscription URL was not marked invalid.',
      },
    );
    assert.equal(await urlInput.isDisplayed(), true);
    const feedback = await displayedElement(
      '[data-slot="create-profile-modal"] div:has(> input[name="url"]) + div',
    );
    assert.ok(
      (await feedback.getText()).trim(),
      'Expected a visible URL validation message.',
    );
    await expectProfileIds(initialProfileIds);

    const dialog = await displayedElement('[data-slot="create-profile-modal"]');
    const closeButton = await displayedElement(
      '[data-slot="create-profile-cancel"]',
    );
    await closeButton.click();
    await dialog.waitForDisplayed({ reverse: true, timeout: 15_000 });
    await displayedElement(importToggle);
    await expectProfileIds(initialProfileIds);

    const previousTimeOrigin = await browser.execute(
      () => performance.timeOrigin,
    );
    await browser.refresh();
    await browser.waitUntil(
      async () =>
        browser.execute(
          (previous) =>
            document.readyState === 'complete' &&
            performance.timeOrigin !== previous,
          previousTimeOrigin,
        ),
      {
        timeout: 15_000,
        timeoutMsg: 'The profiles page did not load a new document.',
      },
    );
    await displayedElement(importToggle);
    assert.equal(new URL(await browser.getUrl()).pathname, profilesPath);
    await expectProfileIds(initialProfileIds);
  });
});
