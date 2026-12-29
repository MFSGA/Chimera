// Chromium mounts the shared Main/Legacy listener and real generated commands.
// The Tauri event loop, pending ledger and UI destinations are fixtures.
import { events, type PendingDeepLinkEntry } from '@interface/ipc/bindings';
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { cleanup, render } from 'vitest-browser-react';
import SchemeProvider from '@/components/layout/scheme-provider';

const backend = vi.hoisted(() => ({
  importUrl: vi.fn<(input: unknown) => Promise<string | null>>(),
  create: vi.fn<(input: unknown) => Promise<string>>(),
  navigate: vi.fn<(input: unknown) => Promise<void>>(),
  success: vi.fn(),
  error: vi.fn(),
}));

vi.mock('@/components/profile-import/import-url-provider', () => ({
  useImportUrl: () => backend.importUrl,
}));
vi.mock('@chimera/interface', async () => {
  const { events, commands } = await import('@interface/ipc/bindings');
  const { unwrapResult } = await import('@interface/utils');
  return {
    commands,
    events,
    unwrapResult,
    useProfile: () => ({ create: { mutateAsync: backend.create } }),
  };
});
vi.mock('@tanstack/react-router', () => ({
  useNavigate: () => backend.navigate,
}));
vi.mock('@/components/base', () => ({
  Notice: { success: backend.success, error: backend.error },
}));

beforeEach(() => {
  vi.stubGlobal('__TAURI_INTERNALS__', {});
  vi.stubGlobal('__TAURI_EVENT_PLUGIN_INTERNALS__', {});
  backend.importUrl.mockResolvedValue('uid');
  backend.create.mockResolvedValue('uid');
});

afterEach(async () => {
  try {
    await cleanup();
    clearMocks();
  } finally {
    vi.restoreAllMocks();
    vi.resetAllMocks();
    vi.unstubAllGlobals();
  }
});

const link = (name: string) =>
  'chimera://install-config?url=' +
  encodeURIComponent('https://example.org/' + name);

const imported = (name: string) => ({
  url: 'https://example.org/' + name,
  name: null,
  option: null,
});

function queue(label: string, ...links: string[]) {
  mockWindows(label);
  let id = 0;
  const pending: PendingDeepLinkEntry[] = [];
  const claims: number[] = [];
  const patches: boolean[] = [];
  const calls: string[] = [];
  let proxy = false;
  const push = (url: string) => pending.push({ id: ++id, url });
  links.forEach(push);
  mockIPC(
    async (method, params) => {
      calls.push(method);
      switch (method) {
        case 'get_pending_deep_links':
          return pending.map((entry) => ({ ...entry }));
        case 'claim_pending_deep_link': {
          const { id } = params as { id: number };
          claims.push(id);
          const index = pending.findIndex((entry) => entry.id === id);
          if (index === -1) return false;
          pending.splice(index, 1);
          return true;
        }
        case 'get_app_config':
          return { enable_system_proxy: proxy };
        case 'patch_app_config':
          proxy = (params as { patch: { enable_system_proxy: boolean } }).patch
            .enable_system_proxy;
          patches.push(proxy);
          return null;
        default:
          throw new Error('Unexpected native request ' + method);
      }
    },
    { shouldMockEvents: true },
  );
  return { pending, push, claims, patches, calls };
}

test('a listener that fails to register frees the registration and still imports what is queued', async () => {
  const ledger = queue('main', link('a'));
  const error = new Error('no event bridge');
  const warning = vi.spyOn(console, 'error').mockImplementation(() => {});
  const listen = vi
    .spyOn(WebviewWindow.prototype, 'listen')
    .mockRejectedValueOnce(error);
  const old = await render(<SchemeProvider />);
  await expect
    .poll(() => backend.importUrl.mock.calls)
    .toEqual([[imported('a')]]);
  expect(warning).toHaveBeenCalledWith('[deep-link] delivery failed:', error);
  expect(ledger.claims).toEqual([1]);
  ledger.push(link('b'));
  await render(<SchemeProvider />);
  await expect
    .poll(() => backend.importUrl.mock.calls)
    .toEqual([[imported('a')], [imported('b')]]);
  await old.unmount();
  await render(<SchemeProvider />);
  expect(listen).toHaveBeenCalledTimes(2);
});

test('a cancelled import reports nothing and lets the next link through', async () => {
  const ledger = queue('main', link('a'), link('b'));
  backend.importUrl.mockResolvedValueOnce(null).mockResolvedValueOnce('b');
  await render(<SchemeProvider />);
  await expect
    .poll(() => backend.importUrl.mock.calls)
    .toEqual([[imported('a')], [imported('b')]]);
  await expect.poll(() => backend.success.mock.calls.length).toBe(1);
  expect(ledger.claims).toEqual([1, 2]);
  expect(backend.error).not.toHaveBeenCalled();
  expect(backend.create).not.toHaveBeenCalled();
});

test('three confirmed imports publish independently without waiting for dismissal', async () => {
  const ledger = queue('main', link('a'), link('b'), link('c'));
  await render(<SchemeProvider />);
  await expect.poll(() => backend.success.mock.calls.length).toBe(3);
  expect(ledger.claims).toEqual([1, 2, 3]);
});

test('an unmounted page leaves later links in the queue for the new listener', async () => {
  const ledger = queue('main', link('a'), link('b'));
  let cancel!: () => void;
  backend.importUrl.mockImplementationOnce(
    () =>
      new Promise<null>((resolve) => {
        cancel = () => resolve(null);
      }),
  );
  const screen = await render(<SchemeProvider />);
  await expect
    .poll(() => backend.importUrl.mock.calls)
    .toEqual([[imported('a')]]);
  ledger.push(link('c'));
  await events.schemeRequestReceivedEvent.emit();
  expect(ledger.claims).toEqual([1]);
  await screen.unmount();
  cancel();
  await render(<SchemeProvider />);
  await expect
    .poll(() => backend.importUrl.mock.calls)
    .toEqual([[imported('a')], [imported('b')], [imported('c')]]);
  expect(ledger.claims).toEqual([1, 2, 3]);
  expect(ledger.pending).toEqual([]);
});

test('a second UI cannot execute a request another window already claimed', async () => {
  const ledger = queue('main', link('a'), link('b'));
  let finish!: () => void;
  backend.importUrl.mockImplementationOnce(
    () =>
      new Promise<null>((resolve) => {
        finish = () => resolve(null);
      }),
  );
  await render(<SchemeProvider />);
  await expect.poll(() => backend.importUrl.mock.calls.length).toBe(1);
  expect(ledger.pending.shift()?.id).toBe(2);
  ledger.push(link('c'));
  await events.schemeRequestReceivedEvent.emit();
  finish();
  await expect
    .poll(() => backend.importUrl.mock.calls)
    .toEqual([[imported('a')], [imported('c')]]);
  expect(ledger.claims).toEqual([1, 2, 3]);
  expect(backend.error).not.toHaveBeenCalled();
});

test('a failed import leaves the next request actionable', async () => {
  queue('main', link('a'), link('b'));
  backend.importUrl.mockRejectedValueOnce(new Error('unavailable'));
  await render(<SchemeProvider />);
  await expect.poll(() => backend.success.mock.calls.length).toBe(1);
  expect(backend.error).toHaveBeenCalledOnce();
  expect(backend.importUrl.mock.calls).toEqual([
    [imported('a')],
    [imported('b')],
  ]);
});

test('Legacy preserves its import presentation and repeated explicit proxy toggles', async () => {
  const ledger = queue('legacy', link('a'));
  await render(<SchemeProvider />);
  await expect
    .poll(() => backend.create.mock.calls)
    .toEqual([[{ type: 'url', data: imported('a') }]]);
  expect(backend.importUrl).not.toHaveBeenCalled();
  ledger.push('chimera://system-proxy?mode=toggle');
  ledger.push('chimera://system-proxy?mode=toggle');
  await events.schemeRequestReceivedEvent.emit();
  await expect.poll(() => ledger.patches).toEqual([true, false]);
  expect(ledger.claims).toEqual([1, 2, 3]);
  expect(backend.error).not.toHaveBeenCalled();
});

test.for(['main', 'legacy'])(
  'the %s route receives the remote profile metadata',
  async (label) => {
    queue(
      label,
      'chimera://subscribe-remote-profile?url=https%3A%2F%2Fexample.org%2Fa&name=Test&desc=Info',
    );
    await render(<SchemeProvider />);
    const search = {
      subscribeUrl: 'https://example.org/a',
      subscribeName: 'Test',
      subscribeDesc: 'Info',
    };
    await expect
      .poll(() => backend.navigate.mock.calls)
      .toEqual([
        [
          label === 'main'
            ? {
                to: '/main/profiles/$type',
                params: { type: 'profile' },
                search,
              }
            : { to: '/profiles', search },
        ],
      ]);
  },
);

test('the editor cannot consume an app entry request', async () => {
  const ledger = queue('editor-1', link('a'));
  const listen = vi.spyOn(WebviewWindow.prototype, 'listen');
  await render(<SchemeProvider />);
  await events.schemeRequestReceivedEvent.emit();
  expect(listen).not.toHaveBeenCalled();
  expect(ledger.calls).toEqual([]);
  expect(ledger.pending).toHaveLength(1);
});

test.for(['main', 'legacy'])(
  'the %s listener targets its own webview window',
  async (label) => {
    mockWindows(label);
    const requests: unknown[] = [];
    const unlistens: unknown[] = [];
    // Inspect the real generated API request. The default event mock does
    // not filter listener targets.
    mockIPC((method, params) => {
      switch (method) {
        case 'plugin:event|listen':
          requests.push(params);
          return 13;
        case 'plugin:event|unlisten':
          unlistens.push(params);
          return null;
        case 'get_pending_deep_links':
          return [];
        default:
          throw new Error('Unexpected request ' + method);
      }
    });
    const screen = await render(<SchemeProvider />);
    await expect
      .poll(() => requests)
      .toEqual([
        {
          event: 'scheme-request-received-event',
          target: { kind: 'WebviewWindow', label },
          handler: expect.any(Number),
        },
      ]);
    await screen.unmount();
    await expect
      .poll(() => unlistens)
      .toEqual([
        {
          event: 'scheme-request-received-event',
          eventId: 13,
        },
      ]);
  },
);
