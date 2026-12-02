import { useSetting, type LoggingLevel_Serialize } from '@chimera/interface';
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

export default function AppLogLevelSelector() {
  const { value, upsert, isPending, refetch } = useSetting('app_log_level');

  const disabled = value == null || isPending;
  const handleChange = useLockFn(async (mode: LoggingLevel_Serialize) => {
    if (disabled || value === mode) return;
    try {
      await upsert(mode);
      await refetch();
    } catch (error) {
      await message(formatError(error), { kind: 'error' });
    }
  });

  const messages = {
    trace: 'Trace',
    debug: 'Debug',
    info: 'Info',
    warn: 'Warn',
    error: 'Error',
    silent: 'Silent',
  } satisfies Record<LoggingLevel_Serialize, string>;

  return (
    <SettingsCard data-slot="log-level-selector">
      <DropdownMenu align="end">
        <DropdownMenuTrigger asChild>
          <SettingsCardContent data-slot="log-level-selector-trigger" asChild>
            <Button
              disabled={disabled}
              className="text-on-surface! h-auto w-full rounded-none px-5 text-left text-base"
            >
              <ItemContainer>
                <ItemLabel>
                  <ItemLabelText>
                    {m.settings_chimera_app_log_level_label()}
                  </ItemLabelText>

                  <ItemLabelDescription>
                    {value ? messages[value] : null}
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
              onSelect={() => void handleChange(key as LoggingLevel_Serialize)}
            >
              {label}
            </DropdownMenuCheckboxItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </SettingsCard>
  );
}
