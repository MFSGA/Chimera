import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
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
      </div>
    </>
  );
}
