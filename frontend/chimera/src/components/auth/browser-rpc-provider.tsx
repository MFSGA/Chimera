import { KvStorageProvider, RpcProvider } from '@chimera/interface';
import { QueryClientProvider } from '@tanstack/react-query';
import {
  createContext,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from 'react';
import { AuthBootstrapGate } from './auth-bootstrap-gate';
import { createBrowserRpcSession } from './browser-rpc-session';

const LogoutContext = createContext<(() => Promise<void>) | null>(null);
export function useBrowserLogout() {
  const logout = useContext(LogoutContext);
  if (!logout) throw new Error('Browser session provider required');
  return logout;
}

/** Browser composition boundary. Never mount the native RootProvider here. */
export function BrowserRpcProvider({
  children,
  pending,
  renderError,
}: {
  children: ReactNode;
  pending?: ReactNode;
  renderError?: (error: unknown, retry: () => void) => ReactNode;
}) {
  const [session, setSession] = useState<ReturnType<
    typeof createBrowserRpcSession
  > | null>(null);
  useEffect(() => {
    // Each effect lifetime gets its own transport; StrictMode cleanup cannot dispose a reused one.
    const next = createBrowserRpcSession({
      onClosed: () =>
        setSession((current) => (current === next ? null : current)),
    });
    setSession(next);
    return () => next.dispose();
  }, []);
  if (!session) return pending ?? null;
  return (
    <QueryClientProvider client={session.queryClient}>
      <AuthBootstrapGate
        describe={session.describe}
        reportFrontendEvents={async (batch) => {
          if (session.isActive()) await session.rpc.reportFrontendEvents(batch);
        }}
        queryClient={session.queryClient}
        navigateToLogin={session.revoke}
        reload={session.reload}
        pending={pending}
        renderError={renderError}
      >
        <RpcProvider rpc={session.rpc}>
          <KvStorageProvider persistence="local" isActive={session.isActive}>
            <LogoutContext.Provider value={session.logout}>
              {children}
            </LogoutContext.Provider>
          </KvStorageProvider>
        </RpcProvider>
      </AuthBootstrapGate>
    </QueryClientProvider>
  );
}
