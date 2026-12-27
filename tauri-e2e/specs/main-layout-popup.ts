import assert from 'node:assert/strict';
import { Key } from 'webdriverio';

function readPopup(trigger: string, portal: string) {
  return browser.execute(
    (selector, contents) => {
      const triggers = document.querySelectorAll(selector);
      return {
        triggers: triggers.length,
        state: triggers[0]?.getAttribute('data-state') ?? null,
        mounted: document.querySelectorAll(contents).length,
      };
    },
    trigger,
    portal,
  );
}

const closed = { triggers: 1, state: 'closed', mounted: 0 };

// A new worker still shares the previous worker's main WebView. Arm cleanup
// before the opening action, including when the driver loses its response.
export function useLayoutPopup(trigger: string, portal: string) {
  let owned = false;

  afterEach(async () => {
    if (!owned) return;
    owned = false;
    let last = await readPopup(trigger, portal);
    if (last.triggers === 1 && last.state === 'open') {
      await browser.keys(Key.Escape);
    }
    try {
      const result = await browser.waitUntil(
        async () => {
          try {
            last = await readPopup(trigger, portal);
            return (
              last.triggers === 1 &&
              last.state === 'closed' &&
              last.mounted === 0
            );
          } catch (error) {
            return { error };
          }
        },
        { timeout: 5_000, timeoutMsg: 'Layout popup did not unmount.' },
      );
      if (typeof result === 'object') throw result.error;
    } catch (cause) {
      throw new Error(`Failed to close ${trigger}: ${JSON.stringify(last)}`, {
        cause,
      });
    }
  });

  return async () => {
    assert.deepEqual(await readPopup(trigger, portal), closed);
    owned = true;
  };
}
