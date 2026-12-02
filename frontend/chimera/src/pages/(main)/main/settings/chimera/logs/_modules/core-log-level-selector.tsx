import { useClashConfig } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@chimera/ui/dropdown-menu';
import ArrowForwardIosRounded from '~icons/material-symbols/arrow-forward-ios-rounded';
import { useMemo } from 'react';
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

const LOG_LEVEL_OPTIONS = {
  debug: 'Debug',
  info: 'Info',
  warning: 'Warn',
  error: 'Error',
  silent: 'Silent',
} as const;

export default function CoreLogLevelSelector() {
  const { query, upsert } = useClashConfig();

  const value = useMemo(
    () => query.data?.['log-level'] as keyof typeof LOG_LEVEL_OPTIONS,
    [query.data],
  );

  const disabled = !value || upsert.isPending || query.isError;
  const handleLogLevelChange = useLockFn(async (level: string) => {
    if (disabled || value === level) return;
    try {
      await upsert.mutateAsync({ 'log-level': level });
      await query.refetch();
    } catch (error) {
      await message(formatError(error), { kind: 'error' });
    }
  });

  return (
    <SettingsCard data-slot="log-level-selector-card">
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
                    {m.settings_clash_settings_log_level_label()}
                  </ItemLabelText>

                  <ItemLabelDescription>
                    {value ? LOG_LEVEL_OPTIONS[value] : null}
                  </ItemLabelDescription>
                </ItemLabel>

                <ArrowForwardIosRounded />
              </ItemContainer>
            </Button>
          </SettingsCardContent>
        </DropdownMenuTrigger>

        <DropdownMenuContent sideOffset={-16} alignOffset={16}>
          {Object.entries(LOG_LEVEL_OPTIONS).map(([key, label]) => (
            <DropdownMenuCheckboxItem
              disabled={disabled}
              checked={value === key}
              key={key}
              onSelect={() => void handleLogLevelChange(key)}
            >
              {label}
            </DropdownMenuCheckboxItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </SettingsCard>
  );
}
