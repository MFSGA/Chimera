import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import { SettingsLinkRow } from '../_modules/settings-link-row';
import ChimeraVersion from './_modules/chimera-version';
import HelpLinks from './_modules/help-links';

export const Route = createFileRoute('/(main)/main/settings/about/')({
  component: RouteComponent,
});

function RouteComponent() {
  return (
    <>
      <PageTitle legacySlot="settings-title" />

      <div className="space-y-4 px-4 pb-4">
        <ChimeraVersion />

        <HelpLinks />
        <SettingsLinkRow
          to="/main/settings/about/credits"
          title={m.settings_about_credits_title()}
          description={m.settings_about_credits_description()}
          data-slot="about-credits-entry"
        />
      </div>
    </>
  );
}
