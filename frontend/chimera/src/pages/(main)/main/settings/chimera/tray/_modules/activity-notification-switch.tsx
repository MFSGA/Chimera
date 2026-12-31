import { useActivityNotifications } from '@chimera/interface';
import { Switch } from '@chimera/ui/switch';
import { useId } from 'react';
import { m } from '@/paraglide/messages';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
  SettingsCard,
  SettingsCardContent,
} from '../../../_modules/settings-card';

export default function ActivityNotificationSwitch() {
  const id = useId();
  const { value, update } = useActivityNotifications();

  return (
    <SettingsCard data-slot="activity-notification-switch">
      <SettingsCardContent>
        <ItemContainer>
          <ItemLabel>
            <ItemLabelText>
              <label htmlFor={id}>
                {m.settings_chimera_activity_notifications()}
              </label>
            </ItemLabelText>

            <ItemLabelDescription id={`${id}-description`}>
              {m.settings_chimera_activity_notifications_description()}
            </ItemLabelDescription>

            {update.isError && (
              <p role="alert" className="text-error text-sm">
                {m.settings_chimera_activity_notifications_failed()}
              </p>
            )}
          </ItemLabel>

          <Switch
            id={id}
            aria-describedby={`${id}-description`}
            checked={value ?? false}
            disabled={value === undefined || update.isPending}
            loading={update.isPending}
            onCheckedChange={(enabled) => update.mutate({ enabled })}
          />
        </ItemContainer>
      </SettingsCardContent>
    </SettingsCard>
  );
}
