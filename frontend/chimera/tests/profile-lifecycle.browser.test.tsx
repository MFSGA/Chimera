// See docs/testing/contracts/profile-lifecycle.md. Only the native boundary,
// navigation callback and the small activation control are fixtures.
import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import {
  createDefaultRpcTransport,
  createRpcClient,
  RpcProvider,
  useProfile,
  type ProfileQueryResultItem,
} from '@chimera/interface';
import { Modal, ModalTrigger } from '@chimera/ui/modal';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { expect, test, vi, type TestContext } from 'vitest';
import { render } from 'vitest-browser-react';
import { Notice } from '@/components/base';
import { ImportUrlProvider } from '@/components/profile-import/import-url-provider';
import {
  BlockTaskProvider,
  useBlockTaskContext,
} from '@/components/providers/block-task-provider';
import CreateProfileModal from '@/pages/(main)/main/profiles/_modules/create-profile-modal';
import { useActiveProfile } from '@/pages/(main)/main/profiles/_modules/use-active-profile';
import DeleteSection from '@/pages/(main)/main/profiles/$type/detail/_modules/delete-section';
import ProfileNameEditor from '@/pages/(main)/main/profiles/$type/detail/_modules/profile-name-editor';
import * as m from '@/paraglide/messages';

const { ask, message } = vi.hoisted(() => ({
  ask: vi.fn(async () => true),
  message: vi.fn(
    async (_text: string, _options: { kind: string }) => undefined,
  ),
}));
vi.mock('@tauri-apps/plugin-dialog', async (original) => ({
  ...(await original<typeof import('@tauri-apps/plugin-dialog')>()),
  ask,
}));
vi.mock('@/utils/notification', () => ({ message }));

const uid = 'demo';
const url = 'https://example.invalid/private';
const initialProfile = {
  uid,
  name: 'Original',
  desc: '',
  type: 'config',
  config: {
    type: 'file',
    source: { type: 'local', binding: { type: 'managed', file: 'demo.yaml' } },
  },
} satisfies ProfileQueryResultItem;
const receipt = {
  status: 'committed',
  value: null,
  commits: [],
  notifications_pending: false,
};
const keys = [
  'create-profile',
  'import-url',
  'update-profile-name-demo',
  'active-profile-demo',
  'delete-profile-demo',
];

function Status() {
  const { getTask } = useBlockTaskContext();
  return keys.map((key) => (
    <output key={key} data-testid={key}>
      {getTask(key)?.status ?? 'idle'}
    </output>
  ));
}

function Activate({ profile }: { profile: ProfileQueryResultItem }) {
  const active = useActiveProfile(profile);
  return (
    <button disabled={active.isPending} onClick={active.handleClick}>
      {active.isActive ? 'Active' : 'Activate'}
    </button>
  );
}

type Mode = 'local' | 'remote' | 'actions';
function Controls({
  mode,
  onDeleted,
}: {
  mode: Mode;
  onDeleted: () => Promise<void>;
}) {
  const { query } = useProfile();
  const profile = query.data?.items.find((item) => item.uid === uid);
  return (
    <>
      <p>
        {query.data?.items.map((item) => item.name).join(', ') ?? 'Loading'}
      </p>
      <p>{query.data?.items.find((item) => item.uid === 'new-id')?.desc}</p>
      {mode !== 'actions' ? (
        <Modal>
          <ModalTrigger>New</ModalTrigger>
          <CreateProfileModal kind="file" source={mode} />
        </Modal>
      ) : profile ? (
        <>
          <Activate profile={profile} />
          <ProfileNameEditor profile={profile}>Rename</ProfileNameEditor>
          <DeleteSection profile={profile} onDeleted={onDeleted} />
        </>
      ) : (
        <p>Removed</p>
      )}
    </>
  );
}

function fixture() {
  const profiles = {
    current: 'other',
    items: [structuredClone(initialProfile)],
    valid: [],
  };
  const probe = vi.fn(() => ({
    suggested_name: 'Imported',
    classification: { suggested: 'config', evidence: [] },
    accepted: ['config'],
    suggested_update_interval_minutes: null,
    subscription: {},
    content: 'proxies: []',
  }));
  const loseReply = new Set<string>();
  const refuse = new Set<string>();
  const write = vi.fn(
    async (command: string, args: Record<string, unknown>) => {
      if (refuse.has(command)) throw command + ' refused';
      switch (command) {
        case 'activate_profile':
          profiles.current = String(args.uid);
          break;
        case 'delete_profile':
          profiles.items = profiles.items.filter(
            (item) => item.uid !== args.uid,
          );
          break;
        case 'patch_profile_metadata': {
          const item = profiles.items.find(
            (profile) => profile.uid === args.uid,
          );
          if (!item) throw 'no such profile';
          const patch = args.patch as { name: string | null; desc?: string };
          if (patch.name !== null) item.name = patch.name;
          if (patch.desc !== undefined) item.desc = patch.desc;
          break;
        }
        case 'create_profile':
        case 'import_profile': {
          const name =
            command === 'create_profile'
              ? (args.request as { metadata: { name: string } }).metadata.name
              : 'Imported';
          profiles.items.push({ ...initialProfile, uid: 'new-id', name });
          return { ...receipt, value: 'new-id' };
        }
        case 'call_rpc':
          if (args.method === 'clash_api_delete_connections') return null;
      }
      if (loseReply.has(command)) throw new Error('connection interrupted');
      return receipt;
    },
  );
  const unexpected: string[] = [];
  mockIPC((command, params) => {
    if (command === 'get_profiles') return structuredClone(profiles);
    if (command === 'probe_profile_url') return probe();
    const args = params as Record<string, unknown>;
    if (
      [
        'activate_profile',
        'delete_profile',
        'patch_profile_metadata',
        'create_profile',
        'import_profile',
      ].includes(command) ||
      (command === 'call_rpc' && args.method === 'clash_api_delete_connections')
    ) {
      return write(command, args);
    }
    unexpected.push(command);
    throw new Error('Unexpected IPC');
  });
  return { write, probe, unexpected, refuse, loseReply };
}

async function mount(
  onTestFinished: TestContext['onTestFinished'],
  mode: Mode = 'actions',
) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const transport = createDefaultRpcTransport({
    bridge: 'tauri',
    platform: { surface: 'desktop' },
  });
  const rpc = createRpcClient(transport);
  const { write, probe, unexpected, refuse, loseReply } = fixture();
  const onDeleted = vi.fn(async () => undefined);
  onTestFinished(() => {
    message.mockReset();
    ask.mockReset();
    client.clear();
    transport.events.dispose();
    clearMocks();
    expect(unexpected).toEqual([]);
  });
  const view = await render(
    <QueryClientProvider client={client}>
      <RpcProvider rpc={rpc}>
        <BlockTaskProvider>
          <TooltipProvider>
            <ImportUrlProvider>
              <Controls mode={mode} onDeleted={onDeleted} />
              <Status />
            </ImportUrlProvider>
          </TooltipProvider>
        </BlockTaskProvider>
      </RpcProvider>
    </QueryClientProvider>,
  );
  onTestFinished(() => view.unmount());
  const button = (name: string) =>
    view.getByRole('button', { name, exact: true });
  const status = (key: string) => view.getByTestId(key);
  await expect
    .element(view.getByText('Original', { exact: true }))
    .toBeVisible();
  if (mode !== 'actions') await button('New').click();
  return { view, button, status, write, probe, onDeleted, refuse, loseReply };
}

test('activation rejection keeps the previous selection and never runs cleanup', async ({
  onTestFinished,
}) => {
  const { button, status, write } = await mount(onTestFinished);
  const task = status('active-profile-demo');
  write.mockRejectedValueOnce('activation refused');
  await button('Activate').click();
  await expect.poll(() => message.mock.calls.length).toBe(1);
  await expect.element(task).toHaveTextContent('error');
  await expect.element(button('Activate')).toBeEnabled();
  expect(write.mock.calls).toEqual([['activate_profile', { uid }]]);
  expect(message).toHaveBeenCalledWith(
    expect.stringContaining('activation refused'),
    expect.objectContaining({ kind: 'error' }),
  );
  await button('Activate').click();
  await expect.element(button('Active')).toBeEnabled();
  await expect.element(task).toHaveTextContent('success');
  expect(write.mock.calls.slice(1)).toEqual([
    ['activate_profile', { uid }],
    [
      'call_rpc',
      { method: 'clash_api_delete_connections', params: { id: null } },
    ],
  ]);
  await button('Active').click();
  await expect.poll(() => message.mock.calls.length).toBe(3);
  expect(write).toHaveBeenCalledTimes(3);
});

test('delete requires confirmation and never navigates on refusal', async ({
  onTestFinished,
}) => {
  const { view, status, write, onDeleted } = await mount(onTestFinished);
  const remove = view.getByRole('button', {
    name: new RegExp(m.profile_delete_title()),
  });
  const task = status('delete-profile-demo');
  ask.mockResolvedValueOnce(false);
  await remove.click();
  expect(ask).toHaveBeenCalledOnce();
  expect(write).not.toHaveBeenCalled();
  await expect.element(task).toHaveTextContent('idle');
  write.mockRejectedValueOnce('delete refused');
  await remove.click();
  await expect.poll(() => message.mock.calls.length).toBe(1);
  await expect.element(task).toHaveTextContent('error');
  expect(onDeleted).not.toHaveBeenCalled();
  await expect.element(view.getByText('Original')).toBeVisible();
  await remove.click();
  await expect.element(view.getByText('Removed')).toBeVisible();
  await expect.element(task).toHaveTextContent('success');
  expect(write.mock.calls).toEqual([
    ['delete_profile', { uid }],
    ['delete_profile', { uid }],
  ]);
  expect(ask).toHaveBeenCalledTimes(3);
  expect(onDeleted).toHaveBeenCalledOnce();
});

test('invalid and refused renames preserve the original and keep the draft retryable', async ({
  onTestFinished,
}) => {
  const { view, button, status, write } = await mount(onTestFinished);
  const task = status('update-profile-name-demo');
  await button('Rename').click();
  const input = view.getByRole('dialog').getByRole('textbox');
  const save = button(m.common_save());
  await input.fill('   ');
  await save.click();
  await expect.element(input).toHaveAttribute('aria-invalid', 'true');
  expect(write).not.toHaveBeenCalled();
  expect(task.element().textContent).toBe('idle');
  await expect
    .element(view.getByText(m.profile_create_config_name_required()))
    .toBeVisible();
  expect(message).not.toHaveBeenCalled();
  await input.fill('  New name  ');
  const pending = Promise.withResolvers<null>();
  onTestFinished(() => pending.resolve(null));
  write.mockImplementationOnce(() => pending.promise);
  await save.click();
  await expect.element(task).toHaveTextContent('pending');
  await expect.element(save).toBeDisabled();
  await expect.element(input).toBeDisabled();
  await expect.element(button(m.common_cancel())).toBeDisabled();
  pending.reject('rename refused');
  await expect.element(task).toHaveTextContent('error');
  expect(message).toHaveBeenCalledWith(
    expect.stringContaining('rename refused'),
    expect.objectContaining({ kind: 'error' }),
  );
  await expect.element(input).toHaveValue('  New name  ');
  await expect.element(view.getByText('Original')).toBeVisible();
  await save.click();
  await expect.element(view.getByRole('dialog')).not.toBeInTheDocument();
  await expect.element(task).toHaveTextContent('success');
  await expect.element(view.getByText('New name')).toBeVisible();
  const mutation = [
    'patch_profile_metadata',
    { uid, patch: { name: 'New name' } },
  ];
  expect(write.mock.calls).toEqual([mutation, mutation]);
});

test('manual creation can retry after a refusal without losing input', async ({
  onTestFinished,
}) => {
  const { view, button, status, write } = await mount(onTestFinished, 'local');
  const submit = button(m.common_submit());
  const name = view.getByRole('textbox', {
    name: m.profile_form_name_label(),
    exact: true,
  });
  await name.fill('Retry me');
  write.mockRejectedValueOnce('create refused');
  await submit.click();
  await expect.poll(() => message.mock.calls.length).toBe(1);
  await expect.element(status('create-profile')).toHaveTextContent('error');
  await expect.element(name).toHaveValue('Retry me');
  await submit.click();
  await expect.element(view.getByRole('dialog')).not.toBeInTheDocument();
  await expect.element(view.getByText('Original, Retry me')).toBeVisible();
  await expect.element(status('create-profile')).toHaveTextContent('success');
  expect(write.mock.calls.map(([method]) => method)).toEqual([
    'create_profile',
    'create_profile',
  ]);
});

test('cancelling URL import never completes a create task', async ({
  onTestFinished,
}) => {
  const { view, button, status, write, probe } = await mount(
    onTestFinished,
    'remote',
  );
  const submit = button(m.common_submit());
  const input = view.getByRole('textbox', {
    name: m.profile_form_url_label(),
    exact: true,
  });
  await input.fill(url);
  await submit.click();
  await expect.element(button(m.profile_import_url_confirm())).toBeEnabled();
  await button(m.common_cancel()).click();
  await expect.element(submit).toBeEnabled();
  await expect.element(input).toHaveValue(url);
  expect(probe).toHaveBeenCalledOnce();
  expect(write).not.toHaveBeenCalled();
  expect(status('create-profile').element().textContent).toBe('idle');
  expect(status('import-url').element().textContent).toBe('idle');
});

test('the URL confirmation owns the actual task through failure and retry', async ({
  onTestFinished,
}) => {
  const { view, button, status, write, probe } = await mount(
    onTestFinished,
    'remote',
  );
  const first = Promise.withResolvers<null>();
  onTestFinished(() => first.resolve(null));
  write.mockImplementationOnce(() => first.promise);
  const input = view.getByRole('textbox', {
    name: m.profile_form_url_label(),
    exact: true,
  });
  await input.fill('file:///invalid');
  await button(m.common_submit()).click();
  await expect.element(input).toHaveAttribute('aria-invalid', 'true');
  expect(probe).not.toHaveBeenCalled();
  expect(write).not.toHaveBeenCalled();
  await input.fill(url);
  await button(m.common_submit()).click();
  const confirm = button(m.profile_import_url_confirm());
  await confirm.click();
  await expect.element(status('import-url')).toHaveTextContent('pending');
  await expect.element(button(m.common_cancel())).toBeDisabled();
  await expect.element(confirm).toBeDisabled();
  first.reject('import refused at ' + url);
  await expect.poll(() => message.mock.calls.length).toBe(1);
  await expect.element(confirm).toBeEnabled();
  await expect.element(status('import-url')).toHaveTextContent('error');
  expect(message.mock.calls[0][0]).not.toContain(url);
  await confirm.click();
  await expect.element(view.getByRole('dialog')).not.toBeInTheDocument();
  await expect.element(view.getByText('Original, Imported')).toBeVisible();
  await expect.element(status('import-url')).toHaveTextContent('success');
  expect(probe).toHaveBeenCalledOnce();
  expect(write.mock.calls.map(([command]) => command)).toEqual([
    'import_profile',
    'import_profile',
  ]);
  expect(write.mock.calls[0][1]).toMatchObject({
    url,
    name: null,
    transform: null,
    folder: null,
  });
  expect(write.mock.calls[1]).toEqual(write.mock.calls[0]);
});

for (const failure of ['refusal', 'lost reply'] as const) {
  test(
    'the import stays committed and both forms close on description patch ' +
      failure,
    async ({ onTestFinished }) => {
      const { view, button, status, write, refuse, loseReply } = await mount(
        onTestFinished,
        'remote',
      );
      (failure === 'refusal' ? refuse : loseReply).add(
        'patch_profile_metadata',
      );
      await view
        .getByRole('textbox', { name: m.profile_form_url_label(), exact: true })
        .fill(url);
      await view
        .getByRole('textbox', {
          name: m.profile_form_desc_label(),
          exact: true,
        })
        .fill('New note');
      await button(m.common_submit()).click();
      await button(m.profile_import_url_confirm()).click();
      await expect.element(view.getByRole('dialog')).not.toBeInTheDocument();
      await expect.element(view.getByText('Original, Imported')).toBeVisible();
      await expect.element(status('import-url')).toHaveTextContent('success');
      expect(write.mock.calls).toEqual([
        ['import_profile', expect.objectContaining({ url })],
        [
          'patch_profile_metadata',
          { uid: 'new-id', patch: { name: null, desc: 'New note' } },
        ],
      ]);
      if (failure === 'lost reply') {
        await expect.element(view.getByText('New note')).toBeVisible();
        expect(message).toHaveBeenCalledExactlyOnceWith(
          m.profile_import_description_unconfirmed(),
          expect.objectContaining({ kind: 'warning' }),
        );
        return;
      }
      expect(message).toHaveBeenCalledExactlyOnceWith(
        m.profile_import_rename_failed_message({
          error: 'Error: patch_profile_metadata refused',
        }),
        expect.objectContaining({ kind: 'warning' }),
      );
    },
  );
}

test('connection cleanup is best effort after successful activation', async ({
  onTestFinished,
}) => {
  const { button, status, write, refuse } = await mount(onTestFinished);
  refuse.add('call_rpc');
  await button('Activate').click();
  await expect.element(button('Active')).toBeEnabled();
  await expect
    .element(status('active-profile-demo'))
    .toHaveTextContent('success');
  expect(write.mock.calls.map(([method]) => method)).toEqual([
    'activate_profile',
    'call_rpc',
  ]);
  expect(message).toHaveBeenCalledExactlyOnceWith(
    m.profile_active_title_success({ name: 'Original' }),
    expect.objectContaining({ kind: 'info' }),
  );
});

test('navigation failure after deletion does not report the deletion as failed', async ({
  onTestFinished,
}) => {
  const { view, status, write, onDeleted } = await mount(onTestFinished);
  onDeleted.mockRejectedValueOnce(new Error('navigation failed'));
  await view
    .getByRole('button', { name: new RegExp(m.profile_delete_title()) })
    .click();
  await expect.element(view.getByText('Removed')).toBeVisible();
  await expect
    .element(status('delete-profile-demo'))
    .toHaveTextContent('success');
  expect(write.mock.calls).toEqual([['delete_profile', { uid }]]);
  expect(onDeleted).toHaveBeenCalledOnce();
  expect(message).toHaveBeenCalledExactlyOnceWith(
    m.profile_deleted_navigation_failed({ error: 'Error: navigation failed' }),
    expect.objectContaining({ kind: 'warning' }),
  );
});

test('a broken confirmation dialog never authorizes a delete', async ({
  onTestFinished,
}) => {
  const { view, status, write, onDeleted } = await mount(onTestFinished);
  ask.mockRejectedValueOnce(new Error('confirmation unavailable'));
  await view
    .getByRole('button', { name: new RegExp(m.profile_delete_title()) })
    .click();
  await expect.poll(() => message.mock.calls.length).toBe(1);
  expect(message).toHaveBeenCalledWith(
    expect.stringContaining('confirmation unavailable'),
    expect.objectContaining({ kind: 'error' }),
  );
  await expect.element(status('delete-profile-demo')).toHaveTextContent('idle');
  expect(write).not.toHaveBeenCalled();
  expect(onDeleted).not.toHaveBeenCalled();
  await expect.element(view.getByText('Original')).toBeVisible();
});

test('a lost success dialog cannot turn committed activation into a failure', async ({
  onTestFinished,
}) => {
  const { button, status, write } = await mount(onTestFinished);
  const fallback = vi.spyOn(Notice, 'info').mockImplementation(() => {});
  onTestFinished(() => fallback.mockRestore());
  message.mockRejectedValueOnce(new Error('dialog unavailable'));
  await button('Activate').click();
  await expect.poll(() => fallback.mock.calls.length).toBe(1);
  expect(fallback).toHaveBeenCalledWith(
    m.profile_active_title_success({ name: 'Original' }),
  );
  await expect
    .element(status('active-profile-demo'))
    .toHaveTextContent('success');
  await expect.element(button('Active')).toBeEnabled();
  expect(write.mock.calls.map(([method]) => method)).toEqual([
    'activate_profile',
    'call_rpc',
  ]);
});

test('a lost deletion reply re-reads the list without replaying the command', async ({
  onTestFinished,
}) => {
  const { view, status, write, onDeleted, loseReply } =
    await mount(onTestFinished);
  loseReply.add('delete_profile');
  await view
    .getByRole('button', { name: new RegExp(m.profile_delete_title()) })
    .click();
  await expect.poll(() => message.mock.calls.length).toBe(1);
  expect(message).toHaveBeenCalledExactlyOnceWith(
    m.configuration_unconfirmed(),
    expect.objectContaining({ kind: 'warning' }),
  );
  await expect.element(view.getByText('Removed')).toBeVisible();
  await expect
    .element(status('delete-profile-demo'))
    .toHaveTextContent('error');
  expect(write.mock.calls).toEqual([['delete_profile', { uid }]]);
  expect(onDeleted).not.toHaveBeenCalled();
});

test('degraded activation keeps the committed selection without a success dialog', async ({
  onTestFinished,
}) => {
  const { button, status, write } = await mount(onTestFinished);
  const apply = write.getMockImplementation()!;
  write.mockImplementationOnce(async (command, args) => {
    await apply(command, args);
    return {
      ...receipt,
      status: 'committed_degraded',
      degradations: [{ code: 'fixture', message: 'cleanup deferred' }],
    };
  });
  await button('Activate').click();
  await expect.element(button('Active')).toBeEnabled();
  await expect
    .element(status('active-profile-demo'))
    .toHaveTextContent('success');
  expect(write.mock.calls.map(([method]) => method)).toEqual([
    'activate_profile',
    'call_rpc',
  ]);
  expect(message).not.toHaveBeenCalled();
});
