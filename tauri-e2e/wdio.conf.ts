import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import type { Server } from 'node:net';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createControllerPortReservation } from './controller-port-reservation.js';
import { seedE2eDisabledAutoUpdate } from './e2e-update-preference.js';
import { captureFailedTest, recordFailedSpecs } from './failure-evidence.js';
import { mergeWdioLogMaskingPatterns } from './privacy-safe-error.js';
import {
  captureWindowsProxySettings,
  cleanupE2eProcesses,
  restoreWindowsProxySettings,
} from './process-cleanup.js';
import { allocateRuntimeDirectory } from './runtime-path.js';
import { e2eSuites } from './spec-suites.js';
import { assertSystemLifecyclePreflight } from './system-lifecycle-preflight.js';

const configDirectory = path.dirname(fileURLToPath(import.meta.url));
const webdriverLogMaskingPatterns = mergeWdioLogMaskingPatterns(
  process.env.WDIO_LOG_MASKING_PATTERNS,
);
process.env.WDIO_LOG_MASKING_PATTERNS = webdriverLogMaskingPatterns;
const selectedSuiteIndex = process.argv.indexOf('--suite');
const selectedSuite =
  selectedSuiteIndex >= 0 ? process.argv[selectedSuiteIndex + 1] : undefined;
const mainWindowProfileAutoUpdate =
  selectedSuite === 'profile-auto-update-main';
const initialWindowLabel =
  process.env.CHIMERA_E2E_WINDOW_LABEL ??
  (mainWindowProfileAutoUpdate ? 'main' : 'legacy');
const agentFixtureSuites = new Set(['agent', 'hermetic', 'all']);
const agentFixture =
  process.env.CHIMERA_E2E_AGENT_FIXTURE ??
  (selectedSuite && agentFixtureSuites.has(selectedSuite)
    ? 'stale-proxy'
    : undefined);
const binaryName = process.platform === 'win32' ? 'chimera.exe' : 'chimera';
const appBinaryPath =
  process.env.CHIMERA_E2E_BINARY ??
  path.resolve(configDirectory, '../backend/target/e2e/debug', binaryName);

// System service and TUN change host state. Never enter this suite through an
// aggregate selection; fail closed before creating a desktop E2E session.
const systemLifecycleSelected =
  selectedSuite === 'system' ||
  process.argv.some((argument) =>
    argument.includes('windows-service-tun-lifecycle.e2e.ts'),
  );

function assertSafeSystemLifecycleHost(): void {
  if (!systemLifecycleSelected) return;
  if (process.env.CHIMERA_E2E_SYSTEM_LIFECYCLE !== '1') {
    throw new Error('Set CHIMERA_E2E_SYSTEM_LIFECYCLE=1 on a dedicated VM.');
  }
  if (process.env.CHIMERA_E2E_DEDICATED_VM !== '1') {
    throw new Error(
      'Set CHIMERA_E2E_DEDICATED_VM=1 on an isolated, disposable VM.',
    );
  }
  if (process.platform !== 'win32') {
    throw new Error('System lifecycle E2E is only supported on Windows.');
  }

  const serviceBinary =
    process.env.CHIMERA_E2E_SERVICE_BINARY ??
    path.join(path.dirname(appBinaryPath), 'chimera-service.exe');
  if (!fs.existsSync(serviceBinary)) {
    throw new Error('Current E2E Service binary is missing: ' + serviceBinary);
  }

  let elevated = false;
  try {
    execFileSync(
      'powershell.exe',
      [
        '-NoProfile',
        '-NonInteractive',
        '-Command',
        '$p=New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent()); if ($p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { exit 0 }; exit 1',
      ],
      { stdio: 'ignore', windowsHide: true, timeout: 10_000 },
    );
    elevated = true;
  } catch {
    elevated = false;
  }

  let serviceStatus: string;
  try {
    const output = execFileSync(serviceBinary, ['status', '--json'], {
      encoding: 'utf8',
      timeout: 10_000,
      windowsHide: true,
    });
    serviceStatus = String(
      (JSON.parse(output) as { status?: unknown }).status ?? 'unknown',
    );
  } catch (cause) {
    throw new Error('Failed to read Chimera Service preflight status.', {
      cause,
    });
  }

  assertSystemLifecyclePreflight({
    platform: process.platform,
    optedIn: true,
    dedicatedVm: true,
    elevated,
    serviceStatus,
  });
}

assertSafeSystemLifecycleHost();

const runtimeRootDirectory = path.resolve(configDirectory, '.tmp/runtime');
const hostProxySnapshot =
  process.env.CHIMERA_E2E_SKIP_PROXY_RESTORE === '1'
    ? null
    : captureWindowsProxySettings();
const embeddedPort = Number(process.env.CHIMERA_E2E_WEBDRIVER_PORT ?? '4446');
const occupiedControllerPort = process.env.CHIMERA_E2E_OCCUPY_CONTROLLER_PORT
  ? Number(process.env.CHIMERA_E2E_OCCUPY_CONTROLLER_PORT)
  : null;
let controllerPortReservation: Server | null = null;
let initialEntryUrl: string | null = null;
const { directory: runtimeDirectory, cleanup: cleanupRuntime } =
  allocateRuntimeDirectory(
    runtimeRootDirectory,
    process.env.CHIMERA_E2E_RUNTIME_DIR,
  );

const configDirectoryOverride = path.join(runtimeDirectory, 'config');
const dataDirectoryOverride = path.join(runtimeDirectory, 'data');
const artifactDirectory = process.env.CHIMERA_E2E_ARTIFACT_DIR
  ? path.resolve(process.env.CHIMERA_E2E_ARTIFACT_DIR)
  : null;

function releaseRuntimeDirectory() {
  if (!cleanupRuntime) return;
  if (
    !cleanupRuntime() &&
    fs.lstatSync(runtimeDirectory, { throwIfNoEntry: false })
  ) {
    throw new Error('Refusing to remove a replaced E2E runtime directory.');
  }
  delete process.env.CHIMERA_E2E_RUNTIME_DIR;
}

// WDIO has no onComplete hook if loading this config fails.
try {
  fs.mkdirSync(configDirectoryOverride, { recursive: true });
  fs.mkdirSync(dataDirectoryOverride, { recursive: true });

  const configFixtureDirectory = process.env.CHIMERA_E2E_CONFIG_FIXTURE
    ? path.resolve(process.env.CHIMERA_E2E_CONFIG_FIXTURE)
    : mainWindowProfileAutoUpdate
      ? path.join(configDirectory, 'fixtures/profile-auto-update-main')
      : null;
  const configFixtureMarker = path.join(
    runtimeDirectory,
    '.config-fixture-seeded',
  );

  if (configFixtureDirectory && !fs.existsSync(configFixtureMarker)) {
    const fixture = fs.statSync(configFixtureDirectory);
    if (!fixture.isDirectory()) {
      throw new Error(
        `CHIMERA_E2E_CONFIG_FIXTURE is not a directory: ${configFixtureDirectory}`,
      );
    }

    const existing = fs.readdirSync(configDirectoryOverride);
    if (existing.length > 0) {
      throw new Error(
        `Refusing to seed a non-empty E2E config directory: ${configDirectoryOverride}`,
      );
    }

    for (const entry of fs.readdirSync(configFixtureDirectory)) {
      fs.cpSync(
        path.join(configFixtureDirectory, entry),
        path.join(configDirectoryOverride, entry),
        { recursive: true },
      );
    }
    fs.writeFileSync(configFixtureMarker, configFixtureDirectory);
  }

  // Only seed test-owned runtime config; the shipped application's default stays on.
  // Upgrade phases must retain their source-version configuration unchanged.
  if (!process.env.CHIMERA_E2E_UPGRADE_PHASE) {
    seedE2eDisabledAutoUpdate(configDirectoryOverride);
  }

  if (cleanupRuntime) {
    process.env.CHIMERA_E2E_RUNTIME_DIR = runtimeDirectory;
  }
} catch (error) {
  try {
    releaseRuntimeDirectory();
  } catch (cleanupError) {
    throw new AggregateError(
      [error, cleanupError],
      'E2E runtime setup and cleanup both failed.',
    );
  }
  throw error;
}

type TauriBrowser = WebdriverIO.Browser & {
  tauri?: {
    restoreAllMocks: () => Promise<void>;
  };
};

async function reserveControllerPort(): Promise<void> {
  if (occupiedControllerPort === null) return;
  if (
    !Number.isInteger(occupiedControllerPort) ||
    occupiedControllerPort < 1 ||
    occupiedControllerPort > 65_535
  ) {
    throw new Error(
      `Invalid CHIMERA_E2E_OCCUPY_CONTROLLER_PORT: ${String(occupiedControllerPort)}`,
    );
  }

  await new Promise<void>((resolve, reject) => {
    const server = createControllerPortReservation();
    server.once('error', (error: NodeJS.ErrnoException) => {
      if (error.code === 'EADDRINUSE') {
        console.warn(
          `Controller port ${occupiedControllerPort} is already occupied; using the existing conflict for this regression run.`,
        );
        resolve();
        return;
      }
      reject(error);
    });
    server.listen(occupiedControllerPort, '127.0.0.1', () => {
      controllerPortReservation = server;
      console.log(
        `Reserved controller port ${occupiedControllerPort} for fallback regression coverage.`,
      );
      resolve();
    });
  });
}

async function releaseControllerPortReservation(): Promise<void> {
  const server = controllerPortReservation;
  controllerPortReservation = null;
  if (!server) return;
  await new Promise<void>((resolve) => server.close(() => resolve()));
}

async function captureInitialEntryUrl(): Promise<void> {
  if (browser.isMultiremote || !browser.sessionId) return;

  // Fresh isolated sessions and upgrades must enter through the visible
  // notice. An already accepted restart must retain its selected UI.
  if ((await browser.getWindowHandles()).includes('first-run')) {
    await browser.switchToWindow('first-run');
    const agreement = browser.$('[data-slot="usage-notice-agree"]');
    await agreement.waitForDisplayed();
    await agreement.click();
    const accept = browser.$(
      '[data-slot="usage-notice-actions"] button[type="submit"]',
    );
    await accept.waitForEnabled();
    await accept.click();
    await browser.waitUntil(
      async () => {
        const available = await browser.getWindowHandles();
        return (
          available.includes(initialWindowLabel) &&
          !available.includes('first-run')
        );
      },
      {
        timeoutMsg:
          'Accepting the usage notice did not present the selected interface.',
      },
    );
  }
  const handles = await browser.getWindowHandles();
  if (!handles.includes(initialWindowLabel)) {
    throw new Error(
      `The initial E2E window ${initialWindowLabel} is unavailable at session start.`,
    );
  }

  await browser.switchToWindow(initialWindowLabel);
  initialEntryUrl = await browser.getUrl();
}

async function resetE2eWindowState(): Promise<void> {
  if (browser.isMultiremote || !browser.sessionId) return;

  for (const handle of await browser.getWindowHandles()) {
    if (handle === 'legacy' || handle === 'main') continue;

    const currentHandles = await browser.getWindowHandles();
    if (!currentHandles.includes(handle)) continue;

    await browser.switchToWindow(handle);
    await browser.closeWindow();
    await browser.waitUntil(
      async () => !(await browser.getWindowHandles()).includes(handle),
      {
        timeout: 15_000,
        timeoutMsg: `The E2E window ${handle} was not closed.`,
      },
    );
  }

  const handles = await browser.getWindowHandles();
  if (!handles.includes(initialWindowLabel)) {
    throw new Error(
      `The initial E2E window ${initialWindowLabel} is unavailable during suite reset.`,
    );
  }

  await browser.switchToWindow(initialWindowLabel);
  if (initialEntryUrl && (await browser.getUrl()) !== initialEntryUrl) {
    await browser.url(initialEntryUrl);
    await browser.waitUntil(
      async () =>
        browser.execute(
          () => (document.getElementById('root')?.childElementCount ?? 0) > 0,
        ),
      {
        timeout: 30_000,
        timeoutMsg: `The initial E2E window ${initialWindowLabel} did not render after reset.`,
      },
    );
  }
}

async function prepareTauriServiceTeardown(): Promise<void> {
  if (browser.isMultiremote) return;

  const tauriBrowser = browser as TauriBrowser;
  if (tauriBrowser.sessionId) {
    await tauriBrowser.tauri?.restoreAllMocks();
  }

  const guardedExecute = async function (
    this: WebdriverIO.Browser,
    originalExecute: (...args: unknown[]) => Promise<unknown>,
    ...args: unknown[]
  ): Promise<unknown> {
    if (!this.sessionId) return undefined;
    return originalExecute(...args);
  };

  tauriBrowser.overwriteCommand(
    'execute',
    guardedExecute as Parameters<typeof tauriBrowser.overwriteCommand>[1],
  );
}

export const config: WebdriverIO.Config = {
  runner: 'local',
  specs: [...e2eSuites.smoke],
  suites: Object.fromEntries(
    Object.entries(e2eSuites).map(([name, specs]) => [name, [...specs]]),
  ),
  maxInstances: 1,
  logLevel: process.env.CI ? 'warn' : 'info',
  maskingPatterns: webdriverLogMaskingPatterns,
  bail: 0,
  waitforTimeout: 30_000,
  connectionRetryTimeout: 120_000,
  connectionRetryCount: 1,
  services: [
    [
      '@wdio/tauri-service',
      {
        appBinaryPath,
        windowLabel: initialWindowLabel,
        driverProvider: 'embedded',
        embeddedPort,
        startTimeout: 120_000,
        statusPollTimeout: 10_000,
        captureBackendLogs: true,
        env: {
          CHIMERA_E2E_CONFIG_DIR: configDirectoryOverride,
          CHIMERA_E2E_DATA_DIR: dataDirectoryOverride,
          ...(agentFixture ? { CHIMERA_E2E_AGENT_FIXTURE: agentFixture } : {}),
          TAURI_WEBDRIVER_PORT: String(embeddedPort),
        },
      },
    ],
  ],
  capabilities: [
    {
      browserName: 'tauri',
    },
  ],
  framework: 'mocha',
  reporters: ['spec'],
  outputDir: artifactDirectory ?? undefined,
  mochaOpts: {
    ui: 'bdd',
    timeout: 120_000,
  },
  onPrepare: reserveControllerPort,
  onWorkerEnd: (_cid, exitCode, specs, _retries, signal) => {
    if (exitCode !== 0 || signal) recordFailedSpecs(artifactDirectory, specs);
  },
  before: captureInitialEntryUrl,
  beforeSuite: async (suite) => {
    if (!suite.parent) await resetE2eWindowState();
  },
  afterTest: captureFailedTest,
  afterHook: captureFailedTest,
  afterSuite: async (suite) => {
    if (!suite.parent) await resetE2eWindowState();
  },
  after: prepareTauriServiceTeardown,
  onComplete: async () => {
    try {
      try {
        await cleanupE2eProcesses(
          path.dirname(appBinaryPath),
          runtimeRootDirectory,
        );
      } finally {
        try {
          releaseRuntimeDirectory();
        } finally {
          restoreWindowsProxySettings(hostProxySnapshot);
        }
      }
    } finally {
      await releaseControllerPortReservation();
    }
  },
};
