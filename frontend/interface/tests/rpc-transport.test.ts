import assert from 'node:assert/strict';
import { test, type TestContext } from 'vitest';
import { createIconTransport } from '../src/ipc/icon-transport';
import { getClientId, withClientId } from '../src/ipc/rpc-transport/client-id';
import { createCommandTransport } from '../src/ipc/rpc-transport/command-transport';
import { createConnectionDetailsTransport } from '../src/ipc/rpc-transport/connection-details-transport';
import { createHttpEventTransport } from '../src/ipc/rpc-transport/event-transport';
import { RpcFailure } from '../src/ipc/rpc-transport/rpc-failure';
import { createDefaultRpcTransport } from '../src/ipc/rpc-transport/transport';

const browser = { bridge: 'none', platform: { surface: 'browser' } } as const;
class FakeEventSource extends EventTarget {
  static instances: FakeEventSource[] = [];
  readyState = 1;
  closed = 0;
  onopen: (() => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  constructor(public url: string) {
    super();
    FakeEventSource.instances.push(this);
  }
  close() {
    this.closed++;
    this.readyState = 2;
  }
  message(data: string) {
    const event = new MessageEvent('message', { data });
    this.dispatchEvent(event);
    this.onmessage?.(event);
  }
  error() {
    const event = new Event('error');
    this.dispatchEvent(event);
    this.onerror?.(event);
  }
}
function withSources(t: TestContext) {
  const original = globalThis.EventSource;
  FakeEventSource.instances = [];
  globalThis.EventSource = FakeEventSource as unknown as typeof EventSource;
  t.onTestFinished(() => {
    globalThis.EventSource = original;
  });
}
const settle = () => new Promise<void>((resolve) => setImmediate(resolve));

test('HTTP requests stay same-origin, use a stable client id and preserve RPC envelopes', async (t) => {
  const original = globalThis.fetch;
  const calls: Array<{ path: string; init?: RequestInit }> = [];
  let unauthorized = 0;
  let response = new Response(JSON.stringify({ enabled: true }));
  globalThis.fetch = (async (path: string, init?: RequestInit) => {
    calls.push({ path, init });
    return response;
  }) as typeof fetch;
  t.onTestFinished(() => {
    globalThis.fetch = original;
  });
  const rpc = createCommandTransport('none', 'browser', {
    onUnauthorized: () => unauthorized++,
  });
  assert.deepEqual(await rpc.invoke('get_http_server_status'), {
    enabled: true,
  });
  assert.equal(calls[0].path, '/bridge/rpc');
  assert.equal(calls[0].init?.credentials, 'same-origin');
  assert.equal(calls[0].init?.redirect, 'error');
  const headers = new Headers(calls[0].init?.headers);
  assert.equal(headers.get('x-chimera-client-id'), getClientId());
  assert.deepEqual(JSON.parse(calls[0].init?.body as string), {
    method: 'get_http_server_status',
    params: {},
  });
  response = new Response(
    JSON.stringify({
      kind: 'application_error',
      message: 'rejected',
      code: 'invalid',
      domain_error: { domain: 'test' },
    }),
    { status: 400 },
  );
  await assert.rejects(
    rpc.invoke('patch_app_config'),
    (error: unknown) =>
      error instanceof RpcFailure &&
      error.envelope.code === 'invalid' &&
      error.method === 'patch_app_config',
  );
  response = new Response('login required', { status: 401 });
  await assert.rejects(
    rpc.invoke('rpc_describe'),
    (error: unknown) =>
      error instanceof RpcFailure && error.envelope.kind === 'unauthorized',
  );
  assert.equal(unauthorized, 1);
  response = new Response('<html>not rpc</html>', { status: 200 });
  await assert.rejects(rpc.invoke('rpc_describe'), /non-JSON/);
  assert.equal(calls.length, 4, 'failed operations are not retried');
});

test('unavailable runtime never falls back to HTTP', async () => {
  await assert.rejects(
    createCommandTransport('none', 'unavailable').invoke('rpc_describe'),
    /No RPC transport/,
  );
});

test('per-tab id is shared by commands and streams', () => {
  const id = getClientId();
  assert.match(id, /^[0-9a-f-]{36}$/);
  assert.equal(getClientId(), id);
  assert.equal(
    withClientId('/bridge/events?name=test'),
    `/bridge/events?name=test&client_id=${id}`,
  );
});

test('SSE is shared, resyncs, handles once and releases idle connections', async (t) => {
  withSources(t);
  const transport = createHttpEventTransport();
  const values: unknown[] = [];
  let once = 0,
    resync = 0;
  const release = await transport.listen('state', (e) =>
    values.push(e.payload),
  );
  await transport.once('once', () => once++);
  const releaseResync = transport.listenResync(() => resync++);
  assert.equal(FakeEventSource.instances.length, 1);
  const source = FakeEventSource.instances[0];
  assert.equal(source.url, withClientId('/bridge/events'));
  source.dispatchEvent(new Event('open'));
  source.dispatchEvent(new Event('resync'));
  source.message(JSON.stringify({ name: 'once', payload: 1 }));
  source.message(JSON.stringify({ name: 'once', payload: 2 }));
  source.message(JSON.stringify({ name: 'state', payload: 'ok' }));
  assert.equal(once, 1);
  assert.equal(resync, 2);
  assert.deepEqual(values, ['ok']);
  release();
  assert.equal(source.closed, 0);
  releaseResync();
  assert.equal(source.closed, 1);
  const releaseNext = await transport.listen<string>('state', (e) =>
    values.push(e.payload),
  );
  source.message(JSON.stringify({ name: 'state', payload: 'stale' }));
  assert.deepEqual(values, ['ok']);
  releaseNext();
  transport.dispose();
  assert.equal(FakeEventSource.instances[1].closed, 1);
});

test('closed SSE probes authentication once per in-flight probe', async (t) => {
  withSources(t);
  let probes = 0;
  let finish: (() => void) | undefined;
  const transport = createHttpEventTransport({
    probeAuth: () => {
      probes++;
      return new Promise<void>((resolve) => (finish = resolve));
    },
  });
  await transport.listen('state', () => {});
  const source = FakeEventSource.instances[0];
  source.error();
  assert.equal(probes, 0);
  source.readyState = 2;
  source.error();
  source.error();
  assert.equal(probes, 1);
  finish?.();
  await settle();
  source.error();
  assert.equal(probes, 2);
  finish?.();
  transport.dispose();
  source.error();
  assert.equal(probes, 2);
});

test('dedicated connection details SSE does not invoke native subscriptions and closes once', async (t) => {
  withSources(t);
  let probes = 0;
  const values: unknown[] = [];
  const transport = createConnectionDetailsTransport(
    browser,
    {
      subscribe: async () => {
        throw new Error('native subscribe');
      },
      unsubscribe: async () => {
        throw new Error('native unsubscribe');
      },
    },
    {
      probeAuth: async () => {
        probes++;
      },
    },
  );
  const stop = transport.listen({
    onOpen: () => {},
    onMessage: (v) => values.push(v),
    onError: () => {},
  });
  const source = FakeEventSource.instances[0];
  assert.equal(source.url, withClientId('/bridge/connection-details'));
  source.message(JSON.stringify({ connections: [] }));
  assert.deepEqual(values, [{ connections: [] }]);
  source.readyState = 2;
  source.error();
  await settle();
  assert.equal(probes, 1);
  stop();
  stop();
  source.message(JSON.stringify({ connections: ['stale'] }));
  source.error();
  assert.equal(source.closed, 1);
  assert.equal(values.length, 1);
  assert.equal(probes, 1);
});

test('explicit browser RPC transport builds authenticated icon paths without changing preview icons', () => {
  const request = {
    kind: 'cached',
    url: 'https://example.test/a b.svg',
  } as const;
  assert.equal(createIconTransport(false).url(request), request.url);
  const rpc = createDefaultRpcTransport(browser);
  assert.equal(
    rpc.icons.url(request),
    '/bridge/icons/cached?url=https%3A%2F%2Fexample.test%2Fa+b.svg',
  );
  rpc.events.dispose();
});

test('desktop transport retains native error envelopes without attempting HTTP', async (t) => {
  const original = Object.getOwnPropertyDescriptor(globalThis, 'window');
  const requests: Array<{ command: string; args: unknown }> = [];
  const envelope = {
    kind: 'forbidden',
    message: 'denied',
    code: null,
    retryable: null,
    operation_id: null,
    domain_error: null,
  };
  Object.defineProperty(globalThis, 'window', {
    configurable: true,
    value: {
      __TAURI_INTERNALS__: {
        invoke: async (command: string, args: unknown) => {
          requests.push({ command, args });
          if (requests.length === 2) throw envelope;
          return { enabled: true };
        },
      },
    },
  });
  t.onTestFinished(() => {
    if (original) Object.defineProperty(globalThis, 'window', original);
    else Reflect.deleteProperty(globalThis, 'window');
  });
  const rpc = createCommandTransport('tauri', 'desktop');
  assert.deepEqual(await rpc.invoke('get_http_server_status'), {
    enabled: true,
  });
  await assert.rejects(
    rpc.invoke('set_remote_access', { config: {} }),
    (error: unknown) =>
      error instanceof RpcFailure && error.envelope.kind === 'forbidden',
  );
  assert.deepEqual(requests, [
    {
      command: 'call_rpc',
      args: { method: 'get_http_server_status', params: {} },
    },
    {
      command: 'call_rpc',
      args: { method: 'set_remote_access', params: { config: {} } },
    },
  ]);
});

test('native details release cleans up a subscription that resolves after unmount', async (t) => {
  const original = Object.getOwnPropertyDescriptor(globalThis, 'window');
  Object.defineProperty(globalThis, 'window', {
    configurable: true,
    value: { __TAURI_INTERNALS__: { transformCallback: () => 123 } },
  });
  t.onTestFinished(() => {
    if (original) Object.defineProperty(globalThis, 'window', original);
    else Reflect.deleteProperty(globalThis, 'window');
  });
  let resolve: ((id: number) => void) | undefined;
  const unsubscribed: unknown[] = [];
  const transport = createConnectionDetailsTransport(
    { bridge: 'tauri', platform: { surface: 'desktop' } },
    {
      subscribe: () => new Promise<number>((r) => (resolve = r)),
      unsubscribe: async (id) => {
        unsubscribed.push(id);
      },
    },
  );
  const stop = transport.listen({
    onOpen: () => {},
    onMessage: () => {},
    onError: () => {},
  });
  stop();
  stop();
  resolve?.(7);
  await settle();
  assert.deepEqual(unsubscribed, [7]);
});
