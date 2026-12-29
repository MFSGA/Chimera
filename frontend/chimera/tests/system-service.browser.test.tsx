// See docs/testing/contracts/service-status-recovery.md. Real settings controls,
// isolated IPC and caches. Neither surface is allowed to touch a host service.
import {
  events,
  type CoreStatusInfo,
  type ExecutionHost,
  type ServiceStatusInfo,
} from '@chimera/interface';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { toServiceStatusSummary } from '@interface/ipc/use-service-status';
import { MutationProvider } from '@interface/provider/mutation-provider';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { expect, test, vi, type TestContext } from 'vitest';
import { render } from 'vitest-browser-react';
import SettingSystemService from '@/components/setting/setting-system-service';
import * as m from '@/paraglide/messages';
import SystemServiceCtrl from '../src/pages/(main)/main/settings/system/_modules/system-service-ctrl';
import SystemServiceSwitch from '../src/pages/(main)/main/settings/system/_modules/system-service-switch';

const effects = vi.hoisted(() => ({ message: vi.fn(), prompt: vi.fn() }));
vi.mock('@/components/setting/modules/service-manual-prompt-dialog', () => ({
  ServerManualPromptDialogWrapper: () => null,
  useServerManualPromptDialog: () => ({ show: effects.prompt }),
}));
vi.mock('@/utils/notification', () => ({ message: effects.message }));

type Surface = 'main' | 'legacy';
const running: ServiceStatusInfo = {
  name: 'chimera-service',
  version: '1.13.0',
  status: 'running',
  phase: 'ready',
  runtime_owned: true,
  compat: { kind: 'compatible', server_version: '1.13.0' },
  server: {
    version: '1.13.0',
    runtime_infos: {
      service_data_dir: '/test/data',
      service_config_dir: '/test/config',
      nyanpasu_config_dir: '/test/config',
      nyanpasu_data_dir: '/test/data',
    },
    core_infos: {
      type: null,
      state: 'Running',
      state_changed_at: 1,
      config_path: null,
    },
  },
  restart_attempts: 0,
};
const missing: ServiceStatusInfo = {
  ...running,
  phase: 'not_installed',
  server: null,
  status: 'not_installed',
  runtime_owned: false,
  compat: { kind: 'unknown' },
};
const stopped: ServiceStatusInfo = {
  ...missing,
  phase: 'daemon_stopped',
  status: 'stopped',
};
const unknown: ServiceStatusInfo = {
  ...running,
  phase: 'unknown',
  compat: { kind: 'unknown' },
};

async function mount(
  onTestFinished: TestContext['onTestFinished'],
  surface: Surface,
  initial: ServiceStatusInfo,
  enabled = false,
  host: ExecutionHost = 'local',
) {
  const state = {
    service: initial,
    enabled,
    host,
    handingOff: false,
    actorReply: null as Promise<void> | null,
    readError: false,
    settingsError: false,
    stopError: false,
  };
  const actorStatus = (): CoreStatusInfo => ({
    controller: null,
    host: state.host,
    connectivity: state.handingOff
      ? { kind: 'handing_off', from: 'local', to: 'service' }
      : { kind: 'connected' },
    generation: 1,
    state: null,
    state_changed_at: 1,
    revision: null,
    healthy: null,
  });
  const writes: string[] = [];
  const unexpected: string[] = [];
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  onTestFinished(() => {
    client.clear();
    clearMocks();
    vi.unstubAllGlobals();
    vi.clearAllMocks();
    expect(unexpected).toEqual([]);
  });
  vi.stubGlobal('isTauri', true);
  mockIPC(
    (cmd, params) => {
      switch (cmd) {
        case 'status_service':
          if (state.readError) throw new Error('status unavailable');
          return state.service;
        case 'get_core_actor_status':
          return state.actorReply
            ? state.actorReply.then(actorStatus)
            : actorStatus();
        case 'get_core_status':
          return ['Running', 0, 'normal'];
        case 'get_app_config':
          if (state.settingsError) throw new Error('configuration unavailable');
          return { enable_service_mode: state.enabled };
        case 'patch_app_config': {
          const { patch } = params as {
            patch: { enable_service_mode: boolean };
          };
          writes.push(JSON.stringify(patch));
          state.enabled = patch.enable_service_mode;
          return {
            status: 'committed',
            value: null,
            commits: [],
            notifications_pending: false,
          };
        }
        case 'install_service':
          writes.push(cmd);
          throw new Error('service elevation denied');
        case 'start_service':
        case 'restart_service':
          writes.push(cmd);
          state.service = running;
          if (state.enabled) state.host = 'service';
          return null;
        case 'stop_service':
          writes.push(cmd);
          if (state.stopError) {
            state.service = unknown;
            throw new Error('stop refused');
          }
          state.service = stopped;
          return null;
        case 'restart_sidecar':
          writes.push(cmd);
          return null;
        default:
          unexpected.push(cmd);
          throw new Error('unexpected ' + cmd);
      }
    },
    { shouldMockEvents: true },
  );
  const ui = await render(
    <QueryClientProvider client={client}>
      <MutationProvider>
        <TooltipProvider>
          {surface === 'main' ? (
            <>
              <SystemServiceSwitch />
              <SystemServiceCtrl />
            </>
          ) : (
            <SettingSystemService />
          )}
        </TooltipProvider>
      </MutationProvider>
    </QueryClientProvider>,
  );
  onTestFinished(() => ui.unmount());
  const button = (name: string) =>
    ui.getByRole('button', { name, exact: true });
  const status = (label: string) =>
    ui.getByText(
      surface === 'main' ? label : m.common_current_status() + ': ' + label,
      { exact: true },
    );
  const toggle = ui.getByRole('switch');
  return { state, writes, button, status, toggle, ui, actorStatus };
}

for (const surface of ['main', 'legacy'] as const) {
  for (const destination of ['local', 'service'] as const) {
    test(
      surface +
        ' waits for service mode and host handoff before reporting ' +
        destination,
      async ({ onTestFinished }) => {
        const { state, button, toggle, ui, writes, actorStatus } = await mount(
          onTestFinished,
          surface,
          running,
        );
        const stop = button(m.settings_system_proxy_system_service_ctrl_stop());
        const restart = button(
          m.settings_system_proxy_system_service_ctrl_action_restart(),
        );
        const uninstall = button(
          m.settings_system_proxy_system_service_ctrl_uninstall(),
        );
        const warning = ui.getByText(
          m.settings_system_proxy_system_service_ctrl_fallback_unavailable(),
          { exact: true },
        );
        await expect.element(stop).toBeEnabled();
        await expect.element(uninstall).toBeEnabled();
        await expect.element(toggle).toBeEnabled();
        await expect.element(toggle).not.toBeChecked();
        const reply = Promise.withResolvers<void>();
        onTestFinished(() => reply.resolve());
        state.actorReply = reply.promise;
        await toggle.click();
        await expect.element(toggle).toBeChecked();
        await expect.element(stop).toBeDisabled();
        await expect.element(warning).not.toBeInTheDocument();
        await expect.element(restart).not.toBeInTheDocument();

        state.handingOff = true;
        reply.resolve();
        await expect.element(stop).toBeEnabled();
        await expect.element(warning).not.toBeInTheDocument();
        await expect.element(restart).not.toBeInTheDocument();

        state.handingOff = false;
        state.host = destination;
        await events.coreStatusChangedEvent.emit(actorStatus());
        if (destination === 'local') {
          await expect.element(warning).toBeVisible();
          await expect.element(restart).toBeEnabled();
        } else {
          await expect.element(uninstall).toBeDisabled();
          await expect
            .element(
              ui.getByText(
                m.settings_system_proxy_system_service_ctrl_uninstall_blocked_hosting(),
                { exact: true },
              ),
            )
            .toBeVisible();
          await expect.element(warning).not.toBeInTheDocument();
          await expect.element(restart).not.toBeInTheDocument();
        }
        expect(writes).toEqual(['{"enable_service_mode":true}']);
      },
    );
  }

  test(
    surface + ' hides stale running commands after an unknown probe',
    async ({ onTestFinished }) => {
      const { status, button, toggle, writes } = await mount(
        onTestFinished,
        surface,
        unknown,
      );
      await expect
        .element(
          status(m.settings_system_proxy_system_service_ctrl_status_unknown()),
        )
        .toBeVisible();
      await expect
        .element(button(m.settings_system_proxy_system_service_ctrl_stop()))
        .not.toBeInTheDocument();
      await expect
        .element(
          button(m.settings_system_proxy_system_service_ctrl_uninstall()),
        )
        .not.toBeInTheDocument();
      await expect
        .element(button(m.settings_system_proxy_system_service_ctrl_install()))
        .not.toBeInTheDocument();
      await expect.element(toggle).toBeDisabled();
      expect(writes).toEqual([]);
    },
  );
  test(
    surface +
      ' allows clearing the saved preference when the service is missing',
    async ({ onTestFinished }) => {
      const { toggle, button, writes } = await mount(
        onTestFinished,
        surface,
        missing,
        true,
      );
      await expect
        .element(button(m.settings_system_proxy_system_service_ctrl_install()))
        .toBeEnabled();
      await expect.element(toggle).toBeChecked();
      await toggle.click();
      await expect.element(toggle).not.toBeChecked();
      await expect.element(toggle).toBeDisabled();
      expect(writes).toEqual(['{"enable_service_mode":false}']);
    },
  );
  test(
    surface + ' starts and stops the daemon without restarting the local core',
    async ({ onTestFinished }) => {
      const { button, toggle, writes, state } = await mount(
        onTestFinished,
        surface,
        stopped,
      );
      const start = button(m.settings_system_proxy_system_service_ctrl_start());
      const stop = button(m.settings_system_proxy_system_service_ctrl_stop());
      await expect.element(start).toBeEnabled();
      await expect.element(toggle).not.toBeChecked();
      await start.click();
      await expect.element(stop).toBeEnabled();
      await expect.element(toggle).toBeEnabled();
      await expect.element(toggle).not.toBeChecked();
      expect(writes).toEqual(['start_service']);
      await stop.click();
      await expect.element(start).toBeEnabled();
      await expect.element(toggle).toBeDisabled();
      expect(writes).toEqual(['start_service', 'stop_service']);
      // A later change outside this window must refresh the controls without
      // another user mutation or the 15-second recovery poll.
      state.service = running;
      await events.serviceStatusSummaryChangedEvent.emit(
        toServiceStatusSummary(running),
      );
      await expect.element(stop).toBeEnabled();
      await expect.element(toggle).toBeEnabled();
      expect(writes).toEqual(['start_service', 'stop_service']);
      expect(effects.message).not.toHaveBeenCalled();
      expect(effects.prompt).not.toHaveBeenCalled();
    },
  );
  test(
    surface + ' offers manual installation when service elevation is denied',
    async ({ onTestFinished }) => {
      const { button, writes } = await mount(onTestFinished, surface, missing);
      const install = button(
        m.settings_system_proxy_system_service_ctrl_install(),
      );
      await expect.element(install).toBeEnabled();
      await install.click();
      await expect.element(install).toBeEnabled();
      expect(effects.message).toHaveBeenCalledWith(
        expect.stringContaining('service elevation denied'),
        expect.objectContaining({ kind: 'error' }),
      );
      expect(effects.prompt).toHaveBeenCalledWith('install');
      expect(writes).toEqual(['install_service']);
    },
  );
  test(
    surface +
      ' explicitly starts after exhaustion even when the previous status says running',
    async ({ onTestFinished }) => {
      const { status, button, writes } = await mount(onTestFinished, surface, {
        ...running,
        phase: 'exhausted',
        restart_attempts: 3,
      });
      await expect
        .element(
          status(
            m.settings_system_proxy_system_service_ctrl_status_exhausted(),
          ),
        )
        .toBeVisible();
      await button(
        m.settings_system_proxy_system_service_ctrl_action_restart_exhausted(),
      ).click();
      await expect
        .element(button(m.settings_system_proxy_system_service_ctrl_stop()))
        .toBeEnabled();
      expect(writes).toEqual(['start_service']);
    },
  );
  test(
    surface +
      ' retries a local fallback and protects uninstall after service adoption',
    async ({ onTestFinished }) => {
      const { button, writes } = await mount(
        onTestFinished,
        surface,
        running,
        true,
      );
      const uninstall = button(
        m.settings_system_proxy_system_service_ctrl_uninstall(),
      );
      await expect.element(uninstall).toBeEnabled();
      const restart = button(
        m.settings_system_proxy_system_service_ctrl_action_restart(),
      );
      await restart.click();
      await expect.element(restart).not.toBeInTheDocument();
      await expect
        .element(button(m.settings_system_proxy_system_service_ctrl_stop()))
        .toBeEnabled();
      await expect.element(uninstall).toBeDisabled();
      expect(writes).toEqual(['restart_service']);
    },
  );
  test(
    surface +
      ' shows an ownership problem without offering a version upgrade or service control',
    async ({ onTestFinished }) => {
      const { status, toggle, button, writes } = await mount(
        onTestFinished,
        surface,
        { ...running, phase: 'incompatible', runtime_owned: false },
      );
      await expect
        .element(
          status(
            m.settings_system_proxy_system_service_ctrl_status_unverified(),
          ),
        )
        .toBeVisible();
      await expect.element(toggle).toBeDisabled();
      await expect
        .element(
          button(m.settings_system_proxy_system_service_ctrl_uninstall()),
        )
        .toBeDisabled();
      await expect
        .element(button(m.settings_system_proxy_system_service_ctrl_stop()))
        .not.toBeInTheDocument();
      expect(writes).toEqual([]);
    },
  );
}

for (const surface of ['main', 'legacy'] as const) {
  test(
    surface +
      ' clears stale actions on a failed refresh and recovers from the same page',
    async ({ onTestFinished }) => {
      const { status, button, state, toggle, writes } = await mount(
        onTestFinished,
        surface,
        running,
      );
      const stop = button(m.settings_system_proxy_system_service_ctrl_stop());
      await expect.element(stop).toBeEnabled();
      state.readError = true;
      await button(m.common_refresh()).click();
      await expect
        .element(
          status(m.settings_system_proxy_system_service_ctrl_status_unknown()),
        )
        .toBeVisible();
      await expect.element(stop).not.toBeInTheDocument();
      await expect.element(toggle).toBeDisabled();
      state.readError = false;
      await button(m.common_refresh()).click();
      await expect.element(stop).toBeEnabled();
      await expect.element(toggle).toBeEnabled();
      expect(writes).toEqual([]);
    },
  );

  test(
    surface +
      ' reports a refused stop, refreshes the new phase, and never suggests a manual bypass',
    async ({ onTestFinished }) => {
      const { status, button, state, writes } = await mount(
        onTestFinished,
        surface,
        running,
      );
      state.stopError = true;
      const stop = button(m.settings_system_proxy_system_service_ctrl_stop());
      await stop.click();
      await expect
        .element(
          status(m.settings_system_proxy_system_service_ctrl_status_unknown()),
        )
        .toBeVisible();
      await expect.element(stop).not.toBeInTheDocument();
      await expect.element(button(m.common_refresh())).toBeEnabled();
      expect(effects.message).toHaveBeenCalledWith(
        expect.stringContaining('stop refused'),
        expect.objectContaining({ kind: 'error' }),
      );
      expect(effects.prompt).not.toHaveBeenCalled();
      expect(writes).toEqual(['stop_service']);
    },
  );

  test(
    surface + ' holds all service writes while a restart is in progress',
    async ({ onTestFinished }) => {
      const { status, button, toggle, writes } = await mount(
        onTestFinished,
        surface,
        { ...running, phase: 'restarting' },
        true,
      );
      await expect
        .element(
          status(
            m.settings_system_proxy_system_service_ctrl_status_restarting(),
          ),
        )
        .toBeVisible();
      await expect.element(toggle).toBeDisabled();
      await expect
        .element(
          button(m.settings_system_proxy_system_service_ctrl_action_restart()),
        )
        .not.toBeInTheDocument();
      await expect
        .element(button(m.settings_system_proxy_system_service_ctrl_stop()))
        .not.toBeInTheDocument();
      await expect
        .element(
          button(m.settings_system_proxy_system_service_ctrl_uninstall()),
        )
        .not.toBeInTheDocument();
      expect(writes).toEqual([]);
    },
  );

  test(
    surface +
      ' rejects a stale mode value after a failed settings read and recovers with Refresh',
    async ({ onTestFinished }) => {
      const { button, state, toggle, writes, ui } = await mount(
        onTestFinished,
        surface,
        running,
        true,
        'service',
      );
      await expect.element(toggle).toBeChecked();
      await expect.element(toggle).toBeEnabled();
      state.settingsError = true;
      await toggle.click();
      await expect.element(button(m.common_refresh())).toBeEnabled();
      await expect.element(toggle).toBeDisabled();
      await expect
        .element(
          ui.getByText(m.settings_system_proxy_service_mode_read_failed()),
        )
        .toBeVisible();
      expect(state.enabled).toBe(false);
      state.settingsError = false;
      await button(m.common_refresh()).click();
      await expect.element(toggle).not.toBeChecked();
      await expect.element(toggle).toBeEnabled();
      expect(writes).toEqual(['{"enable_service_mode":false}']);
    },
  );

  test(
    surface +
      ' does not prescribe an upgrade when a running daemon did not answer',
    async ({ onTestFinished }) => {
      const { status, button, toggle, writes } = await mount(
        onTestFinished,
        surface,
        {
          ...unknown,
          phase: 'incompatible',
          runtime_owned: false,
          server: null,
        },
      );
      await expect
        .element(
          status(m.settings_system_proxy_system_service_ctrl_status_unknown()),
        )
        .toBeVisible();
      await expect.element(toggle).toBeDisabled();
      await expect
        .element(
          button(m.settings_system_proxy_system_service_ctrl_uninstall()),
        )
        .not.toBeInTheDocument();
      expect(writes).toEqual([]);
    },
  );
}
