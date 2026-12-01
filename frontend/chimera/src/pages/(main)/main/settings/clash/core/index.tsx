import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import ManagedGuardFieldSelector from '../_modules/managed-guard-field-selector';
import { SettingsGroup, SettingsLabel } from '../../_modules/settings-card';
import BreakWhenModeChangeSwitch from '../../chimera/_modules/break-when-mode-change-switch';
import BreakWhenProfileChangeSwitch from '../../chimera/_modules/break-when-profile-change-switch';
import BreakWhenProxyChangeSelector from './_modules/break-when-proxy-change-selector';
import LatencyTestConfig from './_modules/latency-test-config';

export const Route = createFileRoute('/(main)/main/settings/clash/core/')({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_label_core_settings(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
});

const CoreBehaviorSettings = () => (
  <div data-slot="core-behavior-settings-container">
    <SettingsLabel>{m.settings_clash_core_behavior_label()}</SettingsLabel>
    <SettingsGroup>
      <ManagedGuardFieldSelector field="unified-delay" />
      <ManagedGuardFieldSelector field="tcp-concurrent" />
    </SettingsGroup>
  </div>
);

const LatencyTestSettings = () => (
  <div data-slot="latency-test-settings-container">
    <SettingsLabel>{m.settings_clash_latency_test_label()}</SettingsLabel>
    <SettingsGroup>
      <LatencyTestConfig />
    </SettingsGroup>
  </div>
);

const ConnectionSettings = () => (
  <div data-slot="connection-settings-container">
    <SettingsLabel>{m.settings_clash_core_connections_label()}</SettingsLabel>
    <SettingsGroup>
      <BreakWhenProxyChangeSelector />
      <BreakWhenProfileChangeSwitch />
      <BreakWhenModeChangeSwitch />
    </SettingsGroup>
  </div>
);

function RouteComponent() {
  return (
    <>
      <PageTitle legacySlot="settings-title" />
      <div className="space-y-4 px-4 pb-4">
        <CoreBehaviorSettings />
        <LatencyTestSettings />
        <ConnectionSettings />
      </div>
    </>
  );
}
