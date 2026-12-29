import { ClashWSProvider } from '@chimera/interface';
import { TooltipProvider } from '@chimera/ui/tooltip';
import {
  createRootRoute,
  createRoute,
  createRouter,
  Link,
  Outlet,
  RouterProvider,
  useNavigate,
  useRouterState,
} from '@tanstack/react-router';
import { StrictMode, useEffect, useState, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import * as m from '@/paraglide/messages';
import { LogsPage } from './browser/logs-page';
import { BrowserMessage, DashboardPage, ProxiesPage } from './browser/pages';
import { ProfilesPage } from './browser/profiles-page';
import { ProvidersPage, RulesPage } from './browser/proxy-pages';
import {
  canOpenBrowserPage,
  visibleBrowserPages,
  type BrowserPath,
} from './browser/routes';
import { SettingsPage } from './browser/settings-page';
import { ConnectionsPage, TopologyPage } from './browser/traffic-pages';
import {
  BrowserRpcProvider,
  useBrowserLogout,
} from './components/auth/browser-rpc-provider';
import { useCapabilities } from './components/auth/capabilities';
import { reactRootErrorOptions } from './services/error-reporting';

const titles: Record<BrowserPath, () => string> = {
  '/main/dashboard': m.webui_dashboard,
  '/main/proxies': m.webui_proxies,
  '/main/profiles': m.navbar_label_profiles,
  '/main/connections': m.navbar_label_connections,
  '/main/topology': m.webui_traffic,
  '/main/rules': m.navbar_label_rules,
  '/main/providers': m.navbar_label_providers,
  '/main/settings': m.webui_settings,
  '/main/logs': m.webui_logs,
};
function GatedPage({
  path,
  children,
}: {
  path: BrowserPath;
  children: ReactNode;
}) {
  const { canCall } = useCapabilities();
  if (!canOpenBrowserPage(path, canCall)) {
    return <BrowserMessage>{m.webui_page_denied()}</BrowserMessage>;
  }
  return <>{children}</>;
}
function BrowserShell() {
  const { canCall, role, principal } = useCapabilities();
  const logout = useBrowserLogout();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const pages = visibleBrowserPages(canCall);
  return (
    <TooltipProvider>
      <ClashWSProvider enabled={canCall('get_clash_ws_snapshot')}>
        <div
          className="bg-surface text-on-surface h-dvh overflow-auto select-text"
          data-slot="browser-shell"
        >
          <header className="border-outline-variant bg-surface sticky top-0 z-10 border-b px-4 py-3">
            <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3">
              <h1 className="text-lg font-semibold">Clash Chimera</h1>
              <div className="flex items-center gap-3 text-sm">
                <span>{role ?? principal.kind}</span>
                {principal.kind === 'anonymous' ? (
                  <a className="underline" href="/login">
                    {m.webui_login()}
                  </a>
                ) : (
                  <button
                    type="button"
                    disabled={busy}
                    className="border-outline rounded border px-3 py-1.5 disabled:opacity-50"
                    onClick={() => {
                      setBusy(true);
                      setFailed(false);
                      void logout().catch(() => {
                        setFailed(true);
                        setBusy(false);
                      });
                    }}
                  >
                    {m.webui_logout()}
                  </button>
                )}
              </div>
            </div>
            <nav
              className="mx-auto mt-3 flex max-w-6xl flex-wrap gap-2"
              aria-label={m.webui_navigation()}
            >
              {pages.map((page) => (
                <Link
                  key={page.path}
                  to={page.path}
                  activeProps={{
                    className: 'bg-primary-container text-on-primary-container',
                  }}
                  className="rounded-lg px-3 py-2 text-sm"
                >
                  {titles[page.path]()}
                </Link>
              ))}
            </nav>
          </header>
          <main className="mx-auto max-w-6xl space-y-4 p-4 md:p-6">
            {failed && <BrowserMessage>{m.common_error()}</BrowserMessage>}
            {pages.length === 0 ? (
              <BrowserMessage>{m.webui_no_pages()}</BrowserMessage>
            ) : (
              <>
                <h2 className="text-xl font-medium">
                  {titles[pathname as BrowserPath]?.() ?? m.webui_page_denied()}
                </h2>
                <Outlet />
              </>
            )}
          </main>
        </div>
      </ClashWSProvider>
    </TooltipProvider>
  );
}
function BrowserRoot() {
  return (
    <BrowserRpcProvider
      pending={
        <div role="status" className="p-4">
          {m.common_loading()}
        </div>
      }
      renderError={(_error, retry) => (
        <div className="p-4" role="alert">
          <p>{m.webui_connection_error()}</p>
          <button className="underline" type="button" onClick={retry}>
            {m.webui_retry()}
          </button>
        </div>
      )}
    >
      <BrowserShell />
    </BrowserRpcProvider>
  );
}
const root = createRootRoute({
  component: BrowserRoot,
  notFoundComponent: () => (
    <BrowserMessage>{m.webui_page_denied()}</BrowserMessage>
  ),
});
/** Resolve the landing route only after rpc_describe establishes the caller's grants. */
function AuthorizedHome() {
  const { canCall } = useCapabilities();
  const navigate = useNavigate();
  const first = visibleBrowserPages(canCall)[0]?.path;
  useEffect(() => {
    if (first) void navigate({ to: first, replace: true });
  }, [first, navigate]);
  return first ? <BrowserMessage>{m.common_loading()}</BrowserMessage> : null;
}
const index = createRoute({
  getParentRoute: () => root,
  path: '/',
  component: AuthorizedHome,
});
const main = createRoute({
  getParentRoute: () => root,
  path: '/main',
  component: AuthorizedHome,
});
const dashboard = createRoute({
  getParentRoute: () => root,
  path: '/main/dashboard',
  component: () => (
    <GatedPage path="/main/dashboard">
      <DashboardPage />
    </GatedPage>
  ),
});
const connections = createRoute({
  getParentRoute: () => root,
  path: '/main/connections',
  component: () => (
    <GatedPage path="/main/connections">
      <ConnectionsPage />
    </GatedPage>
  ),
});
const topology = createRoute({
  getParentRoute: () => root,
  path: '/main/topology',
  component: () => (
    <GatedPage path="/main/topology">
      <TopologyPage />
    </GatedPage>
  ),
});
const profiles = createRoute({
  getParentRoute: () => root,
  path: '/main/profiles',
  component: () => (
    <GatedPage path="/main/profiles">
      <ProfilesPage />
    </GatedPage>
  ),
});
const proxies = createRoute({
  getParentRoute: () => root,
  path: '/main/proxies',
  component: () => (
    <GatedPage path="/main/proxies">
      <ProxiesPage />
    </GatedPage>
  ),
});
const rules = createRoute({
  getParentRoute: () => root,
  path: '/main/rules',
  component: () => (
    <GatedPage path="/main/rules">
      <RulesPage />
    </GatedPage>
  ),
});
const providers = createRoute({
  getParentRoute: () => root,
  path: '/main/providers',
  component: () => (
    <GatedPage path="/main/providers">
      <ProvidersPage />
    </GatedPage>
  ),
});
const settings = createRoute({
  getParentRoute: () => root,
  path: '/main/settings',
  component: () => (
    <GatedPage path="/main/settings">
      <SettingsPage />
    </GatedPage>
  ),
});
const logs = createRoute({
  getParentRoute: () => root,
  path: '/main/logs',
  component: () => (
    <GatedPage path="/main/logs">
      <LogsPage />
    </GatedPage>
  ),
});
export function mountBrowser() {
  const router = createRouter({
    routeTree: root.addChildren([
      index,
      main,
      dashboard,
      connections,
      topology,
      proxies,
      profiles,
      rules,
      providers,
      settings,
      logs,
    ]),
  });
  createRoot(document.getElementById('root')!, reactRootErrorOptions).render(
    <StrictMode>
      <RouterProvider router={router} />
    </StrictMode>,
  );
}
