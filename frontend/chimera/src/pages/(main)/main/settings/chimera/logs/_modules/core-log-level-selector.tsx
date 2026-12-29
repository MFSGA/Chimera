import { useClashConfig, type LogLevel } from '@chimera/interface';
import {
  Item,
  ItemContent,
  ItemTitle,
  ItemTrailing,
} from '@chimera/ui/item-group';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@chimera/ui/select';
import { useCallback, useMemo } from 'react';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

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
  const handleLogLevelChange = useCallback(
    async (value: string) => {
      if (disabled) return;
      try {
        await upsert.mutateAsync({
          'log-level': value as LogLevel,
        });
      } catch (error) {
        await message(formatError(error), { kind: 'error' });
      }
    },
    [disabled, upsert],
  );

  return (
    <Item data-slot="core-log-level-selector">
      <ItemContent>
        <ItemTitle>{m.settings_clash_settings_log_level_label()}</ItemTitle>
      </ItemContent>

      <ItemTrailing>
        <Select
          variant="chip"
          disabled={disabled}
          value={value}
          onValueChange={(level) => handleLogLevelChange(level)}
        >
          <SelectTrigger
            aria-label={m.settings_clash_settings_log_level_label()}
          >
            <SelectValue />
          </SelectTrigger>

          <SelectContent>
            {Object.entries(LOG_LEVEL_OPTIONS).map(([key, message]) => (
              <SelectItem key={key} value={key}>
                {message}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </ItemTrailing>
    </Item>
  );
}
