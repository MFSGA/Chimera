import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import { SettingsGroup, SettingsLabel } from '../../_modules/settings-card';
import CoreSecretConfig from '../../web-ui/_modules/core-secret-config';
import ExternalControllerConfig from '../../web-ui/_modules/external-controller-config';
import PortStrategySelector from '../../web-ui/_modules/port-strategy-selector';
import WebUI from '../../web-ui/_modules/web-ui';
import ControlChannelSettings from './_modules/control-channel-settings';

export const Route = createFileRoute('/(main)/main/settings/clash/control/')({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_label_control(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
});

const ExternalController = () => (
  <div data-slot="external-controller-settings-container">
    <SettingsLabel>
      {m.settings_clash_external_controller_label()}
    </SettingsLabel>
    <SettingsGroup>
      <ExternalControllerConfig />
      <PortStrategySelector />
      <CoreSecretConfig />
    </SettingsGroup>
  </div>
);

function RouteComponent() {
  return (
    <>
      <PageTitle legacySlot="settings-title" />
      <div className="space-y-4 px-4 pb-4">
        <ControlChannelSettings />
        <ExternalController />
        <div data-slot="web-ui-settings-container">
          <SettingsLabel>{m.settings_web_ui_title()}</SettingsLabel>
          <WebUI />
        </div>
      </div>
    </>
  );
}
