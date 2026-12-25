import { randomUUID } from 'node:crypto';
import { resolve } from 'node:path';
import { defineConfig } from 'playwright/test';

// Playwright clears its output directory on startup. Keep simultaneous runs separate.
const run = (process.env.CHIMERA_WEBUI_RUN_ID ??= randomUUID());
if (!/^[0-9a-f-]{36}$/.test(run)) throw new Error('Invalid WebUI run ID');

export default defineConfig({
  testMatch: 'browser-webui-smoke.spec.ts',
  outputDir: resolve(import.meta.dirname, '../../../.tmp/webui-smoke', run),
  forbidOnly: true,
  workers: 1,
  retries: 0,
  reporter: 'list',
  timeout: 30_000,
  expect: { timeout: 5_000 },
  use: {
    browserName: 'chromium',
    launchOptions: {
      chromiumSandbox: true,
      executablePath: process.env.CHIMERA_BROWSER_BIN || undefined,
      args: ['--no-proxy-server'],
    },
    locale: 'en-US',
    serviceWorkers: 'block',
    actionTimeout: 5_000,
    navigationTimeout: 10_000,
    screenshot: 'only-on-failure',
  },
});
