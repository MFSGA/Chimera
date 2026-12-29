import { createFileRoute } from '@tanstack/react-router';
import { AnimatedOutletPreset } from '@/components/router/animated-outlet';
import { m } from '@/paraglide/messages';

export const Route = createFileRoute('/(main)/main/settings/chimera/tray')({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_label_tray(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
});

function RouteComponent() {
  return <AnimatedOutletPreset className="flex flex-1 flex-col" />;
}
