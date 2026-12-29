import assert from 'node:assert/strict';
import { captureFailure } from '../failure-evidence.ts';
import { clickStableElement, displayedElement } from './interaction.js';
import { openMainRoute } from './main-window.js';
import { invoke, withCleanup } from './profile-fixtures.js';
import { markE2eStep } from './step-diagnostics.js';

const settingsPath = '/main/settings/chimera';
const settingSelector =
  '[data-slot="lighten-animation-effects-switch"] [role="switch"]';

async function openSettings() {
  markE2eStep('animation', 'open Chimera settings route');
  await openMainRoute(settingsPath);
}

async function readPersistedValue() {
  const config = await invoke<{ lighten_animation_effects: boolean }>(
    'get_app_config',
  );
  assert.equal(typeof config.lighten_animation_effects, 'boolean');
  return config.lighten_animation_effects;
}

function switchWithValue(checked: boolean) {
  return `${settingSelector}[aria-checked="${checked}"]`;
}

async function verifySetting(expected: boolean) {
  markE2eStep('animation', 'verify visible setting switch');
  const toggle = await displayedElement(
    switchWithValue(expected),
    15_000,
    settingsPath,
  );
  assert.equal(await toggle.getAttribute('aria-checked'), String(expected));
  assert.equal(await readPersistedValue(), expected);
  const legacy = await invoke<{ lighten_animation_effects?: boolean | null }>(
    'get_verge_config',
  );
  assert.equal(Boolean(legacy.lighten_animation_effects), expected);
}

async function changeSetting(current: boolean) {
  markE2eStep('animation', 'click visible setting switch');
  const selector = switchWithValue(current);
  const toggle = await displayedElement(selector, 15_000, settingsPath);
  // Re-resolve after scrolling. Press only once, with the original value,
  // when the visible switch is the stable target under the pointer.
  await clickStableElement(toggle, selector);
  await verifySetting(!current);
}

async function verifyAfterNavigation(expected: boolean) {
  markE2eStep('animation', 'navigate away to dashboard');
  await openMainRoute('/main/dashboard');
  await openSettings();
  await verifySetting(expected);
}

// In an isolated profile, change the visible switch once and return to the
// route. The UI and both configuration views must agree before and after
// restoration. This covers route navigation, not a cold restart.
describe('Chimera lighten-animation preference', () => {
  it('persists the setting and restores the original value', async () => {
    await openSettings();
    markE2eStep('animation', 'read initial setting');
    const original = await readPersistedValue();
    await verifySetting(original);

    await withCleanup('lighten-animation preference', async (defer) => {
      defer('restore original setting', async () => {
        markE2eStep('animation', 'restore original setting');
        await openSettings();
        const current = await readPersistedValue();
        if (current !== original) await changeSetting(current);
        else await verifySetting(original);
        await verifyAfterNavigation(original);
      });

      try {
        markE2eStep('animation', 'apply alternate setting');
        await changeSetting(original);
        await verifyAfterNavigation(!original);
      } catch (error) {
        await captureFailure(
          process.env.CHIMERA_E2E_ARTIFACT_DIR,
          'before-restore-lighten-animation',
          error,
        );
        throw error;
      }
    });
  });
});
