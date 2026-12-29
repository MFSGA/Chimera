import { useSetting, type TrafficRetention } from '@chimera/interface';
import {
  Item,
  ItemContent,
  ItemDescription,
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

export default function TrafficRetentionSelector() {
  const { value, upsert, isPending } = useSetting('traffic_retention');

  const disabled = value == null || isPending;
  const handleChange = useLockFn(async (retention: TrafficRetention) => {
    if (disabled || value === retention) return;
    try {
      await upsert(retention);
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
    <Item data-slot="traffic-retention-selector">
      <ItemContent>
        <ItemTitle>{m.settings_chimera_traffic_retention_label()}</ItemTitle>
        <ItemDescription>
          {m.settings_chimera_traffic_retention_hint()}
        </ItemDescription>
      </ItemContent>

      <ItemTrailing>
        <Select
          variant="chip"
          disabled={disabled}
          value={value}
          onValueChange={(retention) =>
            handleChange(retention as TrafficRetention)
          }
        >
          <SelectTrigger
            aria-label={m.settings_chimera_traffic_retention_label()}
          >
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
