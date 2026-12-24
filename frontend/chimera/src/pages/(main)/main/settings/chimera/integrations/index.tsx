import { isTauri } from '@chimera/interface';
import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import AgentSection from './_modules/agent-section';
import CliSection from './_modules/cli-section';
import HttpSection from './_modules/http-section';
import ManualSkillSection from './_modules/manual-skill-section';

export const Route = createFileRoute(
  '/(main)/main/settings/chimera/integrations/',
)({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_label_integrations(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
});

function RouteComponent() {
  return (
    <>
      <PageTitle legacySlot="settings-title" />
      <div className="space-y-4 px-4 pb-4" data-slot="integrations-page">
        {/* Native commands run only in the desktop shell. The browser has its own gated settings entry. */}
        {isTauri() ? (
          <>
            <CliSection />
            <AgentSection />
            <HttpSection />
          </>
        ) : (
          <ManualSkillSection />
        )}
      </div>
    </>
  );
}
