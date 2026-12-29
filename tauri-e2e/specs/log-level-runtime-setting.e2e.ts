import { readClashRuntimeConfig } from '../clash-runtime.js';
import { exerciseLogLevel } from './log-level-select.js';

const labels: Record<string, string> = {
  debug: 'Debug',
  info: 'Info',
  warning: 'Warn',
  error: 'Error',
  silent: 'Silent',
};

async function readRuntimeLogLevel(): Promise<string> {
  const config = await readClashRuntimeConfig<{ 'log-level': string }>();
  return config['log-level'];
}

describe('Chimera log-level runtime setting', () => {
  it('keeps the runtime and UI level across page refresh and restores the original', async () => {
    await exerciseLogLevel({
      route: '/main/settings/clash',
      slot: 'core-log-level-selector',
      labels,
      warn: 'warning',
      read: readRuntimeLogLevel,
    });
  });
});
