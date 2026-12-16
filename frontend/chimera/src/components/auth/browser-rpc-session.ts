import {
  createDefaultRpcTransport,
  createRpcClient,
  RpcFailure,
  type RpcTransport,
} from '@chimera/interface';
import { QueryClient } from '@tanstack/react-query';
import {
  clearPrincipalState,
  clearRevokedPrincipalState,
  principalKey,
  readPrincipalMarker,
} from './principal-marker';

export interface BrowserSessionOptions {
  navigateToLogin?: () => void;
  reload?: () => void;
  onClosed?: () => void;
  /** Optional transport factory for deterministic tests. */
  createTransport?: (onUnauthorized: () => void) => RpcTransport;
}

export function createBrowserRpcSession(options: BrowserSessionOptions = {}) {
  let closed = false;
  let expectedMarker: string | null = null;
  const queryClient = new QueryClient({
    defaultOptions: {
      queries: {
        retry: (count, error) =>
          !(
            error instanceof RpcFailure &&
            error.envelope.kind === 'unauthorized'
          ) && count < 2,
      },
      mutations: { retry: false },
    },
  });
  const navigateToLogin =
    options.navigateToLogin ?? (() => window.location.replace('/login'));
  const reloadDocument = options.reload ?? (() => window.location.reload());
  const revoke = () => {
    if (closed) return;
    // Best-effort: a revoked cookie may already be invalid, in which case the
    // bounded server lease reclaims the session. Never retain its ID locally.
    void rpc.clearTrackedLogSessions();
    closed = true;
    transport.events.dispose();
    clearRevokedPrincipalState(queryClient);
    options.onClosed?.();
    navigateToLogin();
  };
  const transport =
    options.createTransport?.(revoke) ??
    createDefaultRpcTransport(
      { bridge: 'none', platform: { surface: 'browser' } },
      { onUnauthorized: revoke },
    );
  const rpc = createRpcClient({
    ...transport,
    commands: {
      async invoke<T>(method: string, params?: Record<string, unknown>) {
        if (closed) throw new Error('Browser RPC session is closed');
        const result = await transport.commands.invoke<T>(method, params);
        if (closed) throw new Error('Browser RPC session is closed');
        return result;
      },
    },
  });
  const describe = async () => {
    const snapshot = await rpc.rpcDescribe();
    if (
      snapshot.transport !== 'http' ||
      !['session', 'token', 'anonymous'].includes(snapshot.principal.kind)
    ) {
      throw new Error('Invalid browser RPC principal');
    }
    expectedMarker = principalKey(snapshot);
    return snapshot;
  };
  const reload = () => {
    if (closed) return;
    // Best-effort: a revoked cookie may already be invalid, in which case the
    // bounded server lease reclaims the session. Never retain its ID locally.
    void rpc.clearTrackedLogSessions();
    closed = true;
    transport.events.dispose();
    // The other tab has already written its marker. Preserve it; this page will reconcile on load.
    clearPrincipalState(queryClient);
    options.onClosed?.();
    reloadDocument();
  };
  return {
    isActive: () =>
      !closed &&
      expectedMarker !== null &&
      readPrincipalMarker() === expectedMarker,
    rpc,
    queryClient,
    describe,
    revoke,
    async logout() {
      if (closed) return;
      // Close owned leases before the server invalidates this browser cookie.
      await rpc.clearTrackedLogSessions();
      if (closed) return;
      const response = await fetch('/bridge/logout', {
        method: 'POST',
        credentials: 'same-origin',
        redirect: 'error',
      });
      if (!response.ok && response.status !== 401) {
        throw new Error('Logout failed');
      }
      revoke();
    },
    reload,
    dispose: () => {
      if (closed) return;
      void rpc.clearTrackedLogSessions();
      closed = true;
      transport.events.dispose();
      queryClient.clear();
    },
  };
}
