import assert from 'node:assert/strict';
import { Key } from 'webdriverio';
import { captureFailure } from '../failure-evidence.ts';
import { clickStableElement, displayedElement } from './interaction.js';
import { withCleanup } from './profile-fixtures.js';

// See docs/testing/contracts/core-log-storage.md. Only the two settings pages
// supply level names. The selected label must agree with the separate reader.
export async function exerciseLogLevel({
  route,
  slot,
  labels,
  read,
  warn,
}: {
  route: string;
  slot: string;
  labels: Record<string, string>;
  read: () => Promise<string>;
  warn: 'warn' | 'warning';
}) {
  const trigger = `[data-slot="${slot}"] [role="combobox"]`;
  const list = '[role="listbox"]';
  const click = async (selector: string) => {
    const target = await displayedElement(selector);
    await target.waitForEnabled({ timeout: 15_000 });
    await clickStableElement(target, selector);
  };

  async function waitForLevel(level: string) {
    let last = {};
    try {
      await browser.waitUntil(
        async () => {
          const actual = await read();
          const control = await $(trigger);
          const visible = await control.isDisplayed();
          const label = visible ? (await control.getText()).trim() : null;
          const enabled = visible && (await control.isEnabled());
          last = { actual, label, enabled };
          return enabled && actual === level && label === labels[level];
        },
        { timeout: 15_000 },
      );
    } catch (cause) {
      throw new Error(
        `${slot} expected ${level}, last observation ${JSON.stringify(last)}`,
        { cause },
      );
    }
  }

  async function choose(level: string) {
    await click(trigger);
    await click(
      `//*[@role="option" and normalize-space(.)="${labels[level]}"]`,
    );
    await $(list).waitForDisplayed({ reverse: true, timeout: 15_000 });
    await waitForLevel(level);
  }

  async function checkRefresh(level: string) {
    await browser.refresh();
    await displayedElement(trigger, 15_000, route);
    await waitForLevel(level);
    await click(trigger);
    const checked = await displayedElement(
      '[role="option"][data-state="checked"]',
    );
    assert.equal((await checked.getText()).trim(), labels[level]);
    await browser.keys(Key.Escape);
    await $(list).waitForDisplayed({ reverse: true, timeout: 15_000 });
  }

  await browser.url(new URL(route, await browser.getUrl()).href);
  await displayedElement(trigger, 15_000, route);
  const original = await read();
  assert.ok(
    Object.hasOwn(labels, original),
    `Unexpected ${slot} value ${original}`,
  );
  await waitForLevel(original);
  const changed = original === 'info' ? warn : 'info';
  await withCleanup(slot, async (defer) => {
    defer(
      'restore the original level and check the refreshed selector',
      async () => {
        if (await $(list).isDisplayed()) {
          await browser.keys(Key.Escape);
          await $(list).waitForDisplayed({ reverse: true, timeout: 15_000 });
        }
        await (
          await displayedElement(trigger)
        ).waitForEnabled({ timeout: 15_000 });
        if ((await read()) !== original) await choose(original);
        await waitForLevel(original);
        await checkRefresh(original);
      },
    );
    try {
      await choose(changed);
      await checkRefresh(changed);
    } catch (error) {
      await captureFailure(process.env.CHIMERA_E2E_ARTIFACT_DIR, slot, error);
      throw error;
    }
  });
}
