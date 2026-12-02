import { createFileRoute, Outlet, useMatchRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import * as m from '@/paraglide/messages';
import {
  SettingsCard,
  SettingsCardContent,
  SettingsGroup,
  SettingsLabel,
} from '../_modules/settings-card';
import LogLevelSelector from '../chimera/logs/_modules/core-log-level-selector';
import AllowLanSwitch from './_modules/allow-lan-switch';
import CoreManagerCard from './_modules/core-manager-card';
import IPv6Switch from './_modules/ipv6-switch';
import ManagedGuardFieldSelector from './_modules/managed-guard-field-selector';
import MipsCongestionControllerSelector from './_modules/mips-congestion-controller-selector';
import MixedPortConfig from './_modules/mixed-port-config';
import RandomPortSwitch from './_modules/random-port-switch';
import TransparentProxyConfigSettings from './_modules/transparent-proxy-config';
import TunStackSelector from './_modules/tun-stack-selector';
import ExpandIncludeAllSwitch from './runtime/_modules/expand-include-all-switch';
import FieldFilterCard from './runtime/_modules/field-filter-card';
import FieldFilterSwitch from './runtime/_modules/field-filter-switch';

export const Route = createFileRoute('/(main)/main/settings/clash')({
  component: RouteComponent,
  staticData: { crumb: { title: () => m.settings_clash_settings_title() } },
});

const PatchSettings = () => {
  return (
    <div data-slot="patch-settings-container">
      <SettingsLabel>{m.settings_clash_settings_title()}</SettingsLabel>

      <SettingsGroup>
        <SettingsCard>
          <SettingsCardContent>
            <AllowLanSwitch />
          </SettingsCardContent>
        </SettingsCard>

        <SettingsCard>
          <SettingsCardContent>
            <IPv6Switch />
          </SettingsCardContent>
        </SettingsCard>

        <TunStackSelector />
        <MipsCongestionControllerSelector />

        <LogLevelSelector />
      </SettingsGroup>
    </div>
  );
};

const CoreBehaviorSettings = () => {
  return (
    <div data-slot="core-behavior-settings-container">
      <SettingsLabel>{m.settings_clash_core_behavior_label()}</SettingsLabel>

      <SettingsGroup>
        <ManagedGuardFieldSelector field="unified-delay" />
        <ManagedGuardFieldSelector field="tcp-concurrent" />
      </SettingsGroup>
    </div>
  );
};

const PortSettings = () => {
  return (
    <div data-slot="port-settings-container">
      <SettingsLabel>{m.settings_clash_settings_port_label()}</SettingsLabel>

      <SettingsGroup>
        <MixedPortConfig />

        <SettingsCard>
          <SettingsCardContent>
            <RandomPortSwitch />
          </SettingsCardContent>
        </SettingsCard>
      </SettingsGroup>
    </div>
  );
};

const CoreManagerSettings = () => {
  return (
    <div data-slot="core-manager-settings-container">
      <SettingsLabel>
        {m.settings_clash_core_manager_card_title()}
      </SettingsLabel>

      <SettingsGroup>
        <CoreManagerCard />
      </SettingsGroup>
    </div>
  );
};

const FieldFilterSettings = () => {
  return (
    <div data-slot="field-filter-settings-container">
      <SettingsLabel>
        {m.settings_clash_settings_field_filter_label()}
      </SettingsLabel>

      <div className="space-y-2">
        <SettingsCard>
          <SettingsCardContent>
            <FieldFilterSwitch />
          </SettingsCardContent>
        </SettingsCard>

        <FieldFilterCard />
      </div>
    </div>
  );
};

const RuntimeProcessingSettings = () => (
  <div data-slot="runtime-processing-settings-container">
    <SettingsLabel>{m.settings_clash_runtime_processing_label()}</SettingsLabel>
    <SettingsGroup>
      <ExpandIncludeAllSwitch />
    </SettingsGroup>
  </div>
);

function RouteComponent() {
  const matchRoute = useMatchRoute();

  // Keep the original all-in-one page for existing desktop/legacy navigation.
  // New ref-style settings subroutes render through the same parent route.
  if (!matchRoute({ to: '/main/settings/clash', fuzzy: false })) {
    return <Outlet />;
  }

  return (
    <>
      <PageTitle legacySlot="settings-title" />

      <div className="space-y-4 px-4 pb-4">
        <PatchSettings />

        <CoreBehaviorSettings />

        <PortSettings />

        <TransparentProxyConfigSettings />

        <CoreManagerSettings />

        <FieldFilterSettings />

        <RuntimeProcessingSettings />
      </div>
    </>
  );
}
