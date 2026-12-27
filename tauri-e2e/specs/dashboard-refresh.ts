// The embedded driver returns from refresh as soon as reload is requested.
// Its executeScript result lives on window and can disappear at navigation.
// Only the old document carries this test marker. Native findElements counts
// matches in one evaluation without polling a result on the old window.
const marker = 'data-e2e-dashboard-reload';

async function refreshDocument(
  selector: string,
  timeout: number,
  observe: (previous: number) => Promise<{ ready: boolean; state: object }>,
) {
  const nextRoot = `html:not([${marker}]) ${selector}`;
  let roots = 0;
  let state: object | undefined;
  try {
    const previous = await browser.execute((attribute) => {
      document.documentElement.setAttribute(attribute, '');
      return performance.timeOrigin;
    }, marker);
    await browser.refresh();
    const result = await browser.waitUntil(
      async () => {
        try {
          roots = (await browser.findElements('css selector', nextRoot)).length;
          if (roots !== 1) return false;
          const observation = await observe(previous);
          state = observation.state;
          return observation.ready;
        } catch (error) {
          return { error };
        }
      },
      { timeout, timeoutMsg: 'The replacement document did not load.' },
    );
    if (typeof result === 'object') throw result.error;
  } catch (cause) {
    const failure = new Error(
      `Document refresh failed. Last observation: ${JSON.stringify({ roots, state })}`,
      { cause },
    );
    if (
      cause instanceof Error &&
      /invalid session id|no such session|session is not active/i.test(
        cause.message,
      )
    ) {
      throw failure;
    }
    try {
      await browser.execute((attribute) => {
        document.documentElement.removeAttribute(attribute);
      }, marker);
    } catch (cleanup) {
      throw new AggregateError([failure, cleanup], failure.message, { cause });
    }
    throw failure;
  }
}

export function refreshApplicationRoot(
  read: () => Promise<{ readyState: DocumentReadyState; timeOrigin: number }>,
  selector = '#root',
  visible?: () => Promise<boolean>,
) {
  return refreshDocument(selector, 30_000, async (previous) => {
    const current = await read();
    const state = {
      complete: current.readyState === 'complete',
      replaced: current.timeOrigin !== previous,
    };
    if (!state.complete || !state.replaced) return { state, ready: false };
    const ready = visible ? await visible() : true;
    return { state: { ...state, visible: ready }, ready };
  });
}

export function refreshDashboardDocument(pathname: string) {
  return refreshDocument('[data-slot="app-root"]', 5_000, async (previous) => {
    const state = await browser.execute(
      (origin, path) => ({
        replaced: performance.timeOrigin !== origin,
        onDashboard:
          location.pathname === path &&
          document.querySelector('[data-slot="app-root"]') !== null,
      }),
      previous,
      pathname,
    );
    return { state, ready: state.replaced && state.onDashboard };
  });
}
