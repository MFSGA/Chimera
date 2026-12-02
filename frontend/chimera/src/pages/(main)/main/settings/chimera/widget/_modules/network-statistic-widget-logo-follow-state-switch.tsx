import type { NetworkStatisticWidgetLogo } from '@chimera/interface';
import { Switch } from '@chimera/ui/switch';
import { m } from '@/paraglide/messages';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
  SettingsCard,
  SettingsCardContent,
} from '../../../_modules/settings-card';

export default function NetworkStatisticWidgetLogoFollowStateSwitch({
  logo,
  disabled,
  onChange,
}: {
  logo: NetworkStatisticWidgetLogo | undefined;
  disabled: boolean;
  onChange: (value: boolean) => Promise<void>;
}) {
  return (
    <SettingsCard data-slot="network-statistic-widget-logo-follow-state-switch">
      <SettingsCardContent>
        <ItemContainer>
          <ItemLabel>
            <ItemLabelText>
              {m.settings_chimera_network_statistic_widget_logo_follow_state_label()}
            </ItemLabelText>

            <ItemLabelDescription>
              {m.settings_chimera_network_statistic_widget_logo_follow_state_description()}
            </ItemLabelDescription>
          </ItemLabel>

          <Switch
            aria-label={m.settings_chimera_network_statistic_widget_logo_follow_state_label()}
            checked={Boolean(logo?.follow_state)}
            disabled={disabled}
            onCheckedChange={onChange}
            loading={disabled && !!logo}
          />
        </ItemContainer>
      </SettingsCardContent>
    </SettingsCard>
  );
}
