import { useSetting, type LoggingLevel_Serialize } from '@chimera/interface';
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
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

export default function AppLogLevelSelector() {
  const { value, upsert, isPending } = useSetting('app_log_level');

  const disabled = value == null || isPending;
  const handleChange = useLockFn(async (mode: LoggingLevel_Serialize) => {
    if (disabled || value === mode) return;
    try {
      await upsert(mode);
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
    <Item data-slot="app-log-level-selector">
      <ItemContent>
        <ItemTitle>{m.settings_chimera_app_log_level_label()}</ItemTitle>
      </ItemContent>

      <ItemTrailing>
        <Select
          variant="chip"
          disabled={disabled}
          value={value}
          onValueChange={(level) =>
            handleChange(level as LoggingLevel_Serialize)
          }
        >
          <SelectTrigger aria-label={m.settings_chimera_app_log_level_label()}>
            <SelectValue />
          </SelectTrigger>

          <SelectContent>
            {Object.entries(messages).map(([key, message]) => (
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
