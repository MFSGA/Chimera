import { exerciseLogLevel } from './log-level-select.js';
import { invoke } from './profile-fixtures.js';

const levels = ['trace', 'debug', 'info', 'warn', 'error', 'silent'] as const;
type AppLogLevel = (typeof levels)[number];
const levelLabels: Record<AppLogLevel, string> = {
  trace: 'Trace',
  debug: 'Debug',
  info: 'Info',
  warn: 'Warn',
  error: 'Error',
  silent: 'Silent',
};

describe('Chimera app log-level setting', () => {
  it('keeps the selected level across page refresh and restores the original', async () => {
    await exerciseLogLevel({
      route: '/main/settings/chimera',
      slot: 'app-log-level-selector',
      labels: levelLabels,
      warn: 'warn',
      read: async () => {
        const config = await invoke<{ app_log_level?: AppLogLevel }>(
          'get_verge_config',
        );
        return config.app_log_level ?? 'info';
      },
    });
  });
});
