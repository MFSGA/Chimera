import assert from 'node:assert/strict';
import {
  createQueryBindings,
  createRpcClient,
  RpcFailure,
  type RpcDescribeResponse,
  type RpcTransport,
} from '@chimera/interface';
import { QueryClient } from '@tanstack/react-query';
import { test, type TestContext } from 'vitest';
import { createBrowserRpcSession } from '../src/components/auth/browser-rpc-session';
import { capabilitiesFor } from '../src/components/auth/capabilities';
import {
  PRINCIPAL_MARKER_KEY,
  principalKey,
  reconcilePrincipalMarker,
} from '../src/components/auth/principal-marker';
import {
  CACHED_LANGUAGE_STORAGE_KEY,
  THEME_CSS_VARS_KEY,
  THEME_PALETTE_KEY,
} from '../src/utils/persisted-state-keys';

const viewer: RpcDescribeResponse = {
  protocol: 2,
  server: { kind: 'desktop', version: 'test' },
  transport: 'http',
  principal: { kind: 'session', id: 'viewer-1' },
  role: 'viewer',
  permissions: { proxy: 'read', settings: 'read' },
  commands: [
    {
      name: 'get_app_settings',
      effect: 'query',
      permission: { resource: 'settings', access: 'read' },
      sensitive: false,
      allowed: true,
    },
    {
      name: 'set_proxy_mode',
      effect: 'mutation',
      permission: { resource: 'proxy', access: 'write' },
      sensitive: false,
      allowed: false,
    },
  ],
};
function environment(t: TestContext) {
  const oldStorage = Object.getOwnPropertyDescriptor(
    globalThis,
    'localStorage',
  );
  const oldDocument = Object.getOwnPropertyDescriptor(globalThis, 'document');
  const values = new Map<string, string>();
  const removed: string[] = [];
  const styles = [
    {
      id: 'chimera-custom-css-item-old',
      remove() {
        removed.push(this.id);
      },
    },
    {
      id: 'unrelated',
      remove() {
        removed.push(this.id);
      },
    },
  ];
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      get length() {
        return values.size;
      },
      key: (index: number) => Array.from(values.keys())[index] ?? null,
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
    },
  });
  Object.defineProperty(globalThis, 'document', {
    configurable: true,
    value: { head: { querySelectorAll: () => styles } },
  });
  t.onTestFinished(() => {
    for (const [key, old] of [
      ['localStorage', oldStorage],
      ['document', oldDocument],
    ] as const) {
      if (old) Object.defineProperty(globalThis, key, old);
      else Reflect.deleteProperty(globalThis, key);
    }
  });
  return { values, removed };
}
function transportWith(
  invoke: RpcTransport['commands']['invoke'],
  dispose: () => void = () => {},
): RpcTransport {
  return {
    commands: { invoke },
    events: {
      listen: async () => () => {},
      once: async () => () => {},
      emit: async () => {},
      listenResync: () => () => {},
      dispose,
    },
    icons: { url: () => '' },
  };
}

test('capabilities require both an allowed command and the server permission', () => {
  const c = capabilitiesFor(viewer);
  assert.equal(c.canCall('get_app_settings'), true);
  assert.equal(c.canCall('set_proxy_mode'), false);
  assert.equal(c.canCall('unregistered'), false);
  assert.equal(c.hasPermission('meta:read'), true);
  assert.equal(c.isReadOnly('proxy:write'), true);
  assert.equal(
    capabilitiesFor({
      ...viewer,
      permissions: { remote: 'write' },
    }).hasPermission('remote:write'),
    false,
  );
});

test('principal marker is stable under permission order but changes with scope or session', () => {
  assert.equal(
    principalKey(viewer),
    principalKey({
      ...viewer,
      permissions: { settings: 'read', proxy: 'read' },
    }),
  );
  assert.notEqual(
    principalKey(viewer),
    principalKey({
      ...viewer,
      permissions: { proxy: 'write', settings: 'read' },
    }),
  );
  assert.notEqual(
    principalKey(viewer),
    principalKey({ ...viewer, principal: { kind: 'session', id: 'viewer-2' } }),
  );
});

test('principal change clears only application mirrors, styles and cached queries before mount', (t) => {
  const { values, removed } = environment(t);
  const queryClient = new QueryClient();
  for (const key of [
    'nyanpasu-kv-:old',
    THEME_PALETTE_KEY,
    THEME_CSS_VARS_KEY,
    CACHED_LANGUAGE_STORAGE_KEY,
    'unrelated',
  ]) {
    values.set(key, 'old');
  }
  queryClient.setQueryData(['rpc', 'old'], 'private');
  const marker = reconcilePrincipalMarker(viewer, queryClient);
  assert.deepEqual(
    [...values.keys()].sort(),
    [PRINCIPAL_MARKER_KEY, 'unrelated'].sort(),
  );
  assert.equal(values.get(PRINCIPAL_MARKER_KEY), marker);
  assert.deepEqual(removed, ['chimera-custom-css-item-old']);
  assert.equal(queryClient.getQueryData(['rpc', 'old']), undefined);
  queryClient.setQueryData(['rpc', 'current'], 'current');
  reconcilePrincipalMarker(viewer, queryClient);
  assert.equal(queryClient.getQueryData(['rpc', 'current']), 'current');
});

test('typed query bindings use RPC wire names, separate keys and no mutation retries', async () => {
  const calls: Array<[string, Record<string, unknown> | undefined]> = [];
  const rpc = createRpcClient(
    transportWith(
      async <T>(method: string, params?: Record<string, unknown>) => {
        calls.push([method, params]);
        return (method === 'rpc_describe' ? viewer : null) as T;
      },
    ),
  );
  const { queries, mutations } = createQueryBindings(rpc);
  const cache = new QueryClient();
  assert.deepEqual(queries.rpcDescribe().queryKey, ['rpc', 'rpcDescribe']);
  assert.equal((await cache.fetchQuery(queries.rpcDescribe())).protocol, 2);
  assert.equal(mutations.createRemoteAccessToken().retry, false);
  assert.equal(mutations.createRemoteAccessToken().gcTime, 0);
  assert.equal(mutations.createHttpLaunchUrl().gcTime, 0);
  const config = { http: { enabled: false } };
  await mutations.setRemoteAccess().mutationFn!(config, {} as never);
  assert.deepEqual(calls, [
    ['rpc_describe', undefined],
    ['set_remote_access', { config }],
  ]);
  cache.clear();
});

test('401 closes streams, clears the revoked principal and prevents late responses', async (t) => {
  const { values } = environment(t);
  let on401: () => void = () => {};
  let disposed = 0;
  let login = 0;
  let closed = 0;
  let finish: (value: unknown) => void = () => {};
  let calls = 0;
  const session = createBrowserRpcSession({
    navigateToLogin: () => login++,
    onClosed: () => closed++,
    createTransport: (cb) => {
      on401 = cb;
      return transportWith(
        async <T>(method: string) => {
          calls++;
          if (method === 'rpc_describe') return viewer as T;
          return new Promise<unknown>(
            (resolve) => (finish = resolve),
          ) as Promise<T>;
        },
        () => disposed++,
      );
    },
  });
  const snapshot = await session.describe();
  reconcilePrincipalMarker(snapshot, session.queryClient);
  session.queryClient.setQueryData(['rpc', 'private'], 'value');
  values.set('nyanpasu-kv-:private', 'value');
  const pending = session.rpc.getAppSettings();
  on401();
  on401();
  finish({ language: 'en' });
  await assert.rejects(pending, /session is closed/);
  assert.equal(values.has(PRINCIPAL_MARKER_KEY), false);
  assert.equal(values.has('nyanpasu-kv-:private'), false);
  assert.equal(session.queryClient.getQueryData(['rpc', 'private']), undefined);
  assert.deepEqual([disposed, login, closed], [1, 1, 1]);
  await assert.rejects(session.rpc.getAppSettings(), /session is closed/);
  assert.equal(calls, 2);
  session.dispose();
  assert.equal(disposed, 1);
});

test('browser startup rejects incompatible protocols and desktop identity', async () => {
  for (const snapshot of [
    { ...viewer, protocol: 1 },
    {
      ...viewer,
      transport: 'desktop',
      principal: { kind: 'desktop', window: 'main' },
    },
  ]) {
    const session = createBrowserRpcSession({
      navigateToLogin: () => {},
      createTransport: () => transportWith(async <T>() => snapshot as T),
    });
    await assert.rejects(
      session.describe(),
      /Incompatible RPC discovery response|Invalid browser RPC principal/,
    );
    session.dispose();
  }
});

test('unauthorized queries are not retried and closing does not navigate twice', async () => {
  let count = 0,
    login = 0;
  const session = createBrowserRpcSession({
    navigateToLogin: () => login++,
    createTransport: () =>
      transportWith(async () => {
        count++;
        throw new RpcFailure('rpc_describe', {
          kind: 'unauthorized',
          message: 'login',
        });
      }),
  });
  await assert.rejects(
    session.queryClient.fetchQuery({
      queryKey: ['rpc', 'test'],
      queryFn: session.describe,
    }),
    RpcFailure,
  );
  assert.equal(count, 1);
  session.revoke();
  session.revoke();
  assert.equal(login, 1);
});

test('logout posts same-origin, preserves session on failed response, and clears after success', async (t) => {
  const { values } = environment(t);
  const old = globalThis.fetch;
  t.onTestFinished(() => {
    globalThis.fetch = old;
  });
  let status = 503;
  let login = 0;
  let disposed = 0;
  const calls: Array<[string, RequestInit | undefined]> = [];
  globalThis.fetch = (async (path: string, init?: RequestInit) => {
    calls.push([path, init]);
    return new Response(null, { status });
  }) as typeof fetch;
  const session = createBrowserRpcSession({
    navigateToLogin: () => login++,
    createTransport: () =>
      transportWith(
        async <T>() => viewer as T,
        () => disposed++,
      ),
  });
  reconcilePrincipalMarker(await session.describe(), session.queryClient);
  values.set('nyanpasu-kv-:private', 'value');
  await assert.rejects(session.logout(), /Logout failed/);
  assert.equal(session.isActive(), true);
  assert.equal(login, 0);
  assert.equal(values.has('nyanpasu-kv-:private'), true);
  status = 204;
  await session.logout();
  await session.logout();
  assert.equal(session.isActive(), false);
  assert.equal(values.has('nyanpasu-kv-:private'), false);
  assert.deepEqual([login, disposed, calls.length], [1, 1, 2]);
  assert.deepEqual(calls[0], [
    '/bridge/logout',
    { method: 'POST', credentials: 'same-origin', redirect: 'error' },
  ]);
});

test('logout releases owned log sessions before invalidating the browser cookie', async (t) => {
  const { values } = environment(t);
  const originalFetch = globalThis.fetch;
  t.onTestFinished(() => {
    globalThis.fetch = originalFetch;
  });
  const calls: string[] = [];
  let login = 0;
  globalThis.fetch = (async () => {
    calls.push('logout');
    return new Response(null, { status: 204 });
  }) as typeof fetch;
  const session = createBrowserRpcSession({
    navigateToLogin: () => login++,
    createTransport: () =>
      transportWith(async <T>(method: string) => {
        calls.push(method);
        if (method === 'rpc_describe') return viewer as T;
        if (method === 'open_log_session') {
          return { id: 'tracked', lease_ms: 45000 } as T;
        }
        return null as T;
      }),
  });
  reconcilePrincipalMarker(await session.describe(), session.queryClient);
  await session.rpc.openLogSession('app', { request_id: 'test', file: null });
  await session.logout();
  assert.deepEqual(calls, [
    'rpc_describe',
    'open_log_session',
    'close_log_session',
    'logout',
  ]);
  assert.equal(login, 1);
  assert.equal(session.isActive(), false);
  assert.equal(values.has(PRINCIPAL_MARKER_KEY), false);
});

test('forced revocation attempts closing owned log leases and clears local authority', async (t) => {
  const { values } = environment(t);
  let revoke: () => void = () => {};
  const calls: string[] = [];
  let redirects = 0;
  const session = createBrowserRpcSession({
    navigateToLogin: () => redirects++,
    createTransport: (cb) => {
      revoke = cb;
      return transportWith(async <T>(method: string) => {
        calls.push(method);
        if (method === 'rpc_describe') return viewer as T;
        if (method === 'open_log_session') {
          return { id: 'owned-lease', lease_ms: 45000 } as T;
        }
        if (method === 'close_log_session') {
          throw new Error('HTTP 401: revoked');
        }
        return null as T;
      });
    },
  });
  reconcilePrincipalMarker(await session.describe(), session.queryClient);
  await session.rpc.openLogSession('app', { request_id: 'test', file: null });
  revoke();
  revoke();
  assert.equal(session.isActive(), false);
  assert.equal(values.has(PRINCIPAL_MARKER_KEY), false);
  assert.equal(redirects, 1);
  await assert.rejects(
    session.rpc.queryLogsSummary('app', {
      session: 'owned-lease',
      direction: 'latest',
      cursor: null,
      filter: { levels: [], from_ms: null, to_ms: null },
      limit: 50,
    }),
    /session is closed/,
  );
  assert.deepEqual(calls, [
    'rpc_describe',
    'open_log_session',
    'close_log_session',
  ]);
});

test('WebUI queries the core skill summary by core without adding native placement commands', async (t) => {
  const calls: unknown[] = [];
  const rpc = createRpcClient(
    transportWith(
      async <T>(method: string, params?: Record<string, unknown>) => {
        calls.push([method, params]);
        return [{ name: 'fixture', installed: true }] as T;
      },
    ),
  );
  const { queries } = createQueryBindings(rpc);
  const cache = new QueryClient();
  t.onTestFinished(() => cache.clear());
  const summary = queries.getCoreAgentSkillsSummary('chimera-client');
  assert.deepEqual(summary.queryKey, [
    'rpc',
    'getCoreAgentSkillsSummary',
    'chimera-client',
  ]);
  assert.deepEqual(await cache.fetchQuery(summary), [
    { name: 'fixture', installed: true },
  ]);
  assert.deepEqual(calls, [
    ['get_core_agent_skills_summary', { coreType: 'chimera-client' }],
  ]);
  for (const command of [
    'getCoreAgentSkills',
    'getCliIntegration',
    'installAgentSkill',
    'setCliUserPath',
  ]) {
    assert.equal(command in rpc, false, command);
  }
});
