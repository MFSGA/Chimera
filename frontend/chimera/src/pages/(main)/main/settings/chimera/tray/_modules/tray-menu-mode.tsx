import { TrayMenuMode, useSetting } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@chimera/ui/dropdown-menu';
import ArrowForwardIosRounded from '~icons/material-symbols/arrow-forward-ios-rounded';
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

export default function TrayMenuModeSelector() {
  const { value, upsert, isPending, refetch } = useSetting('tray_menu_mode');

  const disabled = value == null || isPending;
  const handleChange = useLockFn(async (mode: TrayMenuMode) => {
    if (disabled || value === mode) return;
    try {
      await upsert(mode);
      await refetch();
    } catch (error) {
      await message(formatError(error), { kind: 'error' });
    }
  });

  const messages = {
    native: m.settings_chimera_tray_menu_mode_native(),
    webview: m.settings_chimera_tray_menu_mode_webview(),
  } satisfies Record<TrayMenuMode, string>;

  return (
    <SettingsCard data-slot="tray-menu-mode-selector">
      <DropdownMenu align="end">
        <DropdownMenuTrigger asChild>
          <SettingsCardContent
            data-slot="tray-menu-mode-selector-trigger"
            asChild
          >
            <Button
              disabled={disabled}
              className="text-on-surface! h-auto w-full rounded-none px-5 text-left text-base"
            >
              <ItemContainer>
                <ItemLabel>
                  <ItemLabelText>
                    {m.settings_chimera_tray_menu_mode()}
                  </ItemLabelText>

                  <ItemLabelDescription>
                    {value ? messages[value as TrayMenuMode] : null}
                  </ItemLabelDescription>
                </ItemLabel>

                <ArrowForwardIosRounded />
              </ItemContainer>
            </Button>
          </SettingsCardContent>
        </DropdownMenuTrigger>

        <DropdownMenuContent sideOffset={-16} alignOffset={16}>
          {Object.entries(messages).map(([key, message]) => (
            <DropdownMenuCheckboxItem
              disabled={disabled}
              checked={value === key}
              key={key}
              onSelect={() => handleChange(key as TrayMenuMode)}
            >
              {message}
            </DropdownMenuCheckboxItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </SettingsCard>
  );
}
