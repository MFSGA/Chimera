import { useNativeProxies } from '@chimera/interface';
import AnimatedTabs, { AnimatedTabsItem } from '@chimera/ui/animated-tabs';
import { Button } from '@chimera/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@chimera/ui/dropdown-menu';
import { cn } from '@chimera/utils';
import { Link, useMatchRoute } from '@tanstack/react-router';
import Apps from '~icons/material-symbols/apps';
import DashboardRounded from '~icons/material-symbols/dashboard-rounded';
import DesignServicesRounded from '~icons/material-symbols/design-services-rounded';
import ExitToAppRounded from '~icons/material-symbols/exit-to-app-rounded';
import GridViewOutlineRounded from '~icons/material-symbols/grid-view-outline-rounded';
import LanOutlineRounded from '~icons/material-symbols/lan-outline-rounded';
import MenuRounded from '~icons/material-symbols/menu-rounded';
import Public from '~icons/material-symbols/public';
import SettingsEthernetRounded from '~icons/material-symbols/settings-ethernet-rounded';
import SettingsRounded from '~icons/material-symbols/settings-rounded';
import SmartToyRounded from '~icons/material-symbols/smart-toy-rounded';
import TerminalRounded from '~icons/material-symbols/terminal-rounded';
import { ComponentProps, ReactElement, ReactNode, useMemo } from 'react';
import {
  RegisterContextMenu,
  RegisterContextMenuContent,
  RegisterContextMenuTrigger,
} from '@/components/providers/context-menu-provider';
import { useSectionWindows } from '@/components/providers/section-windows-provider';
import { useUiSwitch } from '@/features/ui-switch/use-ui-switch';
import * as m from '@/paraglide/messages';
import type { FileRoutesByTo } from '@/routeTree.gen';
import { sectionOfPath } from '@/utils/sections';
import { SectionMenuItems } from './section-menu-items';

function NavbarButton({
  to,
  params,
  section,
  children,
}: {
  to: keyof FileRoutesByTo;
  params?: Record<string, string>;
  section?: keyof FileRoutesByTo;
  children: ReactNode;
}) {
  const matchRoute = useMatchRoute();
  const isActive = !!matchRoute(
    (section
      ? { to: section, fuzzy: true }
      : { to, params, fuzzy: true }) as Parameters<typeof matchRoute>[0],
  );
  const sectionWindows = useSectionWindows();
  const page = sectionOfPath(to);
  if (page && sectionWindows?.detached.includes(page)) return null;
  const button = (
    <AnimatedTabsItem
      className={cn('md:min-w-max md:flex-none [&_svg]:size-5')}
      data-active={String(isActive)}
      data-slot="animated-tabs-item"
      isActive={isActive}
      asChild
    >
      <Link to={to as never} params={params as never}>
        {children}
      </Link>
    </AnimatedTabsItem>
  );
  if (!page || !sectionWindows) return button;
  return (
    <RegisterContextMenu>
      <RegisterContextMenuTrigger asChild>{button}</RegisterContextMenuTrigger>
      <RegisterContextMenuContent>
        <SectionMenuItems section={page} />
      </RegisterContextMenuContent>
    </RegisterContextMenu>
  );
}

const NavbarLabel = ({ className, ...props }: ComponentProps<'span'>) => {
  return (
    <span
      className={cn('text-sm font-medium text-nowrap', className)}
      data-slot="navbar-label"
      {...props}
    />
  );
};

const MoblieNavbarContainer = ({
  className,
  ...props
}: ComponentProps<'div'>) => {
  return (
    <div
      className={cn(
        'flex min-w-0 flex-1 flex-col items-center gap-1',
        className,
      )}
      data-slot="mobile-navbar-container"
      {...props}
    />
  );
};

const ProxiesNavbarButton = (): ReactElement => {
  const { data: proxies } = useNativeProxies();
  const firstGroup = proxies?.groups[0]?.name;
  return useMemo(
    () =>
      firstGroup ? (
        <NavbarButton
          to="/main/proxies/group/$name"
          params={{ name: firstGroup }}
          section="/main/proxies"
        >
          <Public />
          <NavbarLabel>{m.navbar_label_proxies()}</NavbarLabel>
        </NavbarButton>
      ) : (
        <NavbarButton to="/main/proxies">
          <Public />
          <NavbarLabel>{m.navbar_label_proxies()}</NavbarLabel>
        </NavbarButton>
      ),
    [firstGroup],
  );
};

export const DefaultNavbar = () => {
  return (
    <AnimatedTabs
      className={cn(
        'bg-transparent!',
        '**:data-[slot=animated-tabs-indicator]:bg-inverse-primary',
        '**:dark:data-[slot=animated-tabs-indicator]:bg-primary-container',
      )}
      data-slot="app-navbar"
      variant="pill"
      size="sm"
    >
      <NavbarButton to="/main/dashboard">
        <DashboardRounded />
        <NavbarLabel>{m.navbar_label_dashboard()}</NavbarLabel>
      </NavbarButton>

      <ProxiesNavbarButton />

      <NavbarButton
        to="/main/profiles/$type"
        params={{ type: 'profile' }}
        section="/main/profiles"
      >
        <GridViewOutlineRounded />
        <NavbarLabel>{m.navbar_label_profiles()}</NavbarLabel>
      </NavbarButton>

      <NavbarButton to="/main/connections">
        <SettingsEthernetRounded />
        <NavbarLabel>{m.navbar_label_connections()}</NavbarLabel>
      </NavbarButton>

      <NavbarButton to="/main/topology">
        <LanOutlineRounded />
        <NavbarLabel>{m.topology_title()}</NavbarLabel>
      </NavbarButton>

      <NavbarButton to="/main/rules">
        <DesignServicesRounded />
        <NavbarLabel>{m.navbar_label_rules()}</NavbarLabel>
      </NavbarButton>

      <NavbarButton to="/main/logs">
        <TerminalRounded />
        <NavbarLabel>{m.navbar_label_logs()}</NavbarLabel>
      </NavbarButton>

      <NavbarButton to="/main/settings/system" section="/main/settings">
        <SettingsRounded />
        <NavbarLabel>{m.navbar_label_settings()}</NavbarLabel>
      </NavbarButton>

      <NavbarButton to="/main/providers">
        <Apps />
        <NavbarLabel>{m.navbar_label_providers()}</NavbarLabel>
      </NavbarButton>
    </AnimatedTabs>
  );
};

export const MobileNavbar = () => {
  const { switchToLegacy, isPending } = useUiSwitch();

  return (
    <AnimatedTabs
      className={cn(
        'h-full w-full bg-transparent! py-2',
        '**:data-[slot=animated-tabs-indicator]:bg-inverse-primary',
        '**:dark:data-[slot=animated-tabs-indicator]:bg-on-primary',
      )}
      variant="pill"
      size="sm"
    >
      <MoblieNavbarContainer>
        <NavbarButton to="/main/dashboard">
          <DashboardRounded />
        </NavbarButton>
        {m.navbar_label_dashboard()}
      </MoblieNavbarContainer>

      <MoblieNavbarContainer>
        <NavbarButton to="/main/proxies">
          <Public />
        </NavbarButton>
        {m.navbar_label_proxies()}
      </MoblieNavbarContainer>

      <MoblieNavbarContainer>
        <NavbarButton to="/main/connections">
          <SettingsEthernetRounded />
        </NavbarButton>
        {m.navbar_label_connections()}
      </MoblieNavbarContainer>

      <MoblieNavbarContainer>
        <NavbarButton to="/main/settings/system" section="/main/settings">
          <SettingsRounded />
        </NavbarButton>
        {m.navbar_label_settings()}
      </MoblieNavbarContainer>

      <DropdownMenu>
        <MoblieNavbarContainer>
          <DropdownMenuTrigger asChild>
            <Button
              className="min-w-0 flex-1 bg-transparent! px-4 text-current"
              variant="flat"
            >
              <MenuRounded className="size-5" />
            </Button>
          </DropdownMenuTrigger>
          {m.navbar_label_more()}
        </MoblieNavbarContainer>

        <DropdownMenuContent>
          <DropdownMenuItem asChild>
            <Link to={'/main/assistant' as never}>
              <SmartToyRounded />
              <span>{m.agent_title()}</span>
            </Link>
          </DropdownMenuItem>
          <DropdownMenuItem asChild>
            <Link
              to={'/main/profiles/$type' as never}
              params={{ type: 'profile' } as never}
            >
              <GridViewOutlineRounded />
              <span>{m.navbar_label_profiles()}</span>
            </Link>
          </DropdownMenuItem>
          <DropdownMenuItem asChild>
            <Link to={'/main/topology' as never}>
              <LanOutlineRounded />
              <span>{m.topology_title()}</span>
            </Link>
          </DropdownMenuItem>
          <DropdownMenuItem asChild>
            <Link to={'/main/rules' as never}>
              <DesignServicesRounded />
              <span>{m.navbar_label_rules()}</span>
            </Link>
          </DropdownMenuItem>
          <DropdownMenuItem asChild>
            <Link to={'/main/logs' as never}>
              <TerminalRounded />
              <span>{m.navbar_label_logs()}</span>
            </Link>
          </DropdownMenuItem>
          <DropdownMenuItem asChild>
            <Link to={'/main/providers' as never}>
              <Apps />
              <span>{m.navbar_label_providers()}</span>
            </Link>
          </DropdownMenuItem>
          <DropdownMenuItem
            disabled={isPending}
            onSelect={() => void switchToLegacy()}
          >
            <ExitToAppRounded />
            <span>Switch to Legacy UI</span>
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </AnimatedTabs>
  );
};

export function LegacyNavbarButton() {
  const { switchToLegacy, isPending } = useUiSwitch();

  return (
    <Button
      className="ml-auto flex h-9 items-center gap-2 px-4 [&_svg]:size-5"
      loading={isPending}
      onClick={() => void switchToLegacy()}
    >
      <ExitToAppRounded />
      <NavbarLabel>Switch to Legacy UI</NavbarLabel>
    </Button>
  );
}
