import { ToastProvider } from '@chimera/ui/toast';
import { ActivityProvider } from '@/components/activity/activity-provider';
import { FeedbackProvider } from '@/components/providers/feedback-provider';
import '@/assets/styles/main.css';
import '@/assets/styles/tailwind.css';
import type { ProfileItem_Serialize } from '@chimera/interface';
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
import { BlockTaskProvider } from '@/components/providers/block-task-provider';
import * as m from '@/paraglide/messages';
import { installDiagnosticWindowTheme } from './diagnostic-window-theme';

vi.hoisted(() => vi.stubGlobal('isTauri', true));
beforeEach(() => vi.stubGlobal('isTauri', true));
afterEach(() => vi.unstubAllGlobals());
// The actual save hook, draft and feedback mount here. Monaco has
// its own worker lifecycle outside this browser fixture.
vi.mock('@/components/profiles/profile-monaco-viewer', () => ({
  default: ({
    value,
    onChange,
  }: {
    value?: string;
    onChange?: (value: string) => void;
  }) => (
    <textarea
      aria-label="profile content"
      value={value ?? ''}
      onChange={(event) => onChange?.(event.target.value)}
    />
  ),
}));
vi.mock('@/components/window/window-control', () => ({
  default: () => <div className="h-8 w-35 shrink-0" aria-hidden />,
}));

const candidate = 'a_-012345678901234567';
const profile: ProfileItem_Serialize = {
  uid: 'p1',
  name: 'Local',
  type: 'config',
  config: {
    type: 'file',
    transforms: [],
    source: { type: 'local', binding: { type: 'managed', file: 'p1.yaml' } },
  },
};
const refused = {
  kind: 'commit',
  reason: 'runtime_refused',
  candidate_snapshot_id: candidate,
};

// The desktop transport rejects with the RPC envelope that carries the domain error.
const envelope = {
  kind: 'application_error',
  message: 'opaque',
  domain_error: refused,
};

test.for(['light', 'dark'] as const)(
  'a long failure in the %s editor can be read, copied and retried over the unsaved draft',
  async (mode, { onTestFinished }) => {
    // A long parser error can push the actions below the clipped dialog.
    const reason =
      'parse profile as config: ' +
      'bad mapping '.repeat(75) +
      'at line 1 column 1';
    const copied: unknown[] = [];
    const opened: unknown[] = [];
    await page.viewport(600, 400);
    onTestFinished(async () => {
      await page.viewport(1280, 800);
    });
    mockIPC(
      (command, args) => {
        const method = command;
        const params = args as Record<string, unknown>;
        switch (method) {
          case 'get_profiles':
            return { current: [], items: [profile], folders: [] };
          case 'get_runtime_transform_diagnostics':
            return { revision: 1, output: {}, failure: null };
          case 'read_profile_file':
            return 'mode: rule';
          case 'save_profile_file':
            return Promise.reject({
              ...envelope,
              message: reason + ' https://private.invalid/?hidden',
            });
          case 'plugin:clipboard-manager|write_text':
            copied.push(params.text);
            return null;
          case 'open_candidate_config_window':
            opened.push(params);
            if (opened.length === 1) {
              return Promise.reject('window unavailable');
            }
            return null;
        }
        throw new Error(`Unexpected RPC ${method}`);
      },
      { shouldMockEvents: true },
    );
    mockWindows('profile-editor-p1');
    onTestFinished(installDiagnosticWindowTheme('editor', mode));
    const { Route: EditorPage } =
      await import('@/pages/(editor)/editor/profile/index');
    const client = new QueryClient({
      defaultOptions: {
        queries: { retry: false },
        mutations: { retry: false },
      },
    });
    const root = createRootRoute({
      component: () => (
        <QueryClientProvider client={client}>
          <BlockTaskProvider>
            <TooltipProvider>
              <ToastProvider>
                <ActivityProvider>
                  <FeedbackProvider>
                    <Outlet />
                  </FeedbackProvider>
                </ActivityProvider>
              </ToastProvider>
            </TooltipProvider>
          </BlockTaskProvider>
        </QueryClientProvider>
      ),
    });
    const editor = EditorPage.update({
      id: '/editor/profile/',
      path: '/editor/profile',
      getParentRoute: () => root,
    } as never);
    const router = createRouter({
      routeTree: root.addChildren([editor]),
      history: createMemoryHistory({
        initialEntries: ['/editor/profile?uid=p1'],
      }),
    });
    const view = await render(<RouterProvider router={router as never} />);
    onTestFinished(async () => {
      await view.unmount();
      client.clear();
      clearMocks();
    });

    const content = page.getByRole('textbox', { name: 'profile content' });
    await expect.element(content).toHaveValue('mode: rule');
    await userEvent.fill(content, 'mode: global');
    await userEvent.click(page.getByRole('button', { name: m.common_apply() }));

    await page.getByRole('button', { name: m.common_details() }).click();
    const dialog = page.getByRole('alertdialog');
    await expect.element(dialog).toBeVisible();
    expect(getComputedStyle(dialog.element()).backgroundColor).toBe(
      mode === 'light' ? 'rgb(231, 232, 241)' : 'rgb(29, 32, 38)',
    );
    const viewCandidate = page.getByRole('button', {
      name: m.inspect_candidate_view(),
    });
    const description = dialog
      .getByRole('paragraph')
      .filter({ hasText: 'at line 1 column 1' });
    await expect.element(description).toBeVisible();
    const body = description.element();
    expect(body.scrollHeight).toBeGreaterThan(body.clientHeight);
    expect(body.scrollWidth).toBeLessThanOrEqual(body.clientWidth);
    await description.click();
    await userEvent.keyboard('{End}');
    await expect
      .poll(
        () =>
          body.scrollTop > 0 &&
          Math.ceil(body.scrollTop + body.clientHeight) >= body.scrollHeight,
      )
      .toBe(true);
    expect(dialog.element().textContent).not.toContain('private.invalid');
    expect(
      dialog.element().textContent?.match(/at line 1 column 1/g),
    ).toHaveLength(1);
    await dialog
      .getByRole('button', { name: m.common_copy_error_details() })
      .click();
    await expect.element(dialog.getByText(m.activity_copied())).toBeVisible();
    expect(copied).toEqual(['Error: ' + reason + ' […]']);
    expect(
      viewCandidate.element().getBoundingClientRect().bottom,
    ).toBeLessThanOrEqual(dialog.element().getBoundingClientRect().bottom);
    await viewCandidate.click();
    await expect
      .element(page.getByText('Error: window unavailable'))
      .toBeVisible();
    expect(opened).toEqual([{ snapshotId: candidate }]);
    await viewCandidate.click();
    await expect
      .poll(() => opened)
      .toEqual([{ snapshotId: candidate }, { snapshotId: candidate }]);
    await expect.element(page.getByRole('alertdialog')).not.toBeInTheDocument();
    // The draft stays for another try.
    await expect.element(content).toHaveValue('mode: global');
  },
);

test('a subscription rejection opens the retained configuration over the modal and keeps the private URL in the draft', async ({
  onTestFinished,
}) => {
  mockWindows('main');
  onTestFinished(installDiagnosticWindowTheme('main'));
  const url = 'https://example.invalid/two';
  const opened: unknown[] = [];
  const attempts: string[] = [];
  const subscription = {
    uid: 'subscription-1',
    name: 'Subscription',
    type: 'config',
    config: {
      type: 'file',
      transforms: [],
      source: {
        type: 'remote',
        file: 'subscription.yaml',
        url: 'https://example.invalid/one',
        option: {
          with_proxy: false,
          self_proxy: false,
          update_interval_minutes: 120,
        },
      },
    },
  } satisfies ProfileItem_Serialize;
  mockIPC(
    (command, params) => {
      if (command === 'get_profiles') {
        return {
          current: subscription.uid,
          items: [subscription],
          folders: [],
        };
      }
      if (command === 'open_candidate_config_window') {
        opened.push(params);
        return null;
      }
      attempts.push(command);
      if (command === 'replace_profile_definition' && attempts.length === 1) {
        return Promise.reject({ ...envelope, message: 'refused ' + url });
      }
      if (
        command === 'replace_profile_definition' ||
        command === 'update_profile'
      ) {
        return {
          status: 'committed',
          value: null,
          commits: [],
          notifications_pending: false,
        };
      }
      throw new Error('Unexpected command ' + command);
    },
    { shouldMockEvents: true },
  );
  const { default: SubscriptionUrlEditor } =
    await import('@/pages/(main)/main/profiles/$type/detail/_modules/subscription-url-editor');
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const view = await render(
    <QueryClientProvider client={client}>
      <TooltipProvider>
        <BlockTaskProvider>
          <ToastProvider>
            <ActivityProvider>
              <FeedbackProvider>
                <SubscriptionUrlEditor profile={subscription}>
                  Edit URL
                </SubscriptionUrlEditor>
              </FeedbackProvider>
            </ActivityProvider>
          </ToastProvider>
        </BlockTaskProvider>
      </TooltipProvider>
    </QueryClientProvider>,
  );
  onTestFinished(async () => {
    await view.unmount();
    client.clear();
    clearMocks();
  });
  await page.getByRole('button', { name: 'Edit URL' }).click();
  const field = page.getByRole('dialog').getByRole('textbox');
  await field.fill(url);
  await page.getByRole('button', { name: m.common_save() }).click();
  const details = page.getByRole('alertdialog');
  await expect.element(details).toBeVisible();
  expect(getComputedStyle(details.element()).backgroundColor).toBe(
    'rgb(231, 232, 241)',
  );
  await expect
    .element(
      details.getByText(m.profile_update_failed() + ' Error: refused […]', {
        exact: true,
      }),
    )
    .toBeVisible();
  expect(details.element().textContent).not.toContain(url);
  await details
    .getByRole('button', { name: m.inspect_candidate_view() })
    .click();
  await expect.poll(() => opened).toEqual([{ snapshotId: candidate }]);
  await expect.element(field).toHaveValue(url);
  expect(attempts).toEqual(['replace_profile_definition']);
  await field.fill('https://example.invalid/repaired');
  await page.getByRole('button', { name: m.common_save() }).click();
  await expect.element(page.getByRole('dialog')).not.toBeInTheDocument();
  expect(attempts).toEqual([
    'replace_profile_definition',
    'replace_profile_definition',
    'update_profile',
  ]);
});
