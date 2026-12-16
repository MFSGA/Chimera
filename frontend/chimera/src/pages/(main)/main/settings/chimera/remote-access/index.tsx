import { isTauri } from '@chimera/interface';
import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import AccessTokens from './_modules/access-tokens';
import BrowserSessions from './_modules/browser-sessions';
import CommandLineTool from './_modules/command-line-tool';
import ServerSettings from './_modules/server-settings';

export const Route = createFileRoute(
  '/(main)/main/settings/chimera/remote-access/',
)({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_label_remote_access(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
});

function RouteComponent() {
  return (
    <>
      <PageTitle legacySlot="settings-title" />

      {isTauri() ? (
        <div className="space-y-4 px-4 pb-4">
          <ServerSettings />

          <AccessTokens />

          <BrowserSessions />

          <CommandLineTool />
        </div>
      ) : (
        <p className="text-on-surface-variant px-4 text-sm" role="status">
          {m.settings_remote_access_desktop_only()}
        </p>
      )}
    </>
  );
}
