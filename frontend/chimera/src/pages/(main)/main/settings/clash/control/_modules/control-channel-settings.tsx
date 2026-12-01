import { useClashSettings } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@chimera/ui/dropdown-menu';
import { Switch } from '@chimera/ui/switch';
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
  SettingsGroup,
  SettingsLabel,
} from '../../../_modules/settings-card';
import { controlChannelPatch } from './control-channel-policy';

export default function ControlChannelSettings() {
  const config = useClashSettings();
  const settings = config.query.data;
  const current = settings?.clash_control_channel ?? 'prefer_ipc';
  const pending = config.upsert.isPending;
  const ready = !!settings;
  const apply = useLockFn(
    async (patch: ReturnType<typeof controlChannelPatch>) => {
      if (!settings || pending) return;
      try {
        await config.upsert.mutateAsync(patch);
      } catch (error) {
        await reportError(error);
      } finally {
        await config.query.refetch();
      }
    },
  );

  const options = {
    prefer_ipc: m.settings_clash_control_channel_prefer_ipc(),
    http_only: m.settings_clash_control_channel_http_only(),
  };

  const reportError = (error: unknown) =>
    message(formatError(error), {
      title: 'Error',
      kind: 'error',
    });

  return (
    <div data-slot="control-channel-settings-container">
      <SettingsLabel>{m.settings_clash_control_channel_label()}</SettingsLabel>

      <SettingsGroup>
        <SettingsCard data-slot="control-channel-selector-card">
          <DropdownMenu align="end">
            <DropdownMenuTrigger asChild>
              <SettingsCardContent asChild>
                <Button
                  disabled={!ready || pending}
                  className="text-on-surface! h-auto w-full rounded-none px-5 text-left text-base"
                >
                  <ItemContainer>
                    <ItemLabel>
                      <ItemLabelText>
                        {m.settings_clash_control_channel_label()}
                      </ItemLabelText>

                      <ItemLabelDescription>
                        {options[current]}
                      </ItemLabelDescription>
                    </ItemLabel>

                    <ArrowForwardIosRounded />
                  </ItemContainer>
                </Button>
              </SettingsCardContent>
            </DropdownMenuTrigger>

            <DropdownMenuContent sideOffset={-16} alignOffset={16}>
              {(['prefer_ipc', 'http_only'] as const).map((value) => (
                <DropdownMenuCheckboxItem
                  key={value}
                  checked={value === current}
                  disabled={!ready || pending}
                  onSelect={() => void apply(controlChannelPatch(value))}
                >
                  {options[value]}
                </DropdownMenuCheckboxItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        </SettingsCard>

        <SettingsCard data-slot="disable-http-controller-card">
          <SettingsCardContent>
            <ItemContainer>
              <ItemLabel>
                <ItemLabelText>
                  {m.settings_clash_ipc_disable_http_label()}
                </ItemLabelText>

                <ItemLabelDescription>
                  {m.settings_clash_ipc_disable_http_description()}
                </ItemLabelDescription>
              </ItemLabel>

              <Switch
                checked={settings?.clash_ipc_disable_http_controller ?? false}
                disabled={!ready || pending || current === 'http_only'}
                loading={pending}
                onCheckedChange={(value) => {
                  if (current !== 'http_only') {
                    void apply({ clash_ipc_disable_http_controller: value });
                  }
                }}
              />
            </ItemContainer>
          </SettingsCardContent>
        </SettingsCard>
      </SettingsGroup>
    </div>
  );
}
