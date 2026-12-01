import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import CustomCssItems from './_modules/custom-css-items';

export const Route = createFileRoute(
  '/(main)/main/settings/chimera/interface/custom-css/',
)({
  component: () => (
    <>
      <PageTitle legacySlot="settings-title" />
      <div className="space-y-4 px-4 pb-4">
        <CustomCssItems />
      </div>
    </>
  ),
  staticData: {
    crumb: {
      title: () => m.settings_user_interface_custom_css_group(),
      parent: () => ({ to: '/main/settings/chimera/interface' }),
    },
  },
});
