import '@/assets/styles/main.css';
import '@/assets/styles/tailwind.css';
import type { RuntimeInspection } from '@chimera/interface';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from '@tanstack/react-router';
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import { page, userEvent } from 'vitest/browser';
import * as m from '@/paraglide/messages';
import { getLocale, overwriteGetLocale } from '@/paraglide/runtime';
import { installDiagnosticWindowTheme } from './diagnostic-window-theme';

vi.hoisted(() => vi.stubGlobal('isTauri', true));
beforeEach(() => vi.stubGlobal('isTauri', true));
afterEach(() => vi.unstubAllGlobals());
vi.mock('@/components/window/window-control', () => ({
  default: () => <div className="h-8 w-35 shrink-0" aria-hidden />,
}));

const id = 'a'.repeat(21);
const summary: RuntimeInspection = {
  snapshot_id: id,
  revision: 'candidate-1',
  target_core: 'mihomo',
  applied: false,
  effective_pending: false,
  effective_revision: null,
  root_id: 0,
  final_id: 1,
  nodes: [
    {
      id: 0,
      tag: { kind: 'bare_root' },
      next: [1],
      has_logs: false,
      max_log_level: null,
      changed_fields: null,
    },
    {
      id: 1,
      tag: {
        kind: 'builtin_step',
        data: { selected_profile_id: null, step: 'managed_settings' },
      },
      next: [],
      has_logs: true,
      max_log_level: 'warn',
      changed_fields: ['mode'],
    },
  ],
};
const contributor = {
  kind: 'composition_contributor',
  data: { composition_id: 'group', contributor_index: 0 },
} as const;
const seed = summary.nodes[0];
const composition: RuntimeInspection = {
  ...summary,
  final_id: 3,
  nodes: [
    {
      ...seed,
      id: 0,
      tag: {
        kind: 'composition_root',
        data: { profile_id: 'group', base: null },
      },
      next: [3],
    },
    {
      ...seed,
      id: 1,
      tag: {
        kind: 'file_config_root',
        data: { profile_id: 'member', role: contributor },
      },
      next: [2],
    },
    {
      ...seed,
      id: 2,
      tag: {
        kind: 'scoped_transform',
        data: {
          host_profile_id: 'member',
          role: contributor,
          transform_profile_id: 'overlay',
          transform_kind: { type: 'overlay' },
          step_index: 0,
        },
      },
      next: [3],
    },
    {
      ...seed,
      id: 3,
      tag: {
        kind: 'extend_proxies_step',
        data: {
          composition_id: 'group',
          contributor_profile_id: 'member',
          contributor_index: 0,
        },
      },
      next: [],
    },
  ],
};
const stale = { kind: 'runtime_snapshot_changed' };
const staleEnvelope = {
  kind: 'application_error',
  message: 'opaque',
  domain_error: stale,
};

const member = { uid: 'member', name: 'Member profile' };

async function open(
  mode: 'ready' | 'stale' | 'node-stale' | 'halted' | 'composition',
  onTestFinished: (cleanup: () => Promise<void>) => void,
  width = 1100,
  height = 720,
  reason = 'the member file could not be read',
) {
  const calls: { method: string; params: Record<string, unknown> }[] = [];
  mockIPC(
    (command, args) => {
      const call = { method: command, params: args as Record<string, unknown> };
      if (command === 'get_profiles') {
        return { items: [member], current: [], global_transforms: [] };
      }
      calls.push(call);
      if (call.method === 'inspect_candidate_runtime') {
        expect(call.params).toEqual({ snapshotId: id });
        if (mode === 'stale') return Promise.reject(staleEnvelope);
        return {
          inspection: mode === 'composition' ? composition : summary,
          halted:
            mode === 'halted' || mode === 'composition'
              ? {
                  step: { kind: 'profile', profile_id: member.uid },
                  reason,
                }
              : null,
          stage: 'built',
        };
      }
      if (call.method === 'inspect_candidate_node') {
        if (mode === 'composition') {
          expect(call.params.snapshotId).toBe(id);
          return {
            yaml:
              call.params.nodeId === 3
                ? 'mainline: complete'
                : 'branch: member',
            diff: null,
            logs: [],
          };
        }
        if (mode === 'halted' && call.params.nodeId === 0) {
          expect(call.params.snapshotId).toBe(id);
          return { yaml: 'mode: direct', diff: null, logs: [] };
        }
        expect(call.params).toEqual({ snapshotId: id, nodeId: 1 });
        if (mode === 'node-stale') return Promise.reject(staleEnvelope);
        return {
          yaml: 'mode: rule',
          diff: {
            parent_id: 0,
            hunks: [
              {
                old_start: 1,
                old_lines: 1,
                new_start: 1,
                new_lines: 1,
                lines: ['-mode: direct', '+mode: rule'],
              },
            ],
          },
          logs: [{ level: 'warn', message: 'opaque build log' }],
        };
      }
      throw new Error(`Unexpected RPC ${call.method}`);
    },
    { shouldMockEvents: true },
  );
  mockWindows('candidate-config-' + id);
  onTestFinished(installDiagnosticWindowTheme('candidate'));
  const { Route: WindowPage } =
    await import('@/pages/(inspector)/candidate-config/index');
  const { Route: WindowLayout } =
    await import('@/pages/(inspector)/candidate-config/route');
  await page.viewport(width, height);
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  const root = createRootRoute({
    component: () => (
      <QueryClientProvider client={client}>
        <TooltipProvider>
          <Outlet />
        </TooltipProvider>
      </QueryClientProvider>
    ),
  });
  const layout = WindowLayout.update({
    id: '/candidate-config',
    path: '/candidate-config',
    getParentRoute: () => root,
  } as never);
  const index = WindowPage.update({
    id: '/',
    path: '/',
    getParentRoute: () => layout,
  } as never);
  const router = createRouter({
    routeTree: root.addChildren([layout.addChildren([index])]),
    history: createMemoryHistory({
      initialEntries: [`/candidate-config?id=${id}`],
    }),
  });
  const view = await render(<RouterProvider router={router as never} />);
  onTestFinished(async () => {
    await view.unmount();
    client.clear();
    clearMocks();
    await page.viewport(1280, 800);
  });
  return { view, calls };
}

test('the candidate window loads its summary, output, diff and logs without runtime queries', async ({
  onTestFinished,
}) => {
  const ui = await open('ready', onTestFinished);
  await expect
    .element(page.getByText('mode: rule', { exact: true }))
    .toBeVisible();
  const output = page.getByRole('region', { name: m.inspect_yaml() });
  expect
    .soft(getComputedStyle(output.element()).backgroundColor)
    .toBe('rgb(255, 255, 255)');
  expect(ui.calls.map((call) => call.method)).toEqual([
    'inspect_candidate_runtime',
    'inspect_candidate_node',
  ]);
  await expect
    .element(page.getByRole('heading', { name: m.inspect_candidate_title() }))
    .toBeVisible();
  expect(
    ui.view.container.querySelector('a[href^="/main/profiles"]'),
  ).toBeNull();
  await expect
    .element(page.getByRole('button', { name: m.inspect_refresh() }))
    .not.toBeInTheDocument();
  await expect
    .element(page.getByRole('radio', { name: m.inspect_snapshot_latest() }))
    .not.toBeInTheDocument();
  await userEvent.click(
    page.getByRole('tab', { name: m.inspect_tab_changes() }),
  );
  await expect
    .element(page.getByText('mode: direct', { exact: true }))
    .toBeVisible();
  const diff = page.getByRole('region', { name: m.inspect_diff() });
  expect
    .soft(getComputedStyle(diff.element()).backgroundColor)
    .toBe('rgb(255, 255, 255)');
  const added = diff.getByRole('row').filter({ hasText: 'mode: rule' });
  const plus = added.getByRole('cell', { name: '+', exact: true });
  await expect.element(plus).toBeVisible();
  // Keep the addition marker and row tint from the reference palette.
  expect.soft(getComputedStyle(plus.element()).color).toBe('rgb(27, 109, 59)');
  expect(getComputedStyle(added.element()).backgroundColor).not.toBe(
    'rgba(0, 0, 0, 0)',
  );
  await userEvent.click(
    page.getByRole('tab', { name: new RegExp(`^${m.inspect_tab_logs()}`) }),
  );
  await expect.element(page.getByText('opaque build log')).toBeVisible();
});

for (const mode of ['stale', 'node-stale'] as const) {
  test(`the candidate window shows unavailable when ${mode}`, async ({
    onTestFinished,
  }) => {
    const ui = await open(mode, onTestFinished);
    await expect
      .element(page.getByText(m.inspect_candidate_unavailable()))
      .toBeVisible();
    expect(
      ui.view.container.querySelector('[data-slot="inspect-step-detail"]'),
    ).toBeNull();
    expect(ui.calls.map((call) => call.method)).toEqual(
      mode === 'stale'
        ? ['inspect_candidate_runtime']
        : ['inspect_candidate_runtime', 'inspect_candidate_node'],
    );
  });
}

test.for(['en', 'ja', 'ru', 'zh-cn', 'zh-tw'] as const)(
  'the unavailable window fits a narrow screen in %s',
  async (locale, { onTestFinished }) => {
    const previousGetLocale = getLocale;
    overwriteGetLocale(() => locale);
    onTestFinished(() => overwriteGetLocale(previousGetLocale));
    const ui = await open('stale', onTestFinished, 400);
    await expect
      .element(page.getByText(m.inspect_candidate_unavailable()))
      .toBeVisible();
    await expect
      .element(page.getByRole('heading', { name: m.inspect_candidate_title() }))
      .toBeVisible();
    expect(
      ui.view.container.querySelector('[data-slot="candidate-config-window"]')!
        .scrollWidth,
    ).toBeLessThanOrEqual(400);
    expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(400);
  },
);

test('a stopped candidate names the step it could not run by its profile name', async ({
  onTestFinished,
}) => {
  await open('halted', onTestFinished);
  await expect
    .element(
      page.getByText(m.inspect_candidate_halted_at({ step: member.name })),
    )
    .toBeVisible();
});

test('a halted composition starts with the last completed mainline output even when a scoped transform sorts later', async ({
  onTestFinished,
}) => {
  const ui = await open('composition', onTestFinished);
  const heading = page.getByRole('heading', {
    name: new RegExp(m.inspect_tag_extend()),
  });
  await expect.element(heading).toBeVisible();
  await expect
    .element(heading.getByText(member.name, { exact: true }))
    .toBeVisible();
  await expect
    .element(heading.getByRole('button', { name: member.name }))
    .not.toBeInTheDocument();
  await page.getByRole('tab', { name: m.inspect_tab_output() }).click();
  await expect
    .element(page.getByText('mainline: complete', { exact: true }))
    .toBeVisible();
  expect(
    ui.calls
      .filter((call) => call.method === 'inspect_candidate_node')
      .map((call) => call.params.nodeId),
  ).toEqual([3]);
  await expect
    .element(
      page.getByText(m.inspect_candidate_halted_at({ step: member.name })),
    )
    .toBeVisible();
});

// CandidateConfigWindow permits 400 by 500. Parser messages may include
// the rejected scalar, so the reason must scroll without hiding the result.
test.for(['zh-cn', 'ru'] as const)(
  'a long failure leaves the steps and their output usable at minimum size in %s',
  async (locale, { onTestFinished }) => {
    const previousGetLocale = getLocale;
    overwriteGetLocale(() => locale);
    onTestFinished(() => overwriteGetLocale(previousGetLocale));
    const reason =
      'parse profile member as config: invalid type: string "' +
      'not a mapping '.repeat(35) +
      '", expected a mapping at line 1 column 1';
    await open('halted', onTestFinished, 400, 500, reason);
    const notice = page.getByRole('note');
    await expect.element(notice).toBeVisible();
    expect(notice.element().textContent).toContain(reason);
    const change = page.getByText('mode: direct', { exact: true });
    await expect.element(change).toBeVisible();
    expect(change.element().getBoundingClientRect().bottom).toBeLessThanOrEqual(
      window.innerHeight,
    );
    await notice.click();
    await userEvent.keyboard('{End}');
    await expect
      .poll(() => {
        const { scrollHeight, scrollTop, clientHeight } = notice.element();
        return (
          scrollTop > 0 && Math.ceil(scrollTop + clientHeight) >= scrollHeight
        );
      })
      .toBe(true);
    await page.getByRole('tab', { name: m.inspect_tab_output() }).click();
    await expect
      .element(page.getByText('mode: rule', { exact: true }))
      .toBeVisible();
    await page
      .getByRole('tab', {
        name: m.inspect_tab_logs_count({ count: 1 }),
        exact: true,
      })
      .click();
    await expect.element(page.getByText('opaque build log')).toBeVisible();

    await page.getByRole('radio', { name: m.inspect_view_graph() }).click();
    const graph = page.getByRole('group', { name: m.inspect_steps() });
    await graph.getByRole('button', { name: m.inspect_tag_bare() }).click();
    await page.getByRole('tab', { name: m.inspect_tab_output() }).click();
    await expect
      .element(page.getByText('mode: direct', { exact: true }))
      .toBeVisible();
  },
);
