import { createFileRoute, Outlet, useMatchRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import { SettingsGroup, SettingsLabel } from '../_modules/settings-card';
import BreakWhenModeChangeSwitch from './_modules/break-when-mode-change-switch';
import BreakWhenProfileChangeSwitch from './_modules/break-when-profile-change-switch';
import BreakWhenProxyChangeSwitch from './_modules/break-when-proxy-change-switch';
import EnableBuiltinEnhancedSwitch from './_modules/enable-builtin-enhanced-switch';
import LightenAnimationEffectsSwitch from './_modules/lighten-animation-effects-switch';
import LocalIpProbeSwitch from './_modules/local-ip-probe-switch';
import IpLookupProviderList from './_modules/public-ip/ip-lookup-provider-list';
import StunServerList from './_modules/public-ip/stun-server-list';
import LogLevelSelector from './logs/_modules/app-log-level-selector';
import LogFileConfig from './logs/_modules/log-file-config';
import TrafficRetentionSelector from './logs/_modules/traffic-retention-selector';
import HotkeyManager from './shortcuts/_modules/hotket-manager';
import TrayProxiesSelector from './tray/_modules/tray-proxies-selector';
import WindowCloseBehaviorCards from './tray/_modules/window-close-behavior';

export const Route = createFileRoute('/(main)/main/settings/chimera')({
  component: RouteComponent,
  staticData: { crumb: { title: () => m.settings_label_chimera() } },
});

const LogSettings = () => {
  return (
    <div data-slot="app-settings-container">
      <SettingsLabel>{m.settings_chimera_logs()}</SettingsLabel>

      <SettingsGroup>
        <LogLevelSelector />

        <LogFileConfig />
      </SettingsGroup>
    </div>
  );
};

const TrafficSettings = () => {
  return (
    <div data-slot="app-settings-container">
      <SettingsLabel>{m.settings_chimera_traffic_label()}</SettingsLabel>

      <SettingsGroup>
        <TrafficRetentionSelector />
      </SettingsGroup>
    </div>
  );
};

const PublicIpSettings = () => (
  <div
    className="space-y-4"
    data-slot="public-ip-settings"
    id="public-ip-settings"
  >
    <SettingsLabel>{m.settings_label_public_ip()}</SettingsLabel>
    <SettingsGroup>
      <LocalIpProbeSwitch />
    </SettingsGroup>
    <StunServerList />
    <IpLookupProviderList />
  </div>
);

const EnhanceSettings = () => {
  return (
    <div data-slot="app-settings-container">
      <SettingsLabel>{m.settings_chimera_enhance_label()}</SettingsLabel>

      <SettingsGroup>
        <BreakWhenProxyChangeSwitch />

        <BreakWhenProfileChangeSwitch />

        <BreakWhenModeChangeSwitch />

        <EnableBuiltinEnhancedSwitch />
      </SettingsGroup>
    </div>
  );
};

const TraySettings = () => {
  return (
    <div data-slot="app-settings-container">
      <SettingsLabel>{m.settings_chimera_tray()}</SettingsLabel>

      <SettingsGroup>
        <TrayProxiesSelector />
      </SettingsGroup>
    </div>
  );
};

const UserInterfaceSettings = () => {
  return (
    <div data-slot="app-settings-container">
      <SettingsLabel>{m.settings_label_user_interface()}</SettingsLabel>

      <SettingsGroup>
        <LightenAnimationEffectsSwitch />
      </SettingsGroup>

      <SettingsLabel>{m.settings_chimera_window_close()}</SettingsLabel>
      <SettingsGroup>
        <WindowCloseBehaviorCards />
      </SettingsGroup>
    </div>
  );
};

const HotkeySettings = () => {
  return (
    <div data-slot="app-settings-container">
      <SettingsLabel>{m.settings_chimera_keyboard_shortcuts()}</SettingsLabel>

      <SettingsGroup>
        <HotkeyManager />
      </SettingsGroup>
    </div>
  );
};

function RouteComponent() {
  const matchRoute = useMatchRoute();

  // The prior all-in-one route stays available to existing UI and E2E links.
  if (!matchRoute({ to: '/main/settings/chimera', fuzzy: false })) {
    return <Outlet />;
  }

  return (
    <>
      <PageTitle legacySlot="settings-title" />

      <div className="space-y-4 px-4 pb-4">
        <LogSettings />

        <TrafficSettings />

        <PublicIpSettings />

        <EnhanceSettings />

        <TraySettings />

        <HotkeySettings />

        <UserInterfaceSettings />
      </div>
    </>
  );
}
