// The embedded driver returns from refresh as soon as reload is requested.
// Its executeScript result lives on window and can disappear at navigation.
// Only the old document carries this test marker. Native findElements counts
// matches in one evaluation without polling a result on the old window.
const marker = 'data-e2e-dashboard-reload';
const nextRoot = `html:not([${marker}]) [data-slot="app-root"]`;

export async function refreshDashboardDocument(pathname: string) {
  let roots = 0;
  let state: { replaced: boolean; onDashboard: boolean } | undefined;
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
          state = await browser.execute(
            (origin, path) => ({
              replaced: performance.timeOrigin !== origin,
              onDashboard:
                location.pathname === path &&
                document.querySelector('[data-slot="app-root"]') !== null,
            }),
            previous,
            pathname,
          );
          return state.replaced && state.onDashboard;
        } catch (error) {
          return { error };
        }
      },
      { timeout: 5_000, timeoutMsg: 'Dashboard did not load a new document.' },
    );
    if (typeof result === 'object') throw result.error;
  } catch (cause) {
    const failure = new Error(
      `Dashboard refresh failed. Last observation: ${JSON.stringify({ roots, state })}`,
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
