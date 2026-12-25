import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import type { MutationOutcome } from '../../frontend/interface/src/ipc/bindings.js';
import { readAppMessageCatalog, xpathLiteral } from './app-message-catalog.js';
import {
  appliedValue,
  committedValue,
  createProfile,
  invoke,
  localConfigProfileRequest,
  readProfiles,
  runCleanupActions,
} from './profile-fixtures.js';

const profileName = `Main Detail Ref Profile ${Date.now()}`;

type ProfilesResponse = {
  current: string | null;
  items: Array<{ name: string; uid: string }>;
};

async function openMainWindow() {
  await invoke('create_main_window');
  await browser.waitUntil(
    async () => (await browser.getWindowHandles()).includes('main'),
    { timeout: 15_000, timeoutMsg: 'The main window was not created.' },
  );
  await browser.switchToWindow('main');
}

async function getActiveClickableElement(selector: string) {
  await browser.waitUntil(async () => await $(selector).isClickable(), {
    timeout: 15_000,
    timeoutMsg: `No active clickable element matched ${selector}.`,
  });
  return $(selector);
}

async function waitForVisibleText(selector: string, expected: string) {
  let observed: string | undefined;
  await browser.waitUntil(
    async () => {
      const item = await $(selector);
      observed = (await item.isDisplayed()) ? await item.getText() : undefined;
      return observed === expected;
    },
    {
      timeout: 15_000,
      timeoutMsg: () =>
        `Expected ${selector} to show ${expected}, observed ${observed}`,
    },
  );
}

describe('main profile detail reference editors', () => {
  let profileUid: string | undefined;
  let previousCurrent: string | null = null;
  let selectionCaptured = false;

  before(async () => {
    await browser.setWindowSize(1240, 638);

    previousCurrent = (await readProfiles()).current ?? null;
    selectionCaptured = true;

    const created = await createProfile(
      localConfigProfileRequest(profileName),
      'mixed-port: 27890\nmode: rule\n',
    );
    profileUid = created.value;

    const profiles = await invoke<ProfilesResponse>('get_profiles');
    assert.ok(
      profiles.items.some((item) => item.uid === profileUid),
      'The isolated detail profile was not persisted.',
    );

    await openMainWindow();
    await browser.setWindowSize(1240, 638);

    const appHeader = await $('[data-slot="app-header"]');
    await appHeader.waitForDisplayed({ timeout: 15_000 });

    const detailPath = `/main/profiles/profile/detail/${profileUid}`;
    await browser.execute((target) => {
      history.pushState({}, '', target);
      window.dispatchEvent(new PopStateEvent('popstate'));
    }, detailPath);

    await browser.waitUntil(
      async () =>
        browser.execute(
          (expected) =>
            location.pathname === expected &&
            Boolean(document.querySelector('[data-slot="profile-detail"]')),
          detailPath,
        ),
      {
        timeout: 30_000,
        timeoutMsg: 'The main profile detail route did not render.',
      },
    );
  });

  after(async () => {
    const uid =
      profileUid ??
      (await invoke<ProfilesResponse>('get_profiles')).items.find(
        (item) => item.name === profileName,
      )?.uid;
    if (!uid) return;
    const cleanupActions = [
      {
        label: 'restore the original Profile selection',
        run: async () => {
          if (!selectionCaptured) return;
          const profiles = await readProfiles();
          if (
            (profiles.current ?? null) !== uid ||
            (profiles.current ?? null) === previousCurrent
          ) {
            return;
          }
          await appliedValue(
            await invoke<MutationOutcome<null>>('activate_profile', {
              uid: previousCurrent,
            }),
            'Profile selection restoration',
            previousCurrent,
          );
          await browser.waitUntil(
            async () =>
              ((await readProfiles()).current ?? null) === previousCurrent,
            {
              timeout: 30_000,
              timeoutMsg: 'The original Profile selection was not restored.',
            },
          );
        },
      },
      {
        label: 'delete the detail test Profile',
        run: async () => {
          const profiles = await readProfiles();
          assert.notEqual(
            profiles.current,
            uid,
            'The detail test Profile is active and cannot be deleted safely.',
          );
          committedValue(
            await invoke<MutationOutcome<null>>('delete_profile', { uid }),
            'Detail test Profile deletion',
          );
          await browser.waitUntil(
            async () =>
              !(await readProfiles()).items.some((item) => item.uid === uid),
            {
              timeout: 30_000,
              timeoutMsg: 'The detail test Profile was not removed.',
            },
          );
        },
      },
    ];
    await runCleanupActions('main profile detail spec', cleanupActions);
  });

  // See docs/testing/contracts/profile-lifecycle.md. Commit a new name, then
  // reopen and submit invalid metadata. Both the mounted header and the same
  // UID in the profile document must retain the last accepted value.
  it('saves a name and retains it after invalid input in the ref field wrapper', async () => {
    const headerSelector = '[data-slot="profile-detail-header"] h1';
    await waitForVisibleText(headerSelector, profileName);
    const editorSelector = '[data-slot="profile-name-edit"]';
    const dialogSelector = '[data-slot="profile-field-dialog"]';
    await (await getActiveClickableElement(editorSelector)).click();
    const draft = await getActiveClickableElement(dialogSelector + ' input');
    assert.equal(await draft.getValue(), profileName);
    const renamed = 'Renamed ' + Date.now();
    await draft.setValue(renamed);
    assert.equal(await draft.getValue(), renamed);
    const messages = await readAppMessageCatalog();
    const saveLabel = messages.common_save;
    const nameError = messages.profile_create_config_name_required;
    assert.ok(typeof saveLabel === 'string' && saveLabel.length > 0);
    assert.ok(typeof nameError === 'string' && nameError.length > 0);
    const saveSelector = `//*[@data-slot="profile-field-dialog"]//button[normalize-space(.)=${xpathLiteral(saveLabel)}]`;
    await (await getActiveClickableElement(saveSelector)).click();

    let observed: unknown;
    await browser.waitUntil(
      async () => {
        const stored = (await readProfiles()).items.find(
          (item) => item.uid === profileUid,
        )?.name;
        const title = await $(headerSelector).getText();
        const editing = await $(dialogSelector).isExisting();
        observed = { stored, title, editing };
        return !editing && title === renamed && stored === renamed;
      },
      {
        timeout: 15_000,
        timeoutMsg: () =>
          `Expected profile name ${renamed}, observed ${JSON.stringify(observed)}`,
      },
    );

    await (await getActiveClickableElement(editorSelector)).click();
    const input = await getActiveClickableElement(dialogSelector + ' input');
    assert.equal(await input.getValue(), renamed);
    await input.setValue('');
    await (await getActiveClickableElement(saveSelector)).click();

    await waitForVisibleText(dialogSelector + ' .text-error', nameError);
    const modal = await $('[data-slot="modal-content"]');

    await browser.waitUntil(
      async () =>
        browser.execute(() => {
          const modalContent = document.querySelector<HTMLElement>(
            '[data-slot="modal-content"]',
          );
          const card = modalContent?.querySelector<HTMLElement>(
            '[data-slot="profile-field-dialog"]',
          );
          const error = modalContent?.querySelector<HTMLElement>('.text-error');
          if (!modalContent || !card || !error) return false;
          const style = getComputedStyle(error);
          return (
            card.getBoundingClientRect().width === 384 &&
            error.getBoundingClientRect().height > 0 &&
            style.overflow === 'hidden' &&
            Number(style.opacity) === 1
          );
        }),
      {
        timeout: 5_000,
        timeoutMsg: 'The profile validation field animation did not settle.',
      },
    );

    const card = await modal.$('[data-slot="profile-field-dialog"]');
    const error = await modal.$('.text-error');
    const cardWidth = await card.getCSSProperty('width');
    const errorHeight = await error.getSize('height');
    const errorOverflow = await error.getCSSProperty('overflow');
    const errorOpacity = await error.getCSSProperty('opacity');
    const state = await browser.execute(() => ({
      viewport: { width: innerWidth, height: innerHeight },
      wrapperClass:
        document
          .querySelector<HTMLElement>('[data-slot="modal-content"] input')
          ?.parentElement?.parentElement?.getAttribute('class') ?? '',
    }));

    assert.ok(state.viewport.width >= 1200, JSON.stringify(state, null, 2));
    assert.ok(state.viewport.height >= 600, JSON.stringify(state, null, 2));
    assert.equal(cardWidth.value, '384px');
    assert.match(state.wrapperClass, /space-y-2/);
    assert.ok(
      errorHeight > 0,
      `Expected visible error height, got ${errorHeight}`,
    );
    assert.equal(errorOverflow.value, 'hidden');
    assert.equal(errorOpacity.value, 1);
    const profiles = await invoke<ProfilesResponse>('get_profiles');
    assert.equal(
      profiles.items.find((item) => item.uid === profileUid)?.name,
      renamed,
      'Invalid metadata must not replace the persisted Profile name.',
    );

    assert.equal(await $(headerSelector).getText(), renamed);
    const evidencePath = process.env.CHIMERA_E2E_EVIDENCE_PATH;
    if (evidencePath) {
      fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
      await browser.saveScreenshot(evidencePath);
    }
  });
});
