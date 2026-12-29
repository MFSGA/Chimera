import { useSetting } from '@chimera/interface';
import { Switch } from '@chimera/ui/switch';
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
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

export default function TrayTextSwitch() {
  const { value, upsert, isPending } = useSetting('enable_tray_text');

  const handleChange = useLockFn(async (enabled: boolean) => {
    try {
      await upsert(enabled);
    } catch (error) {
      await message(formatError(error), { kind: 'error' });
    }
  });

  return (
    <SettingsCard data-slot="tray-text-switch">
      <SettingsCardContent>
        <ItemContainer>
          <ItemLabel>
            <ItemLabelText>{m.settings_chimera_tray_text()}</ItemLabelText>

            <ItemLabelDescription>
              {m.settings_chimera_tray_text_description()}
            </ItemLabelDescription>
          </ItemLabel>

          <Switch
            aria-label={m.settings_chimera_tray_text()}
            checked={Boolean(value)}
            disabled={value === undefined}
            onCheckedChange={handleChange}
            loading={isPending}
          />
        </ItemContainer>
      </SettingsCardContent>
    </SettingsCard>
  );
}
