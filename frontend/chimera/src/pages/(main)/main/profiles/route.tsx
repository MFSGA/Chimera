import { AppContentScrollArea } from '@chimera/ui/scroll-area';
import { Sidebar, SidebarContent } from '@chimera/ui/sidebar';
import { cn } from '@chimera/utils';
import { createFileRoute } from '@tanstack/react-router';
import { cva } from 'class-variance-authority';
import { AnimatedOutletPreset } from '@/components/router/animated-outlet';
import { useLeafRouteLayout } from '@/components/router/route-layout';
import * as m from '@/paraglide/messages';
import ProfilesDndProvider from './_modules/profiles-dnd-provider';
import ProfilesLayoutProvider from './_modules/profiles-layout-provider';
import ProfilesNavigate from './_modules/profiles-navigate';
import { subscriptionUrlSchema } from './_modules/subscription-url-schema';

/**
 * URL search 参数类型定义
 * 支持从 URL 传递订阅链接参数（用于 AddProfileDialog 预填）
 */
type ProfilePageSearch = {
  subscribeName?: string;
  subscribeUrl?: string;
  subscribeDesc?: string;
};

/**
 * 验证并转换可选的字符串参数
 */
const asOptionalString = (value: unknown) => {
  return typeof value === 'string' && value ? value : undefined;
};

/**
 * 验证并转换 URL 参数（必须是合法的 URL）
 */
const asValidUrl = (value: unknown) => {
  if (typeof value !== 'string' || !value) {
    return undefined;
  }

  return subscriptionUrlSchema.safeParse(value).success ? value : undefined;
};

export const Route = createFileRoute('/(main)/main/profiles')({
  // 验证 search 参数：支持 subscribeUrl / subscribeName / subscribeDesc
  validateSearch: (search): ProfilePageSearch => {
    const subscribeUrl = asValidUrl(search.subscribeUrl);

    return {
      subscribeUrl,
      subscribeName: asOptionalString(search.subscribeName),
      subscribeDesc: asOptionalString(search.subscribeDesc),
    };
  },
  component: RouteComponent,
  staticData: { crumb: { title: () => m.navbar_label_profiles(), hub: true } },
});

const profilesContentVariants = cva('mx-auto flex w-full flex-col', {
  variants: {
    layout: {
      scroll: 'container max-w-7xl min-h-full',
      fill: 'h-full min-h-0',
    },
  },
});
const profilesOutletVariants = cva('flex flex-1 flex-col', {
  variants: { layout: { scroll: '', fill: 'min-h-0' } },
});

function RouteComponent() {
  const layout = useLeafRouteLayout() ?? 'scroll';
  return (
    <ProfilesLayoutProvider>
      <ProfilesDndProvider>
        <Sidebar data-slot="profiles-container">
          <SidebarContent
            className="bg-surface-variant/50 min-w-72 dark:bg-transparent [&>div>div]:block!"
            data-slot="profiles-sidebar-scroll-area"
          >
            <ProfilesNavigate />
          </SidebarContent>
          <AppContentScrollArea
            className={cn(
              'group/profiles-content flex-[2.5_1_0%]',
              'overflow-clip',
              'data-[layout=fill]:[&>[data-slot=scroll-area-viewport]]:overflow-clip!',
              'data-[layout=fill]:[&>[data-slot=scroll-area-viewport]>div]:h-full!',
              'data-[layout=fill]:dark:bg-mixed-background',
            )}
            data-layout={layout}
            data-slot="profiles-content-scroll-area"
          >
            <div
              className={profilesContentVariants({ layout })}
              data-slot="profiles-content"
            >
              <AnimatedOutletPreset
                className={profilesOutletVariants({ layout })}
              />
            </div>
          </AppContentScrollArea>
        </Sidebar>
      </ProfilesDndProvider>
    </ProfilesLayoutProvider>
  );
}
