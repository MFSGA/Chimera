import { createFileRoute, redirect } from '@tanstack/react-router';
import z from 'zod';
import { AnimatedOutletPreset } from '@/components/router/animated-outlet';
import * as m from '@/paraglide/messages';

export enum Action {
  NEED_UPDATE = 'need-update',
}

export const Route = createFileRoute('/(main)/main/settings/about')({
  component: RouteComponent,
  beforeLoad: ({ search }) => {
    if (search.action === Action.NEED_UPDATE) {
      throw redirect({ to: '/main/settings/chimera/updates', replace: true });
    }
  },
  staticData: { crumb: { title: () => m.settings_label_about() } },
  validateSearch: z.object({
    action: z.enum(Action).optional().nullable(),
  }),
});

function RouteComponent() {
  return <AnimatedOutletPreset className="flex min-h-0 flex-1 flex-col" />;
}
