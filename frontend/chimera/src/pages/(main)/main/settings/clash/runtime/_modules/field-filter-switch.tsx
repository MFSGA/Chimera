import { useClashSetting } from '@chimera/interface';
import { Switch } from '@chimera/ui/switch';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelText,
} from '../../../_modules/settings-card';

export default function FieldFilterButton() {
  const { value, upsert, isPending } = useClashSetting('enable_clash_fields');

  const handleFieldFilter = useLockFn(async (input: boolean) => {
    try {
      await upsert(input);
    } catch (error) {
      message(
        `Activation Field Filter failed!\n Error: ${formatError(error)}`,
        {
          title: 'Error',
          kind: 'error',
          error,
        },
      );
    }
  });

  return (
    <ItemContainer data-slot="field-filter-switch-container">
      <ItemLabel>
        <ItemLabelText>
          {m.settings_clash_settings_field_filter_label()}
        </ItemLabelText>
      </ItemLabel>

      <Switch
        disabled={value === undefined || isPending}
        checked={Boolean(value)}
        onCheckedChange={handleFieldFilter}
        loading={isPending}
      />
    </ItemContainer>
  );
}
