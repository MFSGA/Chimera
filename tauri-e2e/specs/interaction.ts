import type { ChainablePromiseElement } from 'webdriverio';
import { stablePointerElement } from './current-element.js';
import { markE2eStep } from './step-diagnostics.js';

export { clickableElement, displayedElement } from './current-element.js';

type ElementTarget = ChainablePromiseElement | WebdriverIO.Element;

/**
 * Prepare the viewport for a real WebDriver user action. On Windows WebView2,
 * WDIO's element.scrollIntoView() command repeatedly stalls for ~60 seconds
 * even for already displayed controls. The page-side scroll only positions
 * the target; the subsequent click is still a W3C physical mouse action.
 */
async function bringIntoViewport(target: WebdriverIO.Element) {
  await browser.execute((node: Element) => {
    node.scrollIntoView({
      behavior: 'instant',
      block: 'center',
      inline: 'center',
    });
  }, target);
}

export async function focusElement(element: ElementTarget, timeout = 15_000) {
  const target = await element.getElement();
  await target.waitForDisplayed({ timeout });
  await bringIntoViewport(target);

  const focused = await browser.execute((node) => {
    const element = node as HTMLElement;
    element.focus();
    return document.activeElement === element;
  }, target);

  if (!focused) {
    throw new Error('The target element could not receive focus.');
  }
}

// Animated folder routes can replace a card between scrolling and pressing.
// Re-query the link at its final position. Send the action only once.
export async function clickStableElement(
  element: WebdriverIO.Element,
  selector: string,
) {
  await bringIntoViewport(element);
  const target = await stablePointerElement(selector);
  await performPointerClick(target);
  return target;
}

export async function clickElement(element: ElementTarget, timeout = 15_000) {
  const target = await element.getElement();
  await target.waitForDisplayed({ timeout });
  markE2eStep('pointer', 'position target in viewport');
  await bringIntoViewport(target);
  await performPointerClick(target);
}

async function performPointerClick(target: WebdriverIO.Element) {
  try {
    // WDIO's element.click() has repeatedly returned only after ~60 seconds
    // on Windows WebView2, even when the visible switch did change. Use the
    // same W3C mouse action sequence already exercised by the language spec:
    // it is a real pointer move, press and release, not a DOM click shortcut.
    markE2eStep('pointer', 'perform WebDriver mouse down and up');
    await browser
      .action('pointer', { parameters: { pointerType: 'mouse' } })
      .move({ origin: target })
      .down()
      .pause(10)
      .up()
      .perform();
  } catch (error) {
    const diagnostics = await browser.execute((node) => {
      const element = node as HTMLElement;
      const rect = element.getBoundingClientRect();
      const centerX = rect.left + rect.width / 2;
      const centerY = rect.top + rect.height / 2;
      const hit = document.elementFromPoint(
        centerX,
        centerY,
      ) as HTMLElement | null;

      const describe = (item: HTMLElement | null) =>
        item
          ? {
              tag: item.tagName.toLowerCase(),
              dataSlot: item.dataset.slot ?? null,
              role: item.getAttribute('role'),
              className: item.className || null,
              disabled:
                item instanceof HTMLButtonElement ||
                item instanceof HTMLInputElement ||
                item instanceof HTMLSelectElement ||
                item instanceof HTMLTextAreaElement
                  ? item.disabled
                  : null,
              ariaDisabled: item.getAttribute('aria-disabled'),
              pointerEvents: getComputedStyle(item).pointerEvents,
            }
          : null;

      return {
        target: describe(element),
        rect: {
          x: rect.x,
          y: rect.y,
          width: rect.width,
          height: rect.height,
        },
        centerHit: describe(hit),
      };
    }, target);

    const message = error instanceof Error ? error.message : String(error);
    throw new Error(
      `WebDriver pointer action failed: ${message}\n${JSON.stringify(diagnostics, null, 2)}`,
    );
  }
}
