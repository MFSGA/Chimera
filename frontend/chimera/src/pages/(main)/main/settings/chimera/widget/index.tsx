import {
  useSetting,
  type NetworkStatisticWidgetLogo,
} from '@chimera/interface';
import { createFileRoute } from '@tanstack/react-router';
import { useRef, useState } from 'react';
import { ProviderCapabilities } from '@/components/auth/provider-capabilities';
import { ReadOnlyScope } from '@/components/auth/read-only-scope';
import { PageTitle } from '@/components/page-title';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import { SettingsGroup, SettingsLabel } from '../../_modules/settings-card';
import NetworkStatisticWidgetIconConfig from './_modules/network-statistic-widget-icon-config';
import NetworkStatisticWidgetLogoFollowStateSwitch from './_modules/network-statistic-widget-logo-follow-state-switch';
import NetworkStatisticWidgetLogoSourceSelector from './_modules/network-statistic-widget-logo-source-selector';
import NetworkStatisticWidgetSelector from './_modules/network-statistic-widget-selector';

export const Route = createFileRoute('/(main)/main/settings/chimera/widget/')({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_label_widget(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
});

function RouteComponent() {
  const { value: widget } = useSetting('network_statistic_widget');
  const logoSetting = useSetting('network_statistic_widget_logo');
  const logo = logoSetting.value;
  const pending = useRef(false);
  const [saving, setSaving] = useState(false);
  const disabled = !logo || saving || logoSetting.isPending;
  const saveLogo = async (patch: Partial<NetworkStatisticWidgetLogo>) => {
    if (!logo || disabled || pending.current) return;
    pending.current = true;
    setSaving(true);
    try {
      await logoSetting.upsert({ ...logo, ...patch });
      await logoSetting.refetch();
    } catch (error) {
      await message(formatError(error), { kind: 'error' });
    } finally {
      pending.current = false;
      setSaving(false);
    }
  };

  // The logo settings only matter while a widget shows.
  const enabled = widget?.kind === 'enabled';

  return (
    <>
      <PageTitle legacySlot="settings-title" />

      <div className="space-y-4 px-4 pb-4">
        <div data-slot="widget-settings-container">
          <SettingsLabel>
            {m.settings_chimera_network_statistic_widget_label()}
          </SettingsLabel>

          <SettingsGroup>
            <NetworkStatisticWidgetSelector />

            {enabled && (
              <NetworkStatisticWidgetLogoFollowStateSwitch
                logo={logo}
                disabled={disabled}
                onChange={(follow_state) => saveLogo({ follow_state })}
              />
            )}

            {enabled && (
              <NetworkStatisticWidgetLogoSourceSelector
                logo={logo}
                disabled={disabled}
                onChange={(source) => saveLogo({ source })}
              />
            )}
          </SettingsGroup>

          {enabled && logo?.source === 'widget' && (
            <ProviderCapabilities>
              <ReadOnlyScope permissions={['system:write']}>
                <NetworkStatisticWidgetIconConfig />
              </ReadOnlyScope>
            </ProviderCapabilities>
          )}
        </div>
      </div>
    </>
  );
}
