import '@/assets/styles/main.css';
import '@/assets/styles/tailwind.css';
import type { ConfigurationStatus } from '@chimera/interface';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import * as m from '@/paraglide/messages';

const ids = ['a', 'b', 'c', 'd'].map((letter) => letter.repeat(21));
const failedStatus: ConfigurationStatus = {
  event_seq: 1,
  maintenance: null,
  active: null,
  recent_operations: [],
  source_versions: { application: 1, clash: 1, session: 1, profiles: 1 },
  effects: [],
  runtime: {
    health: 'retry_scheduled',
    operation_id: null,
    message: 'refused',
    candidate_snapshot_id: ids[0],
  },
  sources: [
    {
      profile: 'p1',
      name: 'Subscription',
      origin: 'scheduled_refresh',
      outcome: {
        kind: 'rejected',
        code: 'runtime_refused',
        message: 'refused',
        candidate_snapshot_id: ids[1],
      },
      health: 'blocked',
      at: 0,
    },
    {
      profile: 'p2',
      name: 'Watched file',
      origin: 'external_file',
      outcome: {
        kind: 'committed',
        operation_id: null,
        deferred: {
          message: 'materialization completion deferred',
          candidate_snapshot_id: ids[2],
        },
      },
      health: 'retry_scheduled',
      at: 0,
    },
  ],
  refused_changes: [
    {
      origin: 'action_clash_mode',
      message: 'the Clash config change was not committed',
      candidate_snapshot_id: ids[3],
    },
  ],
};

for (const desktop of [true, false]) {
  test(`status shows the cause of deferred completion and ${desktop ? 'opens each exact desktop candidate' : 'offers no browser diagnostics'}`, async ({
    onTestFinished,
  }) => {
    vi.stubGlobal('isTauri', desktop);
    mockWindows('main');
    const opened: unknown[] = [];
    mockIPC(
      (command, params) => {
        if (command === 'get_configuration_status') return failedStatus;
        if (command === 'open_candidate_config_window') {
          opened.push(params);
          return;
        }
        throw new Error('Unexpected command ' + command);
      },
      { shouldMockEvents: true },
    );
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    const { default: ConfigurationStatusPage } =
      await import('@/pages/(main)/main/settings/debug/_modules/configuration-status');
    const view = await render(
      <QueryClientProvider client={client}>
        <ConfigurationStatusPage />
      </QueryClientProvider>,
    );
    onTestFinished(async () => {
      await view.unmount();
      client.clear();
      clearMocks();
      vi.unstubAllGlobals();
    });
    await expect
      .element(view.getByText('Subscription', { exact: true }))
      .toBeVisible();
    await expect
      .element(view.getByText('materialization completion deferred'))
      .toBeVisible();
    await expect
      .element(view.getByText(m.configuration_refused_action_clash_mode()))
      .toBeVisible();
    const buttons = view.getByRole('button', {
      name: m.inspect_candidate_view(),
    });
    if (!desktop) {
      await expect.element(buttons.first()).not.toBeInTheDocument();
      expect(opened).toEqual([]);
      return;
    }
    expect(buttons.elements()).toHaveLength(4);
    for (const [i, snapshotId] of ids.entries()) {
      await buttons.nth(i).click();
      await expect.poll(() => opened[i]).toEqual({ snapshotId });
    }
    expect(opened).toHaveLength(4);
  });
}
