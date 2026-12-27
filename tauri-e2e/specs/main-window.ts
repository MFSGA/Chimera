import assert from 'node:assert/strict';
import { captureFailure } from '../failure-evidence.js';

async function invoke<T>(command: string, args?: Record<string, unknown>) {
  return browser.execute(
    async (name, parameters) => {
      const internals = (
        window as typeof window & {
          __TAURI_INTERNALS__: {
            invoke: <R>(
              command: string,
              args?: Record<string, unknown>,
            ) => Promise<R>;
          };
        }
      ).__TAURI_INTERNALS__;
      return internals.invoke<T>(name, parameters);
    },
    command,
    args,
  );
}

async function readMainAppState() {
  return browser.execute(() => {
    const root = document.getElementById('root');
    return {
      url: location.href,
      title: document.title,
      rootChildren: root?.childElementCount ?? 0,
      mainClass: document.documentElement.classList.contains('chimera-main'),
      appRoot: document.querySelector('[data-slot="app-root"]') !== null,
      bodyText: document.body.innerText.slice(0, 240),
    };
  });
}

async function waitForMainApp(timeout = 60_000) {
  let lastState = 'not observed';

  try {
    await browser.waitUntil(
      async () => {
        const state = await readMainAppState();
        lastState = JSON.stringify(state);
        return state.rootChildren > 0 && state.mainClass && state.appRoot;
      },
      { timeout, timeoutMsg: 'The Chimera main frontend did not render.' },
    );
  } catch (cause) {
    throw new Error(
      `The Chimera main frontend did not render. Last state: ${lastState}`,
      { cause },
    );
  }
}

async function createMainWindow() {
  const handles = await browser.getWindowHandles();
  if (!handles.includes('legacy')) {
    throw new Error('The legacy E2E window is unavailable.');
  }

  await browser.switchToWindow('legacy');
  await invoke('create_main_window');
  await browser.waitUntil(
    async () => (await browser.getWindowHandles()).includes('main'),
    { timeout: 15_000, timeoutMsg: 'The main window was not created.' },
  );
  await browser.switchToWindow('main');
  await waitForMainApp();
}

const animatedOutletHosts = [
  '[data-slot="app-content"]',
  '[data-slot="settings-content"]',
  '[data-slot="providers-content"]',
  '[data-slot="profiles-content"]',
  '[data-slot="proxies-content"]',
] as const;

async function readMainRouteSettledState(selectors: readonly string[]) {
  return browser.execute(
    (routeSelectors) => {
      const groups = routeSelectors.map((selector) =>
        Array.from(document.querySelectorAll<HTMLElement>(selector)),
      );
      const appContent = groups[0];
      const currentRoute = appContent[0]?.firstElementChild;
      const opacity = currentRoute
        ? Number.parseFloat(getComputedStyle(currentRoute).opacity)
        : null;
      const nestedSettled = groups
        .slice(1)
        .every(
          (hosts) =>
            hosts.length <= 1 &&
            (hosts.length === 0 || hosts[0].children.length === 1),
        );
      const activeAnimations = document
        .getAnimations()
        .filter((animation) => animation.playState !== 'finished')
        .map((animation) => {
          const target = (animation.effect as KeyframeEffect | null)?.target;
          return {
            playState: animation.playState,
            currentTime: animation.currentTime,
            duration: animation.effect?.getComputedTiming().duration,
            targetTag: target instanceof Element ? target.tagName : null,
          };
        });

      return {
        settled:
          appContent.length === 1 &&
          appContent[0].children.length > 0 &&
          opacity !== null &&
          opacity >= 0.99 &&
          nestedSettled,
        pathname: location.pathname,
        visibility: document.visibilityState,
        focused: document.hasFocus(),
        routeHosts: groups.map((hosts) =>
          hosts.map((host) => ({
            slot: host.getAttribute('data-slot'),
            routeId: host.getAttribute('data-route-id'),
            routeKey: host.getAttribute('data-route-key'),
            opacity: Number.parseFloat(getComputedStyle(host).opacity),
            childCount: host.children.length,
          })),
        ),
        activeAnimations,
      };
    },
    [...selectors],
  );
}

async function waitForMainRouteSettled(
  timeout = 15_000,
  waitForNestedOutlets = true,
) {
  const selectors = waitForNestedOutlets
    ? animatedOutletHosts
    : animatedOutletHosts.slice(0, 1);
  let lastState: unknown;

  try {
    await browser.waitUntil(
      async () => {
        lastState = await readMainRouteSettledState(selectors);
        return (lastState as { settled: boolean }).settled;
      },
      {
        timeout,
        timeoutMsg: 'The Chimera main route animation did not settle.',
      },
    );
  } catch (cause) {
    const error = new Error(
      `The Chimera main route animation did not settle. Last observation: ${JSON.stringify(lastState)}`,
      { cause },
    );
    await captureFailure(
      process.env.CHIMERA_E2E_ARTIFACT_DIR,
      'wait-main-route',
      error,
    );
    throw error;
  }
}

export async function ensureMainWindow() {
  if (!(await browser.getWindowHandles()).includes('main')) {
    await createMainWindow();
    return;
  }

  await browser.switchToWindow('main');
  await waitForMainApp();
}

// The harness may enter a suite in the legacy window. Size only the main
// window and keep the application language intact across layout specs.
export function useMainLayoutWindow() {
  let previous: { width: number; height: number } | undefined;
  const readLanguage = () =>
    browser.execute(() =>
      localStorage.getItem(btoa('paraglide-language-cache')),
    );
  let language: string | null;
  before(async () => {
    await ensureMainWindow();
    language = await readLanguage();
    previous = await browser.getWindowSize();
    await browser.setWindowSize(1240, 638);
  });
  after(async () => {
    if (!previous) return;
    await browser.switchToWindow('main');
    await browser.setWindowSize(previous.width, previous.height);
    assert.deepEqual(await browser.getWindowSize(), previous);
    assert.equal(
      await readLanguage(),
      language,
      'Layout changed the cached language.',
    );
  });

  return async (pathname: string) => {
    await openMainRoute(pathname);
    await browser.execute(async () => {
      await document.fonts.ready;
    });
  };
}

export async function openMainRoute(
  pathname: string,
  options: {
    waitForNestedOutlets?: boolean;
    waitForRouteAnimation?: boolean;
  } = {},
) {
  await ensureMainWindow();

  if ((await browser.execute(() => location.pathname)) !== pathname) {
    await browser.execute((target) => {
      const link = Array.from(
        document.querySelectorAll<HTMLAnchorElement>('a'),
      ).find((candidate) => candidate.getAttribute('href') === target);

      if (link) {
        link.click();
        return;
      }

      history.pushState({}, '', target);
      window.dispatchEvent(new PopStateEvent('popstate'));
    }, pathname);
  }

  await browser.waitUntil(
    async () =>
      browser.execute(
        (expected) =>
          location.pathname === expected &&
          document.documentElement.classList.contains('chimera-main') &&
          document.querySelector('[data-slot="app-root"]') !== null,
        pathname,
      ),
    { timeout: 30_000, timeoutMsg: `${pathname} did not render.` },
  );
  if (options.waitForRouteAnimation !== false) {
    await waitForMainRouteSettled(15_000, options.waitForNestedOutlets ?? true);
  }
}
