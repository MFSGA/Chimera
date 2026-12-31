import { useSettings } from '@chimera/interface';
import { cn } from '@chimera/ui';
import { CssBaseline, useMediaQuery } from '@mui/material';
import { StyledEngineProvider } from '@mui/material/styles';
import { createFileRoute, useLocation } from '@tanstack/react-router';
import { useAtom, useSetAtom } from 'jotai';
import { PropsWithChildren, useEffect } from 'react';
import { ActivityEntry } from '@/components/activity/activity-entry';
import { ActivityHydrator } from '@/components/activity/activity-hydrator';
import { ActivityProvider } from '@/components/activity/activity-provider';
import { NoticeOverlay } from '@/components/activity/notice-overlay';
import { AppContainer } from '@/components/app/app-container';
import { ProviderCapabilities } from '@/components/auth/provider-capabilities';
import NoticeProvider from '@/components/layout/notice-provider';
import PageTransition from '@/components/layout/page-transition';
import { ThemeModeProvider } from '@/components/layout/use-custom-theme';
import ChimeraUpdateProvider from '@/components/providers/chimera-update-provider';
import UpdaterDialog from '@/components/updater/updater-dialog-wrapper';
import { LegacyUpdaterAdapter } from '@/features/updater/legacy-updater-adapter';
import { FileRouteTypes } from '@/routeTree.gen';
import { atomIsDrawer, memorizedRoutePathAtom } from '@/store';

export const Route = createFileRoute('/(legacy)')({
  component: Layout,
});

const QueryLoaderProvider = ({ children }: PropsWithChildren) => {
  const {
    query: { isLoading },
  } = useSettings();

  return isLoading ? null : children;
};

function Layout() {
  // Keep the legacy drawer threshold independent of the main UI's ref breakpoints.
  const isDrawerLayout = useMediaQuery('(max-width:799.95px)');
  const [isDrawer, setIsDrawer] = useAtom(atomIsDrawer);
  const setMemorizedPath = useSetAtom(memorizedRoutePathAtom);
  const pathname = useLocation({
    select: (location) => location.pathname,
  });

  useEffect(() => {
    if (pathname !== '/') {
      setMemorizedPath(pathname as FileRouteTypes['to']);
    }
  }, [pathname, setMemorizedPath]);

  useEffect(() => {
    setIsDrawer(isDrawerLayout);
  }, [isDrawerLayout, setIsDrawer]);

  return (
    <QueryLoaderProvider>
      <ChimeraUpdateProvider>
        <ProviderCapabilities>
          <ActivityProvider>
            <ActivityHydrator>
              <NoticeOverlay />
              <StyledEngineProvider injectFirst>
                <ThemeModeProvider>
                  <CssBaseline />
                  <NoticeProvider />
                  <UpdaterDialog />
                  <LegacyUpdaterAdapter />
                  <div className="fixed right-12 bottom-4 z-40">
                    <ActivityEntry />
                  </div>

                  <AppContainer isDrawer={isDrawer}>
                    <PageTransition
                      className={cn(
                        'absolute inset-4 top-10',
                        !isDrawer && 'left-0',
                      )}
                    />
                  </AppContainer>
                </ThemeModeProvider>
              </StyledEngineProvider>
            </ActivityHydrator>
          </ActivityProvider>
        </ProviderCapabilities>
      </ChimeraUpdateProvider>
    </QueryLoaderProvider>
  );
}
