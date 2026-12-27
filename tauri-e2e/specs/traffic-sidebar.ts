export const sidebarToggleSelector =
  '[data-slot="traffic-page"] [data-slot="navigation-sidebar-toggle"]';

async function readSidebarToggleState() {
  return browser.execute((selector) => {
    const outlets = document.querySelectorAll('[data-slot="app-content"]');
    const pages = document.querySelectorAll('[data-slot="traffic-page"]');
    const toggles = document.querySelectorAll(selector);
    const toggle = toggles.length === 1 ? toggles[0] : null;
    const route = toggle?.closest('[data-slot="app-content"]');
    const style = route && getComputedStyle(route);
    const rect = toggle?.getBoundingClientRect();
    // Use the embedded driver's integer viewport point (get_element_center).
    const x = rect && Math.floor(rect.left + rect.width / 2);
    const y = rect && Math.floor(rect.top + rect.height / 2);
    const hit =
      x !== undefined && y !== undefined
        ? document.elementFromPoint(x, y)
        : null;

    return {
      overview: location.pathname === '/main/topology',
      outlets: outlets.length,
      pages: pages.length,
      toggles: toggles.length,
      present: route?.getAttribute('data-route-present') === 'true',
      transform: style?.transform,
      opacity: style?.opacity,
      expanded: toggle?.getAttribute('aria-expanded'),
      label: toggle?.getAttribute('aria-label'),
      x,
      y,
      width: rect?.width,
      centerHit: toggle?.contains(hit) ?? false,
      hitSlot: hit?.closest('[data-slot]')?.getAttribute('data-slot'),
    };
  }, sidebarToggleSelector);
}

type SidebarState = Awaited<ReturnType<typeof readSidebarToggleState>>;

function ready(state: SidebarState) {
  return (
    state.overview &&
    state.outlets === 1 &&
    state.pages === 1 &&
    state.toggles === 1 &&
    state.present &&
    state.transform === 'none' &&
    state.opacity === '1' &&
    state.centerHit
  );
}

// A hit during pointerMove is insufficient. The driver reuses that point for
// down/up while both AnimatedOutlet and the sidebar can still move underneath.
export async function waitForTrafficSidebar(
  matches: (state: SidebarState) => boolean,
  timeoutMessage: string,
  timeout = 10_000,
) {
  let previous: SidebarState | undefined;
  let last: SidebarState | undefined;
  try {
    const result = await browser.waitUntil(
      async () => {
        try {
          last = await readSidebarToggleState();
          if (!ready(last) || !matches(last)) {
            previous = undefined;
            return false;
          }
          const stable =
            previous &&
            previous.x === last.x &&
            previous.y === last.y &&
            previous.width === last.width;
          previous = last;
          return stable ? { state: last } : false;
        } catch (error) {
          return { error };
        }
      },
      { timeout, timeoutMsg: timeoutMessage },
    );
    if ('error' in result) throw result.error;
    return result.state;
  } catch (cause) {
    throw new Error(
      `${timeoutMessage} Last observed state: ${JSON.stringify(last)}.`,
      { cause },
    );
  }
}
