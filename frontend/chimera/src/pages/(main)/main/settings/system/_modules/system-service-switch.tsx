import { Switch } from '@chimera/ui/switch';
import { Tooltip, TooltipContent, TooltipTrigger } from '@chimera/ui/tooltip';
import { useSystemServiceMode } from '@/features/system-service/use-system-service-mode';
import * as m from '@/paraglide/messages';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
} from '../../_modules/settings-card';

export default function SystemServiceSwitch() {
  const serviceMode = useSystemServiceMode();
  const { isDisabled: disabled, hint } = serviceMode;

  return (
    <ItemContainer data-slot="system-service-switch-container">
      <ItemLabel>
        <ItemLabelText>
          {m.settings_system_proxy_service_mode_label()}
        </ItemLabelText>

        <ItemLabelDescription>
          {serviceMode.readError
            ? hint
            : m.settings_system_proxy_service_mode_description()}
        </ItemLabelDescription>
      </ItemLabel>

      <Tooltip>
        <TooltipTrigger asChild>
          <div data-slot="system-service-switch-trigger-wrapper">
            <Switch
              aria-label={m.settings_system_proxy_service_mode_label()}
              checked={Boolean(serviceMode.value)}
              onCheckedChange={serviceMode.toggle}
              loading={serviceMode.isPending}
              disabled={disabled}
            />
          </div>
        </TooltipTrigger>

        {hint && (
          <TooltipContent>
            <span>{hint}</span>
          </TooltipContent>
        )}
      </Tooltip>
    </ItemContainer>
  );
}
