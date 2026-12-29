import { useSetting, type TrayLeftClickAction } from '@chimera/interface';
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
import { OS } from '@/consts';
import { useLockFn } from '@/hooks/use-lock-fn';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

export default function TrayLeftClickActionSelector() {
  const { value, upsert, isPending } = useSetting('tray_left_click_action');

  // Linux always uses a system menu, including with a synced WebView preference.
  const panelDecides = OS === 'linux';

  const handleChange = useLockFn(async (action: TrayLeftClickAction) => {
    if (panelDecides || isPending || value == null || value === action) return;
    try {
      await upsert(action);
    } catch (error) {
      await message(formatError(error), { kind: 'error' });
    }
  });

  const messages = {
    open_app: m.settings_chimera_tray_left_click_action_open_app(),
    open_menu: m.settings_chimera_tray_left_click_action_open_menu(),
  } satisfies Record<TrayLeftClickAction, string>;

  return (
    <Item data-slot="tray-left-click-action-selector">
      <ItemContent>
        <ItemTitle>{m.settings_chimera_tray_left_click_action()}</ItemTitle>
        {panelDecides ? (
          <ItemDescription>
            {m.settings_chimera_tray_left_click_action_linux_native()}
          </ItemDescription>
        ) : null}
      </ItemContent>

      <ItemTrailing>
        <Select
          variant="chip"
          value={value}
          disabled={panelDecides || isPending || value == null}
          onValueChange={(action) =>
            handleChange(action as TrayLeftClickAction)
          }
        >
          <SelectTrigger
            aria-label={m.settings_chimera_tray_left_click_action()}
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
