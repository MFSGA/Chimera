/**
 * Start with one remote profile. Click a real subscription control against
 * deferred Tauri IPC. A refusal must reach the task store, report once and
 * leave the saved view available for retry. The accepted retry must refetch
 * the changed profile. These fixtures do not exercise disk or network I/O.
 */
import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import { useProfile, type ProfileQueryResultItem } from '@chimera/interface';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import type { ReactNode } from 'react';
import { expect, test, vi, type TestContext } from 'vitest';
import { render } from 'vitest-browser-react';
import {
  BlockTaskProvider,
  useBlockTaskContext,
} from '@/components/providers/block-task-provider';
import { ProfileCardUpdate } from '@/pages/(main)/main/profiles/_modules/profile-card-subscription';
import SubscriptionUrlEditor from '@/pages/(main)/main/profiles/$type/detail/_modules/subscription-url-editor';
import UpdateOptionEditor from '@/pages/(main)/main/profiles/$type/detail/_modules/update-option-editor';
import * as m from '@/paraglide/messages';

const message = vi.hoisted(() => vi.fn(async () => undefined));
vi.mock('@/utils/notification', () => ({ message }));

const uid = 'subscription-1';
const committed = {
  status: 'committed',
  value: null,
  commits: [],
  notifications_pending: false,
};

async function mount(
  onTestFinished: TestContext['onTestFinished'],
  taskKey: string,
  controls: (profile: ProfileQueryResultItem) => ReactNode,
) {
  const profile = {
    uid,
    name: 'Version one',
    type: 'config',
    config: {
      type: 'file',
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
  } satisfies ProfileQueryResultItem;
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const first = Promise.withResolvers<unknown>();
  const save = vi.fn(async () => {
    profile.name = 'Version two';
    return committed;
  });
  save.mockImplementationOnce(async () => {
    await first.promise;
    return committed;
  });
  const replace = vi.fn((definition: { config: typeof profile.config }) => {
    profile.config = definition.config;
    return committed;
  });
  const mutation = vi.fn((method: string, params: unknown) => {
    if (method === 'replace_profile_definition') {
      const { definition } = params as {
        definition: { config: typeof profile.config };
      };
      return replace(definition);
    }
    return save();
  });
  onTestFinished(() => {
    first.resolve(null);
    client.clear();
    clearMocks();
    message.mockReset();
  });
  mockIPC((method, params) => {
    if (method === 'get_profiles') {
      return { current: uid, items: [structuredClone(profile)], valid: [] };
    }
    return mutation(method, params);
  });

  function Profile() {
    const { query } = useProfile();
    const task = useBlockTaskContext().getTask(taskKey);
    const current = query.data?.items.find((item) => item.uid === uid);
    if (!current) return null;
    return (
      <>
        <output data-testid="task-state">
          {task?.status ?? 'idle'}
          {task?.error && ` ${task.error.message}`}
        </output>
        <p>{current.name}</p>
        {controls(current)}
      </>
    );
  }

  const view = await render(
    <QueryClientProvider client={client}>
      <BlockTaskProvider>
        <TooltipProvider>
          <Profile />
        </TooltipProvider>
      </BlockTaskProvider>
    </QueryClientProvider>,
  );
  onTestFinished(() => view.unmount());
  await expect.element(view.getByText('Version one')).toBeVisible();
  const status = view.getByTestId('task-state');
  await expect.element(status).toHaveTextContent('idle');
  return { view, first, mutation, status, replace };
}

test('manual refresh records a rejected update and can retry the same subscription', async ({
  onTestFinished,
}) => {
  const { view, first, mutation, status } = await mount(
    onTestFinished,
    'update-remote-profile-' + uid,
    (profile) => (
      <ProfileCardUpdate profile={profile} disabled={false} detail />
    ),
  );
  const refresh = view.getByRole('button', {
    name: m.profile_subscription_update(),
  });
  await refresh.click();
  await expect.element(status).toHaveTextContent('pending');
  const request = ['update_profile', { uid, option: null }];
  expect(mutation.mock.calls).toEqual([request]);
  first.reject('refresh refused');
  await expect
    .element(status)
    .toHaveTextContent('error Error: refresh refused');
  await expect.element(view.getByText('Version one')).toBeVisible();
  expect(message).toHaveBeenCalledExactlyOnceWith('Error: refresh refused', {
    title: m.profile_card_update_failed(),
    kind: 'error',
  });

  await refresh.click();
  await expect.poll(() => status.element().textContent).toBe('success');
  await expect.element(view.getByText('Version two')).toBeVisible();
  expect(mutation.mock.calls).toEqual([request, request]);
  expect(message).toHaveBeenCalledTimes(1);
});

test('invalid URLs start no task and a failed download keeps the new URL available for retry', async ({
  onTestFinished,
}) => {
  const { view, first, mutation, status } = await mount(
    onTestFinished,
    'update-remote-profile-url-' + uid,
    (profile) => (
      <SubscriptionUrlEditor profile={profile}>Edit URL</SubscriptionUrlEditor>
    ),
  );
  await view.getByRole('button', { name: 'Edit URL' }).click();
  const dialog = view.getByRole('dialog');
  const input = dialog.getByRole('textbox');
  const save = dialog.getByRole('button', { name: m.common_save() });
  await expect.element(input).toHaveValue('https://example.invalid/one');
  await input.fill('file:///invalid');
  await save.click();
  await expect.element(input).toHaveAttribute('aria-invalid', 'true');
  await expect.element(status).toHaveTextContent('idle');
  expect(mutation).not.toHaveBeenCalled();
  expect(message).toHaveBeenCalledTimes(1);

  const url = 'https://example.invalid/two';
  await input.fill(url);
  await save.click();
  await expect
    .poll(() => mutation.mock.calls.map(([method]) => method))
    .toEqual(['replace_profile_definition', 'update_profile']);
  expect(mutation).toHaveBeenCalledWith(
    'replace_profile_definition',
    expect.objectContaining({
      uid,
      definition: expect.objectContaining({
        config: expect.objectContaining({
          source: expect.objectContaining({ url }),
        }),
      }),
    }),
  );
  await expect.element(status).toHaveTextContent('pending');
  await expect.element(save).toBeDisabled();
  first.reject('download refused at ' + url);
  await expect
    .element(status)
    .toHaveTextContent('error Error: download refused at ' + url);
  await expect.element(input).toHaveValue(url);
  expect(message).toHaveBeenLastCalledWith(
    expect.stringContaining('download refused'),
    {
      title: m.profile_error_title(),
      kind: 'error',
    },
  );
  const notification = message.mock.calls.at(-1);
  expect(notification).toContainEqual(
    expect.stringContaining(
      m.profile_subscription_url_saved_refresh_unconfirmed(),
    ),
  );
  expect(JSON.stringify(notification)).not.toContain(url);
  await save.click();
  await expect.element(dialog).not.toBeInTheDocument();
  expect(mutation.mock.calls.map(([method]) => method)).toEqual([
    'replace_profile_definition',
    'update_profile',
    'update_profile',
  ]);
  await expect.poll(() => status.element().textContent).toBe('success');
  await expect.element(view.getByText('Version two')).toBeVisible();
  expect(message).toHaveBeenCalledTimes(2);
});

test('the options editor owns a separate task and keeps its dialog open on rejection', async ({
  onTestFinished,
}) => {
  const { view, first, mutation, status } = await mount(
    onTestFinished,
    'update-remote-profile-options-' + uid + '-all',
    (profile) => (
      <UpdateOptionEditor profile={profile}>Edit options</UpdateOptionEditor>
    ),
  );
  await view.getByRole('button', { name: 'Edit options' }).click();
  const dialog = view.getByRole('dialog');
  const save = dialog.getByRole('button', { name: m.common_save() });
  await save.click();
  const request = [
    'patch_remote_profile_options',
    {
      uid,
      patch: {
        user_agent: null,
        with_proxy: false,
        self_proxy: false,
        update_interval_minutes: 120,
      },
    },
  ];
  await expect.poll(() => mutation.mock.calls).toEqual([request]);
  await expect.element(status).toHaveTextContent('pending');
  await expect.element(save).toBeDisabled();
  await expect
    .element(dialog.getByRole('button', { name: m.common_cancel() }))
    .toBeDisabled();
  first.reject('options refused');
  await expect
    .element(status)
    .toHaveTextContent('error Error: options refused');
  await expect.element(save).toBeEnabled();
  expect(message).toHaveBeenCalledExactlyOnceWith(
    expect.stringContaining('options refused'),
    {
      title: m.common_error(),
      kind: 'error',
    },
  );
  await save.click();
  await expect.element(dialog).not.toBeInTheDocument();
  await expect.poll(() => status.element().textContent).toBe('success');
  expect(mutation.mock.calls).toEqual([request, request]);
  expect(message).toHaveBeenCalledTimes(1);
});

test('a refused URL change never starts a download or claims the URL was saved', async ({
  onTestFinished,
}) => {
  const { view, mutation, status, replace } = await mount(
    onTestFinished,
    'update-remote-profile-url-' + uid,
    (profile) => (
      <SubscriptionUrlEditor profile={profile}>Edit URL</SubscriptionUrlEditor>
    ),
  );
  replace.mockImplementationOnce(() => {
    throw 'definition refused';
  });
  await view.getByRole('button', { name: 'Edit URL' }).click();
  const dialog = view.getByRole('dialog');
  const url = 'https://example.invalid/two';
  await dialog.getByRole('textbox').fill(url);
  await dialog.getByRole('button', { name: m.common_save() }).click();
  await expect
    .element(status)
    .toHaveTextContent('error Error: definition refused');
  await expect.element(dialog.getByRole('textbox')).toHaveValue(url);
  expect(message).toHaveBeenCalledExactlyOnceWith(
    expect.stringContaining(m.profile_update_failed()),
    { title: m.profile_error_title(), kind: 'error' },
  );
  expect(mutation.mock.calls.map(([method]) => method)).toEqual([
    'replace_profile_definition',
  ]);
});
