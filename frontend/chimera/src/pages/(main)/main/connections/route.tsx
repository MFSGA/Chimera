import { useClashRules } from '@chimera/interface';
import {
  NavigationSidebar,
  NavigationSidebarContent,
  NavigationSidebarItem,
  NavigationSidebarToggle,
} from '@chimera/ui/navigation-sidebar';
import { ScrollArea } from '@chimera/ui/scroll-area';
import { SidebarProvider, useSidebar } from '@chimera/ui/slider-sidebar';
import { createFileRoute, Link, Outlet } from '@tanstack/react-router';
import ListRounded from '~icons/material-symbols/lists-rounded';
import { useMemo, type PropsWithChildren, type ReactNode } from 'react';
import z from 'zod';
import { keepReturn } from '@/components/router/cross-navigation';
import { useIsMobileOrTablet } from '@/hooks/use-is-moblie';
import * as m from '@/paraglide/messages';
import { dataPageLayoutVariants } from '../_modules/data-page';
import { RANGES, searchFilterSchema } from '../_modules/traffic-filters';
import ProxyIcon from '../rules/_modules/proxy-icon';

export const Route = createFileRoute('/(main)/main/connections')({
  component: RouteComponent,
  validateSearch: z.object({
    proxy: z.string().optional().nullable(),
    scope: z.enum(['all', 'active', 'closed']).optional(),
    range: z.enum(RANGES).optional(),
    filters: z.array(searchFilterSchema).optional(),
    q: z.string().optional(),
  }),
});

const Item = ({
  item,
  children,
  icon,
}: PropsWithChildren<{
  item?: string;
  icon: ReactNode;
}>) => {
  const { proxy } = Route.useSearch();
  const { setOpen } = useSidebar();
  const compact = useIsMobileOrTablet();

  return (
    <NavigationSidebarItem
      active={(item ?? null) === (proxy ?? null)}
      icon={icon}
      data-slot="connections-proxy-filter"
      data-proxy={item ?? ''}
      onClick={() => {
        if (compact) setOpen(false);
      }}
      renderLink={(content) => (
        <Link
          to="/main/connections"
          search={(previous) => ({
            ...previous,
            proxy: item,
          })}
          state={keepReturn}
        >
          {content}
        </Link>
      )}
    >
      {children}
    </NavigationSidebarItem>
  );
};

const ProxySelector = () => {
  const { data } = useClashRules();

  const allProxy = useMemo(() => {
    const proxies =
      data?.rules
        .map((rule) => rule.proxy)
        .filter((proxy): proxy is string => !!proxy) ?? [];

    return [...new Set(proxies)];
  }, [data]);

  return (
    <NavigationSidebarContent className="pb-16">
      <Item icon={<ListRounded />}>{m.connections_all_connections()}</Item>

      {allProxy.map((item) => (
        <Item key={item} item={item} icon={<ProxyIcon groupName={item} />}>
          {item}
        </Item>
      ))}
    </NavigationSidebarContent>
  );
};

function RouteComponent() {
  return (
    <SidebarProvider defaultOpen={false}>
      <div className={dataPageLayoutVariants()} data-slot="connections-layout">
        <NavigationSidebar aria-label={m.connections_all_connections()}>
          <ScrollArea className="min-h-0 w-full flex-1 [&>div>div]:block!">
            <ProxySelector />
          </ScrollArea>

          <NavigationSidebarToggle expandLabel={m.navigation_sidebar_expand()}>
            {m.navigation_sidebar_collapse()}
          </NavigationSidebarToggle>
        </NavigationSidebar>

        <Outlet />
      </div>
    </SidebarProvider>
  );
}
