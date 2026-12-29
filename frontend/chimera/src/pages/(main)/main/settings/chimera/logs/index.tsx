import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import { m } from '@/paraglide/messages';
import { SettingsGroup, SettingsLabel } from '../../_modules/settings-card';
import AppLogLevelSelector from './_modules/app-log-level-selector';
import CoreLogLevelSelector from './_modules/core-log-level-selector';
import CoreLogStorageConfig from './_modules/core-log-storage-config';
import LogFileConfig from './_modules/log-file-config';
import TrafficRetentionSelector from './_modules/traffic-retention-selector';

export const Route = createFileRoute('/(main)/main/settings/chimera/logs/')({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_label_logs(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
});

const AppLogSettings = () => {
  return (
    <div data-slot="app-log-settings-container">
      <SettingsLabel>{m.settings_logs_app_label()}</SettingsLabel>

      <SettingsGroup>
        <AppLogLevelSelector />

        <LogFileConfig />
      </SettingsGroup>
    </div>
  );
};

const CoreLogSettings = () => {
  return (
    <div data-slot="core-log-settings-container">
      <SettingsLabel>{m.settings_logs_core_label()}</SettingsLabel>

      <SettingsGroup>
        <CoreLogLevelSelector />

        <CoreLogStorageConfig />
      </SettingsGroup>
    </div>
  );
};

const TrafficSettings = () => {
  return (
    <div data-slot="traffic-settings-container">
      <SettingsLabel>{m.settings_chimera_traffic_label()}</SettingsLabel>

      <SettingsGroup>
        <TrafficRetentionSelector />
      </SettingsGroup>
    </div>
  );
};

function RouteComponent() {
  return (
    <>
      <PageTitle legacySlot="settings-title" />

      <div className="space-y-4 px-4 pb-4">
        <AppLogSettings />

        <CoreLogSettings />

        <TrafficSettings />
      </div>
    </>
  );
}
