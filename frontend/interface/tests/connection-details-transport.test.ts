import { afterEach, expect, it, vi } from 'vitest';
import { getClientId } from '../src/ipc/rpc-transport/client-id';
import { createConnectionDetailsTransport } from '../src/ipc/rpc-transport/connection-details-transport';
import type { RuntimeInfo } from '../src/ipc/rpc-transport/runtime';

class FakeEventSource {
  static instances: FakeEventSource[] = [];
  readyState = 0;
  onopen: (() => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  readonly close = vi.fn();

  constructor(readonly url: string) {
    FakeEventSource.instances.push(this);
  }
}

afterEach(() => {
  vi.unstubAllGlobals();
  FakeEventSource.instances = [];
});

const browser = {
  bridge: 'none',
  platform: { surface: 'browser' },
} satisfies RuntimeInfo;
const rpc = { subscribe: vi.fn(), unsubscribe: vi.fn() };

it('opens the browser stream with the tab client id and probes a closed stream', ({
  onTestFinished,
}) => {
  vi.stubGlobal('EventSource', FakeEventSource);
  const probeAuth = vi.fn().mockResolvedValue(undefined);
  const onError = vi.fn();
  const stop = createConnectionDetailsTransport(browser, rpc, {
    probeAuth,
  }).listen({ onOpen: vi.fn(), onMessage: vi.fn(), onError });
  onTestFinished(stop);
  const source = FakeEventSource.instances[0];

  expect(source.url).toBe(
    `/bridge/connection-details?client_id=${encodeURIComponent(getClientId())}`,
  );

  source.onerror?.(new Event('error'));
  expect(probeAuth).not.toHaveBeenCalled();

  source.readyState = 2;
  source.onerror?.(new Event('error'));
  expect(probeAuth).toHaveBeenCalledOnce();
  expect(onError).toHaveBeenCalledTimes(2);
  stop();
  expect(source.close).toHaveBeenCalledOnce();
  source.onerror?.(new Event('error'));
  expect(onError).toHaveBeenCalledTimes(2);
});

it('reports the stream unavailable once in an unavailable runtime and opens nothing', () => {
  vi.stubGlobal('EventSource', FakeEventSource);
  const onError = vi.fn();
  const unavailable = {
    bridge: 'none',
    platform: { surface: 'unavailable' },
  } satisfies RuntimeInfo;

  const stop = createConnectionDetailsTransport(unavailable, rpc).listen({
    onOpen: vi.fn(),
    onMessage: vi.fn(),
    onError,
  });
  stop();

  expect(onError).toHaveBeenCalledOnce();
  expect(onError.mock.calls[0][0].message).toContain(
    'No connection details transport is available',
  );
  expect(FakeEventSource.instances).toHaveLength(0);
  expect(rpc.subscribe).not.toHaveBeenCalled();
});
