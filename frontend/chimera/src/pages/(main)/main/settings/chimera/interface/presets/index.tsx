import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import CustomCssPresets from './_modules/custom-css-presets';

export const Route = createFileRoute(
  '/(main)/main/settings/chimera/interface/presets/',
)({
  component: () => (
    <>
      <PageTitle legacySlot="settings-title" />
      <div className="space-y-4 px-4 pb-4">
        <CustomCssPresets />
      </div>
    </>
  ),
  staticData: {
    crumb: {
      title: () => m.settings_user_interface_custom_css_presets_group(),
      parent: () => ({ to: '/main/settings/chimera/interface' }),
    },
  },
});
