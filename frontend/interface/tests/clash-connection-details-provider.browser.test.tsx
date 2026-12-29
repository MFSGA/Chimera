// Provider and transport contract in Chromium. Tauri delivery and the
// browser stream are fixtures. The hook and Channel are the production ones.
import { Channel } from '@tauri-apps/api/core';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { beforeEach, expect, test, vi, type TestContext } from 'vitest';
import { cleanup, render } from 'vitest-browser-react';
import { page } from 'vitest/browser';
import type { ClashConnectionDetails_Serialize } from '../src/ipc/bindings';
import {
  createDefaultRpcTransport,
  createRpcClient,
} from '../src/ipc/rpc-transport';
import { getClientId } from '../src/ipc/rpc-transport/client-id';
import {
  ClashConnectionDetailsFreezeBoundary,
  ClashConnectionDetailsProvider,
  useClashConnectionDetails,
} from '../src/provider/clash-connection-details-provider';
import { RpcProvider } from '../src/provider/rpc-provider';

const details = (sequence: number): ClashConnectionDetails_Serialize => ({
  sequence,
  connections: [],
});

// `mockIPC` wires up the real `window.__TAURI_INTERNALS__` plumbing
// (`invoke`, `transformCallback`, `runCallback`), so a real `Channel` can be
// constructed and delivered to, the same as the production Tauri runtime.
function nextIndex() {
  const seen = new WeakMap<Channel<ClashConnectionDetails_Serialize>, number>();
  return (channel: Channel<ClashConnectionDetails_Serialize>) => {
    const index = seen.get(channel) ?? 0;
    seen.set(channel, index + 1);
    return index;
  };
}

function deliver(
  id: number,
  payload: { index: number; message: ClashConnectionDetails_Serialize },
) {
  const internals = (
    window as unknown as {
      __TAURI_INTERNALS__: { runCallback(id: number, payload: unknown): void };
    }
  ).__TAURI_INTERNALS__;
  internals.runCallback(id, payload);
}

function mockRpcCalls(
  handleCall: (method: string, params: Record<string, unknown>) => unknown,
) {
  mockIPC(async (method, args) => {
    const params = args as Record<string, unknown>;
    if (method === 'subscribe_clash_connection_details') {
      const channel =
        params.onFrame as Channel<ClashConnectionDetails_Serialize>;
      expect(channel).toBeInstanceOf(Channel);
      expect(JSON.parse(JSON.stringify(params))).toEqual({
        onFrame: '__CHANNEL__:' + channel.id,
      });
    }
    return handleCall(method, params);
  });
}

// Resolves subscribe calls with sequential ids and captures each channel, so
// a test can push a frame or assert a subscription ended.
function mockSubscriptions() {
  let nextId = 0;
  const channels = new Map<number, Channel<ClashConnectionDetails_Serialize>>();
  const unsubscribed: number[] = [];
  const index = nextIndex();

  mockRpcCalls((method, params) => {
    if (method === 'subscribe_clash_connection_details') {
      expect(Object.keys(params)).toEqual(['onFrame']);
      expect(params.onFrame).toBeInstanceOf(Channel);
      expect(
        typeof (params.onFrame as Channel<ClashConnectionDetails_Serialize>)
          .onmessage,
      ).toBe('function');
      const id = nextId++;
      channels.set(
        id,
        params.onFrame as Channel<ClashConnectionDetails_Serialize>,
      );
      return id;
    }
    if (method === 'unsubscribe_clash_connection_details') {
      expect(Object.keys(params)).toEqual(['id']);
      unsubscribed.push(params.id as number);
      return null;
    }
    throw new Error(`Unexpected RPC method: ${method}`);
  });

  const send = (id: number, frame: ClashConnectionDetails_Serialize) => {
    const channel = channels.get(id)!;
    deliver(channel.id, {
      index: index(channel),
      message: frame,
    });
  };

  return { channels, unsubscribed, send };
}

function Consumer({
  onRender,
  onState,
}: {
  onRender: (data: unknown) => void;
  onState?: (state: ReturnType<typeof useClashConnectionDetails>) => void;
}) {
  const state = useClashConnectionDetails();
  onRender(state.data);
  onState?.(state);
  return (
    <button type="button" onClick={state.retry}>
      Retry
    </button>
  );
}

// Every test must unmount before `clearMocks()` runs: the provider's cleanup
// effect makes one last (async) unsubscribe `invoke` call, which throws if
// the mocked internals are already gone.
function teardown(
  onTestFinished: TestContext['onTestFinished'],
  screen: { unmount: () => Promise<void> },
  rpc: ReturnType<typeof createRpcClient>,
) {
  onTestFinished(async () => {
    await screen.unmount();
    await Promise.resolve();
    rpc.events.dispose();
  });
}

async function renderWithRpc(children: React.ReactNode) {
  const rpc = createRpcClient(createDefaultRpcTransport());
  const screen = await render(<RpcProvider rpc={rpc}>{children}</RpcProvider>);
  return { screen, rpc };
}

test('the first consumer subscribes, and the frame it renders came through the channel', async ({
  onTestFinished,
}) => {
  const { channels, send } = mockSubscriptions();
  const renders: unknown[] = [];
  const states: ReturnType<typeof useClashConnectionDetails>[] = [];

  const { screen, rpc } = await renderWithRpc(
    <ClashConnectionDetailsProvider connectorState="connected">
      <Consumer
        onRender={(data) => renders.push(data)}
        onState={(state) => states.push(state)}
      />
    </ClashConnectionDetailsProvider>,
  );
  teardown(onTestFinished, screen, rpc);

  await expect.poll(() => channels.size).toBe(1);
  expect(states.at(-1)?.status).toBe('connecting');
  expect(renders.at(-1)).toBe(null); // no frame yet

  send(0, details(1));
  await expect.poll(() => renders.at(-1)).toEqual(details(1));
  await expect.poll(() => states.at(-1)?.status).toBe('connected');
});

test('two consumers share a single subscription', async ({
  onTestFinished,
}) => {
  const { channels, send, unsubscribed } = mockSubscriptions();
  const first: unknown[] = [];
  const second: unknown[] = [];
  const { screen, rpc } = await renderWithRpc(
    <ClashConnectionDetailsProvider connectorState="connected">
      <Consumer onRender={(frame) => first.push(frame)} />
      <Consumer onRender={(frame) => second.push(frame)} />
    </ClashConnectionDetailsProvider>,
  );
  teardown(onTestFinished, screen, rpc);

  await expect.poll(() => channels.size).toBe(1);
  send(0, details(7));
  await expect.poll(() => first.at(-1)).toEqual(details(7));
  await expect.poll(() => second.at(-1)).toEqual(details(7));
  await screen.unmount();
  expect(unsubscribed).toEqual([0]);
  expect(channels.size).toBe(1);
});

test('route changes release the last consumer and never replay an old channel', async ({
  onTestFinished,
}) => {
  const { channels, send, unsubscribed } = mockSubscriptions();
  const rpc = createRpcClient(createDefaultRpcTransport());
  const first: unknown[] = [];
  const second: unknown[] = [];
  const tree = (count: number) => (
    <RpcProvider rpc={rpc}>
      <ClashConnectionDetailsProvider connectorState="connected">
        {count > 0 && <Consumer onRender={(frame) => first.push(frame)} />}
        {count > 1 && <Consumer onRender={(frame) => second.push(frame)} />}
      </ClashConnectionDetailsProvider>
    </RpcProvider>
  );
  const screen = await render(tree(2));
  teardown(onTestFinished, screen, rpc);
  await expect.poll(() => channels.size).toBe(1);
  send(0, details(1));
  await expect.poll(() => second.at(-1)).toEqual(details(1));
  expect(first.at(-1)).toEqual(details(1));

  await screen.rerender(tree(1));
  send(0, details(2));
  await expect.poll(() => first.at(-1)).toEqual(details(2));
  expect(second.at(-1)).toEqual(details(1));
  expect(unsubscribed).toEqual([]);
  expect(channels.size).toBe(1);

  await screen.rerender(tree(0));
  await expect.poll(() => unsubscribed).toEqual([0]);
  const boundary = first.length;
  await screen.rerender(tree(1));
  await expect.poll(() => channels.size).toBe(2);
  expect(first.slice(boundary)).toEqual(expect.arrayContaining([null]));
  expect(first.slice(boundary).every((value) => value === null)).toBe(true);
  send(1, details(3));
  await expect.poll(() => first.at(-1)).toEqual(details(3));
  send(0, details(99));
  await screen.rerender(tree(1));
  expect(first.at(-1)).toEqual(details(3));
  expect(first).not.toContainEqual(details(99));
  await screen.rerender(tree(0));
  await expect.poll(() => unsubscribed).toEqual([0, 1]);
});

test('unsubscribing on the last unmount ends the subscription', async ({
  onTestFinished,
}) => {
  const { channels, unsubscribed } = mockSubscriptions();

  const { screen, rpc } = await renderWithRpc(
    <ClashConnectionDetailsProvider connectorState="connected">
      <Consumer onRender={() => {}} />
    </ClashConnectionDetailsProvider>,
  );
  teardown(onTestFinished, screen, rpc);

  await expect.poll(() => channels.size).toBe(1);
  await screen.unmount();
  expect(unsubscribed).toEqual([0]);
});

test('a consumer that unmounts before subscribe resolves still gets unsubscribed', async ({
  onTestFinished,
}) => {
  let resolveSubscribe!: (id: number) => void;
  const channels = new Map<number, Channel<ClashConnectionDetails_Serialize>>();
  const unsubscribed: number[] = [];

  mockRpcCalls((method, params) => {
    if (method === 'subscribe_clash_connection_details') {
      expect(Object.keys(params)).toEqual(['onFrame']);
      expect(params.onFrame).toBeInstanceOf(Channel);
      channels.set(
        0,
        params.onFrame as Channel<ClashConnectionDetails_Serialize>,
      );
      return new Promise<number>((resolve) => {
        resolveSubscribe = resolve;
      });
    }
    if (method === 'unsubscribe_clash_connection_details') {
      expect(Object.keys(params)).toEqual(['id']);
      unsubscribed.push(params.id as number);
      return null;
    }
    throw new Error(`Unexpected RPC method: ${method}`);
  });

  const { screen, rpc } = await renderWithRpc(
    <ClashConnectionDetailsProvider connectorState="connected">
      <Consumer onRender={() => {}} />
    </ClashConnectionDetailsProvider>,
  );
  teardown(onTestFinished, screen, rpc);

  await expect.poll(() => channels.size).toBe(1);
  // The consumer is gone before the subscribe call resolves.
  await screen.unmount();
  expect(unsubscribed).toEqual([]);

  resolveSubscribe(0);
  await expect.poll(() => unsubscribed).toEqual([0]);
});

test('a frozen boundary keeps the frame it had when freezing started', async ({
  onTestFinished,
}) => {
  const { channels, send } = mockSubscriptions();
  const renders: unknown[] = [];
  const rpc = createRpcClient(createDefaultRpcTransport());
  const live: unknown[] = [];
  const tree = (frozen: boolean) => (
    <RpcProvider rpc={rpc}>
      <ClashConnectionDetailsProvider connectorState="connected">
        <Consumer onRender={(data) => live.push(data)} />
        <ClashConnectionDetailsFreezeBoundary frozen={frozen}>
          <Consumer onRender={(data) => renders.push(data)} />
        </ClashConnectionDetailsFreezeBoundary>
      </ClashConnectionDetailsProvider>
    </RpcProvider>
  );

  const screen = await render(tree(false));
  teardown(onTestFinished, screen, rpc);

  await expect.poll(() => channels.size).toBe(1);
  send(0, details(1));
  await expect.poll(() => renders.at(-1)).toEqual(details(1));

  // The render that starts freezing must not read the not-yet-captured frame.
  await screen.rerender(tree(true));
  send(0, details(2));
  await expect.poll(() => live.at(-1)).toEqual(details(2));
  expect(renders.at(-1)).toEqual(details(1));

  await screen.rerender(tree(false));
  await expect.poll(() => renders.at(-1)).toEqual(details(2));
});

test.for(['transport', 'command'])(
  'a failed %s subscription reports the error and does not unsubscribe',
  async (kind, { onTestFinished }) => {
    const error =
      kind === 'transport'
        ? new Error('subscription failed')
        : 'subscription failed';
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    const states: ReturnType<typeof useClashConnectionDetails>[] = [];
    const calls: string[] = [];
    mockRpcCalls((method, params) => {
      calls.push(method);
      expect(method).toBe('subscribe_clash_connection_details');
      expect(Object.keys(params)).toEqual(['onFrame']);
      expect(params.onFrame).toBeInstanceOf(Channel);
      throw error;
    });

    const { screen, rpc } = await renderWithRpc(
      <ClashConnectionDetailsProvider connectorState="connected">
        <Consumer onRender={() => {}} onState={(state) => states.push(state)} />
      </ClashConnectionDetailsProvider>,
    );
    teardown(onTestFinished, screen, rpc);
    onTestFinished(() => errorSpy.mockRestore());

    await expect
      .poll(() => errorSpy)
      .toHaveBeenCalledWith(
        'failed to subscribe to connection details:',
        error,
      );
    await expect.poll(() => states.at(-1)?.status).toBe('error');
    expect(states.at(-1)?.error).toEqual(error);
    await screen.unmount();
    expect(calls).toEqual(['subscribe_clash_connection_details']);
  },
);

test('a late rejected subscription from a replaced owner cannot overwrite a live retry', async ({
  onTestFinished,
}) => {
  const channels = new Map<number, Channel<ClashConnectionDetails_Serialize>>();
  const states: ReturnType<typeof useClashConnectionDetails>[] = [];
  const index = nextIndex();
  let calls = 0;
  let rejectFirst!: (error: Error) => void;
  mockRpcCalls((method, params) => {
    if (method === 'subscribe_clash_connection_details') {
      const channel =
        params.onFrame as Channel<ClashConnectionDetails_Serialize>;
      const id = calls++;
      channels.set(id, channel);
      if (id === 0) {
        return new Promise<number>((_resolve, reject) => {
          rejectFirst = reject;
        });
      }
      return id;
    }
    if (method === 'unsubscribe_clash_connection_details') return null;
    throw new Error(`Unexpected RPC method: ${method}`);
  });

  const { screen, rpc } = await renderWithRpc(
    <ClashConnectionDetailsProvider connectorState="connected">
      <Consumer onRender={() => {}} onState={(state) => states.push(state)} />
    </ClashConnectionDetailsProvider>,
  );
  teardown(onTestFinished, screen, rpc);
  await expect.poll(() => calls).toBe(1);

  await page.getByRole('button', { name: 'Retry' }).click();
  await expect.poll(() => calls).toBe(2);
  const channel = channels.get(1)!;
  deliver(channel.id, {
    index: index(channel),
    message: details(4),
  });
  await expect.poll(() => states.at(-1)?.status).toBe('connected');

  const late = new Error('late rejection');
  const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
  onTestFinished(() => errorSpy.mockRestore());
  rejectFirst(late);
  await expect
    .poll(() => errorSpy)
    .toHaveBeenCalledWith('failed to subscribe to connection details:', late);
  expect(states.at(-1)?.status).toBe('connected');
});

test.for(['transport', 'command'])(
  'a rejected %s unsubscribe is reported without an unhandled rejection',
  async (kind, { onTestFinished }) => {
    const error =
      kind === 'transport' ? new Error('unsubscribe failed') : 'owner stopped';
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    let subscribed = false;
    mockRpcCalls((method) => {
      if (method === 'subscribe_clash_connection_details') {
        subscribed = true;
        return 0;
      }
      if (method === 'unsubscribe_clash_connection_details') throw error;
      throw new Error(`Unexpected RPC method: ${method}`);
    });

    const { screen, rpc } = await renderWithRpc(
      <ClashConnectionDetailsProvider connectorState="connected">
        <Consumer onRender={() => {}} />
      </ClashConnectionDetailsProvider>,
    );
    teardown(onTestFinished, screen, rpc);
    onTestFinished(() => errorSpy.mockRestore());

    await expect.poll(() => subscribed).toBe(true);
    await screen.unmount();
    await expect
      .poll(() => errorSpy)
      .toHaveBeenCalledWith(
        'failed to unsubscribe from connection details:',
        error,
      );
  },
);

test('late frames from an unmounted provider do not reach a remounted provider', async ({
  onTestFinished,
}) => {
  const { channels, send } = mockSubscriptions();
  const renders: unknown[] = [];
  const tree = () => (
    <ClashConnectionDetailsProvider connectorState="connected">
      <Consumer onRender={(data) => renders.push(data)} />
    </ClashConnectionDetailsProvider>
  );

  const { screen: first, rpc: firstRpc } = await renderWithRpc(tree());
  await expect.poll(() => channels.size).toBe(1);
  await first.unmount();

  const { screen: second, rpc } = await renderWithRpc(tree());
  onTestFinished(async () => {
    await second.unmount();
    await Promise.resolve();
    rpc.events.dispose();
    firstRpc.events.dispose();
  });
  await expect.poll(() => channels.size).toBe(2);

  send(0, details(99));
  expect(renders.at(-1)).toBe(null);

  send(1, details(2));
  await expect.poll(() => renders.at(-1)).toEqual(details(2));
  expect(renders).not.toContainEqual(details(99));
});

beforeEach(({ onTestFinished }) => {
  vi.stubGlobal('__TAURI_INTERNALS__', {});
  vi.stubGlobal('isTauri', true);
  onTestFinished(async () => {
    try {
      await cleanup();
      clearMocks();
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

function mockBrowserStreams(onTestFinished: TestContext['onTestFinished']) {
  vi.stubGlobal('isTauri', false);
  const previousClientId = sessionStorage.getItem('chimera-client-id');
  onTestFinished(() => {
    if (previousClientId === null) {
      sessionStorage.removeItem('chimera-client-id');
    } else {
      sessionStorage.setItem('chimera-client-id', previousClientId);
    }
  });
  const streams: FakeSource[] = [];
  class FakeSource {
    onopen: (() => void) | null = null;
    onmessage: ((event: MessageEvent<string>) => void) | null = null;
    onerror: ((event: Event) => void) | null = null;
    close = vi.fn();
    constructor(readonly url: string) {
      streams.push(this);
    }
  }
  vi.stubGlobal('EventSource', FakeSource);
  return streams;
}

test('browser consumers share an SSE stream and release it on unmount', async ({
  onTestFinished,
}) => {
  const streams = mockBrowserStreams(onTestFinished);
  const renders: unknown[] = [];
  const states: ReturnType<typeof useClashConnectionDetails>[] = [];
  const { screen, rpc } = await renderWithRpc(
    <ClashConnectionDetailsProvider connectorState="connected">
      <Consumer
        onRender={(data) => renders.push(data)}
        onState={(state) => states.push(state)}
      />
      <Consumer onRender={() => {}} />
    </ClashConnectionDetailsProvider>,
  );
  onTestFinished(async () => {
    await screen.unmount();
    await Promise.resolve();
    rpc.events.dispose();
  });
  await expect.poll(() => streams.length).toBe(1);
  expect(streams[0].url).toBe(
    `/bridge/connection-details?client_id=${getClientId()}`,
  );
  streams[0].onerror?.(new Event('error'));
  await expect.poll(() => states.at(-1)?.status).toBe('error');
  streams[0].onopen?.();
  await expect.poll(() => states.at(-1)?.status).toBe('connecting');
  streams[0].onmessage?.(
    new MessageEvent('message', { data: JSON.stringify(details(3)) }),
  );
  await expect.poll(() => renders.at(-1)).toEqual(details(3));
  await expect.poll(() => states.at(-1)?.status).toBe('connected');
  await screen.unmount();
  expect(streams[0].close).toHaveBeenCalledOnce();
});

test('losing WebUI read access closes the live stream and hides its last frame', async ({
  onTestFinished,
}) => {
  const streams = mockBrowserStreams(onTestFinished);
  const rpc = createRpcClient(createDefaultRpcTransport());
  const states: ReturnType<typeof useClashConnectionDetails>[] = [];
  const tree = (enabled: boolean) => (
    <RpcProvider rpc={rpc}>
      <ClashConnectionDetailsProvider
        connectorState="connected"
        enabled={enabled}
      >
        <Consumer onRender={() => {}} onState={(state) => states.push(state)} />
      </ClashConnectionDetailsProvider>
    </RpcProvider>
  );
  const screen = await render(tree(false));
  teardown(onTestFinished, screen, rpc);
  expect(streams).toHaveLength(0);
  await screen.rerender(tree(true));
  await expect.poll(() => streams.length).toBe(1);
  streams[0].onmessage?.(
    new MessageEvent('message', { data: JSON.stringify(details(1)) }),
  );
  await expect.poll(() => states.at(-1)?.data).toEqual(details(1));
  const boundary = states.length;
  await screen.rerender(tree(false));
  await expect.poll(() => streams[0].close).toHaveBeenCalledOnce();
  expect(states.at(-1)?.status).toBe('idle');
  expect(states.slice(boundary).every((state) => state.data === null)).toBe(
    true,
  );
  streams[0].onmessage?.(
    new MessageEvent('message', { data: JSON.stringify(details(99)) }),
  );
  await screen.rerender(tree(true));
  await expect.poll(() => streams.length).toBe(2);
  expect(states.at(-1)?.data).toBe(null);
  expect(states.some((state) => state.data?.sequence === 99)).toBe(false);
  await screen.unmount();
  expect(streams[1].close).toHaveBeenCalledOnce();
});
