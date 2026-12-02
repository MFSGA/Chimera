import { useSetting, type TrafficRetention } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@chimera/ui/dropdown-menu';
import ArrowForwardIosRounded from '~icons/material-symbols/arrow-forward-ios-rounded';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
  SettingsCard,
  SettingsCardContent,
} from '../../../_modules/settings-card';

export default function TrafficRetentionSelector() {
  const { value, upsert, isPending, refetch } = useSetting('traffic_retention');

  const disabled = value == null || isPending;
  const handleChange = useLockFn(async (retention: TrafficRetention) => {
    if (disabled || value === retention) return;
    try {
      await upsert(retention);
      await refetch();
    } catch (error) {
      await message(formatError(error), { kind: 'error' });
    }
  });

  const messages = {
    '1d': m.settings_chimera_traffic_retention_1d(),
    '7d': m.settings_chimera_traffic_retention_7d(),
    '30d': m.settings_chimera_traffic_retention_30d(),
    '90d': m.settings_chimera_traffic_retention_90d(),
    forever: m.settings_chimera_traffic_retention_forever(),
  } satisfies Record<TrafficRetention, string>;

  return (
    <SettingsCard data-slot="traffic-retention-selector">
      <DropdownMenu align="end">
        <DropdownMenuTrigger asChild>
          <SettingsCardContent
            data-slot="traffic-retention-selector-trigger"
            asChild
          >
            <Button
              disabled={disabled}
              className="text-on-surface! h-auto w-full rounded-none px-5 text-left text-base"
            >
              <ItemContainer>
                <ItemLabel>
                  <ItemLabelText>
                    {m.settings_chimera_traffic_retention_label()}
                  </ItemLabelText>

                  <ItemLabelDescription>
                    {value ? `${messages[value]} · ` : null}
                    {m.settings_chimera_traffic_retention_hint()}
                  </ItemLabelDescription>
                </ItemLabel>

                <ArrowForwardIosRounded />
              </ItemContainer>
            </Button>
          </SettingsCardContent>
        </DropdownMenuTrigger>

        <DropdownMenuContent sideOffset={-16} alignOffset={16}>
          {Object.entries(messages).map(([key, label]) => (
            <DropdownMenuCheckboxItem
              disabled={disabled}
              checked={value === key}
              key={key}
              onSelect={() => void handleChange(key as TrafficRetention)}
            >
              {label}
            </DropdownMenuCheckboxItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </SettingsCard>
  );
}
