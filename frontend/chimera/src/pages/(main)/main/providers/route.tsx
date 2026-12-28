import {
  useClashProxiesProvider,
  useClashRulesProvider,
} from '@chimera/interface';
import { cn } from '@chimera/ui';
import { Button } from '@chimera/ui/button';
import { AppContentScrollArea } from '@chimera/ui/scroll-area';
import { Separator } from '@chimera/ui/separator';
import TextMarquee from '@chimera/ui/text-marquee';
import { createFileRoute, Link, useLocation } from '@tanstack/react-router';
import { cva } from 'class-variance-authority';
import { motion } from 'motion/react';
import type { ComponentProps } from 'react';
import { AnimatedOutletPreset } from '@/components/router/animated-outlet';
import { useLeafRouteLayout } from '@/components/router/route-layout';
import { Sidebar, SidebarContent } from '@/components/ui/sidebar';
import useIsMobile from '@/hooks/use-is-moblie';
import * as m from '@/paraglide/messages';
import { ProviderActivity } from './_modules/provider-batch';

export const Route = createFileRoute('/(main)/main/providers')({
  component: ProvidersLayout,
  staticData: { crumb: { title: () => m.navbar_label_providers() } },
});

const NavigateButton = ({
  className,
  ...props
}: ComponentProps<typeof Button>) => {
  return (
    <Button
      className={cn(
        'h-16 w-full rounded-2xl',
        'flex flex-col items-start justify-center gap-2',
        'data-[active=true]:bg-surface-variant/80',
        'data-[active=false]:bg-transparent',
        'data-[active=false]:shadow-none',
        'data-[active=false]:hover:shadow-none',
        'data-[active=false]:hover:bg-surface-variant/30',
        className,
      )}
      asChild
      {...props}
    />
  );
};

const SidebarNavigate = () => {
  const proxiesProvider = useClashProxiesProvider();

  const proxies = proxiesProvider.data
    ? Object.entries(proxiesProvider.data)
    : null;

  const rulesProvider = useClashRulesProvider();

  const rules = rulesProvider.data ? Object.entries(rulesProvider.data) : null;

  const { pathname } = useLocation();

  return (
    <>
      {proxies && proxies.length ? (
        <>
          <div className="flex flex-col gap-2 p-2">
            {proxies.map(([key, data]) => (
              <NavigateButton
                key={key}
                data-active={String(pathname.endsWith(`/proxies/${key}`))}
              >
                <Link
                  to="/main/providers/proxies/$key"
                  params={{
                    key,
                  }}
                >
                  <div className="text-sm font-medium">{data.name}</div>

                  <TextMarquee className="text-xs text-zinc-500">
                    {data.type}
                  </TextMarquee>
                </Link>
              </NavigateButton>
            ))}
          </div>

          <Separator />
        </>
      ) : null}

      {rules && rules.length ? (
        <div className="flex flex-col gap-2 p-2">
          {rules.map(([key, data]) => (
            <NavigateButton
              key={key}
              data-active={String(pathname.endsWith(`/rules/${key}`))}
            >
              <Link
                to="/main/providers/rules/$key"
                params={{
                  key,
                }}
              >
                <div className="text-sm font-medium">{data.name}</div>

                <TextMarquee className="text-xs text-zinc-500">
                  {data.type}
                </TextMarquee>
              </Link>
            </NavigateButton>
          ))}
        </div>
      ) : null}
    </>
  );
};

// A scroll page grows with its content and the viewport scrolls. A fill page
// is exactly as tall as the viewport and uses its full width; its regions
// scroll internally.
const providersContentVariants = cva('mx-auto flex w-full flex-col', {
  variants: {
    layout: {
      scroll: 'container max-w-7xl min-h-full',
      fill: 'h-full',
    },
  },
});

const providersOutletVariants = cva('flex flex-1 flex-col', {
  variants: {
    layout: {
      scroll: '',
      fill: 'min-h-0',
    },
  },
});

function ProvidersLayout() {
  const layout = useLeafRouteLayout() ?? 'scroll';
  const { pathname } = useLocation();
  const isCurrent = pathname === Route.fullPath;
  const isMobile = useIsMobile();

  return (
    <Sidebar data-slot="providers-container">
      {!isCurrent && !isMobile && (
        <motion.div
          animate={{ opacity: 1, x: 0 }}
          initial={{ opacity: 0, x: -24 }}
          transition={{
            duration: 0.28,
            ease: [0.22, 1, 0.36, 1],
          }}
        >
          <SidebarContent
            className="bg-surface-variant/10 [&>div>div]:block!"
            data-slot="providers-sidebar-scroll-area"
          >
            <SidebarNavigate />
          </SidebarContent>
        </motion.div>
      )}

      <AppContentScrollArea
        className={cn(
          'group/providers-content flex-[3_1_auto]',
          'overflow-clip',
          // A fill page scrolls in its own regions. Radix sets the viewport's
          // overflow inline, so only an important class overrides it.
          'data-[layout=fill]:[&>[data-slot=scroll-area-viewport]]:overflow-clip!',
          'data-[layout=fill]:[&>[data-slot=scroll-area-viewport]>div]:min-h-0!',
          'data-[layout=fill]:[&>[data-slot=scroll-area-viewport]>div]:flex-1!',
          'data-[layout=fill]:dark:bg-surface',
        )}
        data-layout={layout}
        data-slot="providers-content-scroll-area"
      >
        <div
          className={providersContentVariants({ layout })}
          data-slot="providers-content"
        >
          <ProviderActivity>
            <AnimatedOutletPreset
              className={providersOutletVariants({ layout })}
            />
          </ProviderActivity>
        </div>
      </AppContentScrollArea>
    </Sidebar>
  );
}
