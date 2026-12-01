import { createFileRoute } from '@tanstack/react-router';
import { AnimatedOutletPreset } from '@/components/router/animated-outlet';
import * as m from '@/paraglide/messages';

export const Route = createFileRoute('/(main)/main/settings/chimera/interface')(
  {
    component: () => (
      <AnimatedOutletPreset className="flex min-h-0 flex-1 flex-col" />
    ),
    staticData: {
      crumb: {
        title: () => m.settings_user_interface_title(),
        parent: () => ({ to: '/main/settings' }),
      },
    },
  },
);
