// docs/testing/contracts/tray-appearance.md. Real radio cards, query client and
// editor. Simulate icon storage and preferences at the desktop API boundary.
import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { escapeRegExp } from 'lodash-es';
import { expect, test, vi, type TestContext } from 'vitest';
import { render } from 'vitest-browser-react';
import chimeraIcon from '@root/backend/tauri/icons/32x32.png';
import { m } from '@/paraglide/messages';
import TrayIconConfig from '../src/pages/(main)/main/settings/chimera/_modules/tray-icon-config';

const state = vi.hoisted(() => ({
  upload: vi.fn(),
  upsertTone: vi.fn(),
  stored: false as boolean | string[],
  tone: 'auto' as string | undefined,
}));
vi.mock('@/consts', () => ({ OS: 'windows' }));
vi.mock('@/components/ui/image', () => ({
  TrayImage: ({ mode, version }: { mode: string; version?: number }) => (
    <span data-testid="icon-preview" data-mode={mode} data-version={version} />
  ),
}));
vi.mock('@/utils/file-picker', () => ({ pickFile: vi.fn() }));
vi.mock('@/utils/notification', () => ({ message: vi.fn() }));

vi.mock('@chimera/interface', () => ({
  queries: {
    isTrayIconSet: (mode: string) => ({
      queryKey: ['isTrayIconSet', mode],
      queryFn: async () =>
        Array.isArray(state.stored)
          ? state.stored.includes(mode)
          : state.stored,
    }),
  },

  mutations: { setTrayIcon: 'path', setTrayIconFromBytes: 'bytes' },
  useTrayIcon: () => chimeraIcon,
  invokeMutation: (
    kind: 'path' | 'bytes',
    input: { mode: string; path?: string | null; bytesBase64?: string },
  ) =>
    state.upload(input.mode, kind === 'path' ? input.path : input.bytesBase64),
  useSetting: (key: string) => {
    if (key !== 'tray_normal_icon_tone') throw new Error(`unexpected ${key}`);

    return { value: state.tone, upsert: state.upsertTone };
  },
}));

async function setup(
  onTestFinished: TestContext['onTestFinished'],
  {
    stored = false,
    tone = 'auto',
  }: { stored?: boolean | string[]; tone?: string | null } = {},
) {
  state.stored = stored;
  state.tone = tone ?? undefined;
  state.upload.mockReset().mockResolvedValue(undefined);
  state.upsertTone.mockReset().mockResolvedValue(undefined);
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  const invalidate = vi.spyOn(client, 'invalidateQueries');
  const view = await render(
    <QueryClientProvider client={client}>
      <TooltipProvider>
        <TrayIconConfig />
      </TooltipProvider>
    </QueryClientProvider>,
  );
  onTestFinished(async () => {
    await view.unmount();
    invalidate.mockRestore();
    client.clear();
  });

  return { view, invalidate, client };
}

type View = Awaited<ReturnType<typeof setup>>['view'];

const presetRadio = (view: View, label: string) =>
  view.getByRole('radio', { name: new RegExp(escapeRegExp(label)) });

test('a monochrome preset removes every stored icon, then sets its tone', async ({
  onTestFinished,
}) => {
  const { view } = await setup(onTestFinished, { stored: true });
  await expect
    .element(presetRadio(view, m.settings_chimera_tray_icon_preset_chimera()))
    .toBeChecked();
  await presetRadio(
    view,
    m.settings_chimera_tray_icon_preset_chimera_black(),
  ).click();
  await expect.poll(() => state.upsertTone.mock.calls.length).toBe(1);

  expect(state.upload.mock.calls).toEqual([
    ['normal', null],
    ['tun', null],
    ['system_proxy', null],
  ]);
  expect(state.upsertTone).toHaveBeenCalledWith('black');
  expect(state.upsertTone.mock.invocationCallOrder[0]).toBeGreaterThan(
    state.upload.mock.invocationCallOrder[2],
  );
});

test('a failed write refreshes partial results and releases the controls', async ({
  onTestFinished,
}) => {
  const { view, invalidate } = await setup(onTestFinished);
  state.upload
    .mockResolvedValueOnce(undefined)
    .mockRejectedValueOnce(new Error('disk full'));
  const colored = presetRadio(
    view,
    m.settings_chimera_tray_icon_preset_chimera(),
  );
  await expect
    .element(
      presetRadio(view, m.settings_chimera_tray_icon_preset_chimera_auto()),
    )
    .toBeChecked();
  await colored.click();
  await expect.poll(() => state.upload.mock.calls.length).toBe(2);
  await expect.element(colored).toBeEnabled();
  expect(state.upsertTone).not.toHaveBeenCalled();
  expect(invalidate).toHaveBeenCalledWith({
    queryKey: ['isTrayIconSet', 'normal'],
  });
});

test('with no icon stored, the monochrome preset in the configured tone is selected', async ({
  onTestFinished,
}) => {
  const { view } = await setup(onTestFinished, { tone: 'black' });
  await expect
    .element(
      presetRadio(view, m.settings_chimera_tray_icon_preset_chimera_black()),
    )
    .toBeChecked();
  await expect
    .element(
      presetRadio(view, m.settings_chimera_tray_icon_preset_chimera_auto()),
    )
    .not.toBeChecked();
});

test('a partially reset Chimera set stays custom even when all raw pixels match', async ({
  onTestFinished,
}) => {
  const { view } = await setup(onTestFinished, {
    stored: ['tun', 'system_proxy'],
  });
  const custom = presetRadio(view, m.settings_chimera_tray_icon_custom());
  const colored = presetRadio(
    view,
    m.settings_chimera_tray_icon_preset_chimera(),
  );
  await expect.element(custom).toBeChecked();
  await colored.click();
  await expect.element(colored).toBeChecked();
  expect(state.upload.mock.calls.map(([mode]) => mode)).toEqual([
    'normal',
    'tun',
    'system_proxy',
  ]);

  // Only Normal was removed before the second reset failed.
  state.upload
    .mockResolvedValueOnce(undefined)
    .mockRejectedValueOnce(new Error('disk full'));
  await presetRadio(
    view,
    m.settings_chimera_tray_icon_preset_chimera_black(),
  ).click();
  await expect.element(custom).toBeChecked();
  await expect.element(colored).toBeEnabled();
  expect(state.upsertTone).not.toHaveBeenCalled();
});

test('the tray cannot clear stored icons before settings load', async ({
  onTestFinished,
}) => {
  const { view } = await setup(onTestFinished, { stored: true, tone: null });
  await expect
    .element(
      presetRadio(view, m.settings_chimera_tray_icon_preset_chimera_white()),
    )
    .toBeDisabled();
  expect(state.upload).not.toHaveBeenCalled();
  expect(state.upsertTone).not.toHaveBeenCalled();
});
