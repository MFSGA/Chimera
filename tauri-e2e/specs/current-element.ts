import { captureFailure } from '../failure-evidence.ts';

type WaitOptions = {
  timeout: number;
  clickable?: boolean;
  stableCenter?: boolean;
  pathname?: string;
};

// Exiting routes remain mounted during transitions. A cached WebDriver handle
// can also outlive its DOM node without raising a stale-element error.
function inspectTarget(node: Element | null, pathname: string | null) {
  const page = {
    visibility: document.visibilityState,
    focused: document.hasFocus(),
    routeMatches: pathname === null || location.pathname === pathname,
  };
  if (!node) return { ...page, connected: null, exiting: null, center: null };
  const { x, y, width, height } = node.getBoundingClientRect();
  // Match the integer coordinates used by the embedded pointer driver.
  const cx = Math.floor(x + width / 2);
  const cy = Math.floor(y + height / 2);
  return {
    ...page,
    connected: node.isConnected,
    exiting: Boolean(node.closest('[data-route-present="false"]')),
    disabled: node.matches(':disabled'),
    center: { x: cx, y: cy },
    outsideViewportY: cy < 0 || cy >= innerHeight,
    centerHit: node.contains(document.elementFromPoint(cx, cy)),
  };
}

async function observe(selector: string, options: WaitOptions) {
  const matches = await $$(selector);
  const visible: WebdriverIO.Element[] = [];
  for (const element of matches) {
    if (await element.isDisplayed()) visible.push(element);
  }
  const counts = { matches: await matches.length, visible: visible.length };
  const target = visible.length === 1 ? visible[0] : null;
  const clickable =
    options.clickable && target ? await target.isClickable() : undefined;
  const status = await browser.execute(
    inspectTarget,
    target,
    options.pathname ?? null,
  );
  const ready =
    target &&
    status.connected &&
    !status.exiting &&
    status.routeMatches &&
    (!options.clickable || clickable === true);
  return {
    state: { ...counts, ...status, clickable },
    target: ready ? target : undefined,
  };
}

async function currentElement(selector: string, options: WaitOptions) {
  const start = Date.now();
  const history: object[] = [];
  let polls = 0;
  let lastCenter: { x: number; y: number } | null = null;
  const record = (state: object) => {
    history.push({ ms: Date.now() - start, ...state });
    if (history.length > 5) history.shift();
  };
  try {
    const wait = (timeout: number, allowScroll: boolean) =>
      browser.waitUntil(
        async () => {
          polls++;
          try {
            const { target, state } = await observe(selector, options);
            record(state);
            if (options.stableCenter) {
              if (
                allowScroll &&
                target &&
                state.center &&
                state.outsideViewportY &&
                !state.disabled
              ) {
                return { offscreen: target };
              }
              const previous = lastCenter;
              lastCenter =
                target && state.center && state.centerHit && !state.disabled
                  ? state.center
                  : null;
              if (
                !previous ||
                !lastCenter ||
                previous.x !== lastCenter.x ||
                previous.y !== lastCenter.y
              ) {
                return false;
              }
            }
            return target ? { target } : false;
          } catch (error) {
            if (
              error instanceof Error &&
              error.name === 'stale element reference'
            ) {
              lastCenter = null;
              record({ stale: true });
              return false;
            }
            // WDIO otherwise retries exceptions including lost sessions.
            return { error };
          }
        },
        {
          timeout,
          timeoutMsg: 'Current element did not settle.',
        },
      );
    let result = await wait(options.timeout, true);
    if (result.offscreen) {
      // A route transition may undo the initial scroll. Reposition once
      // outside the read-only polls, then require two fresh center hits.
      lastCenter = null;
      await browser.execute((node) => {
        node.scrollIntoView({
          behavior: 'instant',
          block: 'center',
          inline: 'nearest',
        });
      }, result.offscreen);
      const remaining = options.timeout - (Date.now() - start);
      if (remaining <= 0) {
        throw new Error('Pointer positioning deadline exceeded.');
      }
      result = await wait(remaining, false);
    }
    if ('error' in result) throw result.error;
    if ('offscreen' in result) {
      throw new Error('Pointer target remained outside the viewport.');
    }
    return result.target;
  } catch (cause) {
    // Report static slots only. Selectors can include fixture values and URLs.
    const slot =
      selector.match(/\[data-slot="([a-z0-9-]+)"\]/)?.[1] ?? 'control';
    const kind = options.clickable ? 'clickable' : 'displayed';
    const error = new Error(
      `Expected one current ${kind} ${slot}. ${JSON.stringify({ polls, history })}`,
      { cause },
    );
    await captureFailure(
      process.env.CHIMERA_E2E_ARTIFACT_DIR,
      'wait-' + slot,
      error,
    );
    throw error;
  }
}

export function displayedElement(
  selector: string,
  timeout = 15_000,
  pathname?: string,
) {
  return currentElement(selector, { timeout, pathname });
}

export function clickableElement(selector: string, timeout = 15_000) {
  return currentElement(selector, { timeout, clickable: true });
}

export function stablePointerElement(selector: string, timeout = 15_000) {
  return currentElement(selector, { timeout, stableCenter: true });
}

// waitUntil retries thrown errors. Return an unsafe observation to the caller
// immediately so a later unmount cannot mask an actionable control.
export async function waitForDisabledExit(selector: string, timeout: number) {
  const outcome = await browser.waitUntil(
    async () => {
      try {
        return await browser.execute((css) => {
          const controls = document.querySelectorAll(css);
          if (!controls.length) return 'removed';
          for (const control of controls) {
            if (
              !control.matches(':disabled') ||
              !control.closest('[inert][aria-hidden="true"]')
            ) {
              return 'unsafe';
            }
          }
          return false;
        }, selector);
      } catch (error) {
        return { error };
      }
    },
    { timeout, timeoutMsg: 'Disabled controls did not finish exiting.' },
  );
  if (typeof outcome === 'object') throw outcome.error;
  if (outcome !== 'removed') {
    throw new Error('Exiting controls must already be disabled and inert.');
  }
}
