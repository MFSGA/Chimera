import { ToastProvider } from '@chimera/ui/toast';
import { ActivityProvider } from '@/components/activity/activity-provider';
import { FeedbackProvider } from '@/components/providers/feedback-provider';
import '@/assets/styles/main.css';
import '@/assets/styles/tailwind.css';
import { useProfile, type ProfileItem_Serialize } from '@chimera/interface';
import { createMDYTheme } from '@chimera/ui';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { ThemeProvider } from '@mui/material/styles';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import { page, userEvent } from 'vitest/browser';
import { ActivityEntry } from '@/components/activity/activity-entry';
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

// Do not attach live connection streams or perform any host operations.
// The real legacy controls, profile hooks, dialogs and feedback run here.
const closeConnections = vi.hoisted(() => vi.fn());
vi.mock('@chimera/interface', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@chimera/interface')>()),
  useClashConnections: () => ({
    deleteConnections: { mutateAsync: closeConnections },
  }),
}));
const current: ProfileItem_Serialize = {
  ...profile,
  uid: 'p0',
  name: 'Existing profile',
};
const other: ProfileItem_Serialize = {
  ...profile,
  uid: 'p1',
  name: 'Proposed profile',
};
const second = 'b'.repeat(21);
const theme = createMDYTheme('#1867c0');

async function open(onTestFinished: (cleanup: () => Promise<void>) => void) {
  const opened: unknown[] = [];
  const activation: unknown[] = [];
  const saved: unknown[] = [];
  let read = 'mode: rule';
  const close = vi.fn();
  closeConnections.mockReset();
  mockWindows('legacy');
  onTestFinished(installDiagnosticWindowTheme('legacy'));
  mockIPC(
    (command, params) => {
      switch (command) {
        case 'get_profiles':
          return { current: 'p0', items: [current, other], folders: [] };
        case 'read_profile_file':
          return read;
        case 'activate_profile': {
          activation.push(params);
          const id = activation.length === 1 ? candidate : second;
          return Promise.reject({
            ...envelope,
            message:
              'refusal ' +
              activation.length +
              ' https://private.invalid/?hidden',
            domain_error: { ...refused, candidate_snapshot_id: id },
          });
        }
        case 'save_profile_file': {
          saved.push(params);
          if (saved.length === 1) return Promise.reject(envelope);
          read = (params as { fileData: string }).fileData;
          return {
            status: 'committed',
            value: null,
            commits: [],
            notifications_pending: false,
          };
        }
        case 'patch_profile_metadata':
          close();
          return {
            status: 'committed',
            value: null,
            commits: [],
            notifications_pending: false,
          };
        case 'open_candidate_config_window':
          opened.push(params);
          return;
        default:
          throw new Error('Unexpected command ' + command);
      }
    },
    { shouldMockEvents: true },
  );
  const { ProfileItem } = await import('@/components/profiles/profile-item');
  function Profiles() {
    const { query } = useProfile();
    return (
      <>
        {query.data?.items.map((item) => (
          <ProfileItem
            key={item.uid}
            item={item}
            selected={query.data?.current === item.uid}
          />
        ))}
      </>
    );
  }
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  await page.viewport(1150, 780);
  const view = await render(
    <QueryClientProvider client={client}>
      <ThemeProvider theme={theme}>
        <TooltipProvider>
          <ToastProvider>
            <ActivityProvider>
              <FeedbackProvider>
                <ActivityEntry />
                <Profiles />
              </FeedbackProvider>
            </ActivityProvider>
          </ToastProvider>
        </TooltipProvider>
      </ThemeProvider>
    </QueryClientProvider>,
  );
  onTestFinished(async () => {
    await view.unmount();
    client.clear();
    clearMocks();
  });
  await expect.element(page.getByText('Proposed profile')).toBeVisible();
  return { opened, activation, saved, close };
}

test('legacy activation remains unchanged after two rejections and history opens each original attempt', async ({
  onTestFinished,
}) => {
  const { opened, activation } = await open(onTestFinished);
  for (const n of [1, 2]) {
    await page.getByText('Proposed profile').click();
    await expect
      .element(page.getByText(new RegExp('refusal ' + n)))
      .toBeVisible();
    expect(document.body.innerText).not.toContain('[object Object]');
    expect(document.body.innerText).not.toContain('private.invalid');
  }
  await page.getByText('Existing profile').click();
  expect(activation).toEqual([{ uid: 'p1' }, { uid: 'p1' }]);
  expect(closeConnections).not.toHaveBeenCalled();
  const entry = page.getByRole('button', {
    name: m.activity_entry({ attention: 0, running: 0 }),
  });
  await entry.click();
  const activity = page.getByRole('dialog', { name: m.activity_title() });
  await expect.element(activity).toBeVisible();
  const panel = activity
    .getByRole('heading', { name: m.activity_title() })
    .element()
    .closest('section')!;
  expect(getComputedStyle(panel).backgroundColor).toBe('rgb(243, 243, 250)');
  for (const n of [1, 2]) {
    if (n === 2 && !activity.query()) await entry.click();
    const row = activity
      .getByRole('article')
      .filter({ hasText: 'refusal ' + n });
    expect(getComputedStyle(row.element()).backgroundColor).toBe(
      'rgb(237, 237, 246)',
    );
    await row.getByRole('button', { name: m.common_details() }).click();
    await page
      .getByRole('button', { name: m.inspect_candidate_view() })
      .click();
    await expect.poll(() => opened.length).toBe(n);
    await expect.element(page.getByRole('alertdialog')).not.toBeInTheDocument();
  }
  expect(opened).toEqual([{ snapshotId: candidate }, { snapshotId: second }]);
});

test('the legacy full-screen editor opens failure details above its draft and can save a correction', async ({
  onTestFinished,
}) => {
  const { opened, saved, close } = await open(onTestFinished);
  await page
    .getByRole('button', { name: m.profile_menu_tooltip() })
    .last()
    .click();
  await page
    .getByRole('menuitem', { name: m.profile_name_editor_title() })
    .click();
  const draft = page.getByRole('textbox', { name: 'profile content' });
  await expect.element(draft).toHaveValue('mode: rule');
  await userEvent.fill(draft, 'mode: refused');
  await page.getByRole('button', { name: 'OK', exact: true }).click();
  const details = page.getByRole('alertdialog');
  await expect.element(details).toBeVisible();
  expect(getComputedStyle(details.element()).backgroundColor).toBe(
    'rgb(231, 232, 241)',
  );
  const view = page.getByRole('button', { name: m.inspect_candidate_view() });
  await view.click();
  await expect.poll(() => opened).toEqual([{ snapshotId: candidate }]);
  await expect.element(draft).toHaveValue('mode: refused');
  expect(close).not.toHaveBeenCalled();
  await userEvent.fill(draft, 'mode: direct');
  await page.getByRole('button', { name: 'OK', exact: true }).click();
  await expect.element(draft).not.toBeInTheDocument();
  expect(saved).toEqual([
    { uid: 'p1', fileData: 'mode: refused' },
    { uid: 'p1', fileData: 'mode: direct' },
  ]);
  expect(close).toHaveBeenCalledOnce();
});
