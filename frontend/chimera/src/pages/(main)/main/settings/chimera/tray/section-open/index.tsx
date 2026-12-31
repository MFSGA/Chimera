import { isTauri } from '@chimera/interface';
import { createFileRoute } from '@tanstack/react-router';
import { ReadOnlyScope } from '@/components/auth/read-only-scope';
import { PageTitle } from '@/components/page-title';
import { m } from '@/paraglide/messages';
import SectionOpenBehaviorItems from '../_modules/section-open-behavior';
import { SettingsGroup } from '../../../../_modules/settings-card';

export const Route = createFileRoute(
  '/(main)/main/settings/chimera/tray/section-open/',
)({
  component: RouteComponent,
  staticData: { crumb: { title: () => m.section_open_title() } },
});

function RouteComponent() {
  return (
    <>
      <PageTitle />

      {isTauri() && (
        <ReadOnlyScope permissions={['settings:write']}>
          <div
            data-slot="section-open-settings-container"
            className="space-y-4 px-4 pb-4"
          >
            <p className="text-on-surface-variant px-4 text-sm">
              {m.section_open_description()}
            </p>

            <SettingsGroup>
              <SectionOpenBehaviorItems />
            </SettingsGroup>
          </div>
        </ReadOnlyScope>
      )}
    </>
  );
}
