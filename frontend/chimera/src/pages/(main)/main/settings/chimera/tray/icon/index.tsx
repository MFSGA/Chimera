import { createFileRoute } from '@tanstack/react-router';
import { ProviderCapabilities } from '@/components/auth/provider-capabilities';
import { ReadOnlyScope } from '@/components/auth/read-only-scope';
import { PageTitle } from '@/components/page-title';
import { m } from '@/paraglide/messages';
import TrayIconConfig from '../../_modules/tray-icon-config';
import { TrayIconPreview } from './_modules/tray-icon-preview';

export const Route = createFileRoute(
  '/(main)/main/settings/chimera/tray/icon/',
)({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_chimera_tray_icon(),
      parent: () => ({ to: '/main/settings/chimera/tray' }),
    },
  },
});

function RouteComponent() {
  return (
    <>
      <PageTitle legacySlot="settings-title" />

      <ProviderCapabilities>
        <ReadOnlyScope permissions={['settings:write', 'system:write']}>
          <div
            data-slot="tray-icon-settings-container"
            className="flex flex-col gap-4 px-4 pb-4"
          >
            <TrayIconConfig preview={<TrayIconPreview />} />
          </div>
        </ReadOnlyScope>
      </ProviderCapabilities>
    </>
  );
}
