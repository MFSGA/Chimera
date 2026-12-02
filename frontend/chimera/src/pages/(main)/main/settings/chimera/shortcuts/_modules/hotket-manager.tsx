import { useHotkeyFunctions, useHotkeys } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { Kbd } from '@chimera/ui/kbd';
import CloseRounded from '~icons/material-symbols/close-rounded';
import EditOutlineRounded from '~icons/material-symbols/edit-outline-rounded';
import ErrorRounded from '~icons/material-symbols/error-rounded';
import { isEqual } from 'lodash-es';
import { useMemo, useRef, useState } from 'react';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import { parseHotkey } from '@/utils/parse-hotkey';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelText,
  SettingsCard,
  SettingsCardContent,
} from '../../../_modules/settings-card';
import { parseHotkeyMap, serializeHotkeyMap } from './hotkey-model';

const HotkeyItem = ({
  keys,
  onChange,
  disabled,
  label,
}: {
  keys: string[];
  onChange: (keys: string[]) => Promise<void>;
  disabled: boolean;
  label: string;
}) => {
  const [isListening, setIsListening] = useState(false);
  const [currentKeys, setCurrentKeys] = useState<string[]>([]);
  const captured = useRef<string[]>([]);
  const listening = useRef(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const finish = (save: boolean) => {
    if (!listening.current) return;
    listening.current = false;
    setIsListening(false);
    const next = captured.current;
    captured.current = [];
    if (save && next.length && !disabled && !isEqual(next, keys)) {
      void onChange(next).catch((error) =>
        message(formatError(error), { kind: 'error' }),
      );
    }
  };
  const start = () => {
    if (disabled || listening.current) return;
    captured.current = [];
    setCurrentKeys([]);
    listening.current = true;
    setIsListening(true);
    inputRef.current?.focus();
  };
  const shown = isListening ? currentKeys : keys;
  return (
    <div className="flex items-center gap-2">
      <div className="border-input relative flex flex-wrap items-center gap-1 px-1">
        {shown.map((key) => (
          <Kbd key={key}>{key}</Kbd>
        ))}
        {shown.length === 0 && (
          <span
            className={
              isListening
                ? 'text-on-surface animate-pulse text-xs'
                : 'text-on-surface text-xs'
            }
          >
            {isListening
              ? m.settings_chimera_hotkey_press_key()
              : m.settings_chimera_hotkey_no_key()}
          </span>
        )}
      </div>
      <Button
        icon
        disabled={disabled}
        aria-label={label + ' · ' + m.common_edit()}
        onClick={isListening ? () => finish(false) : start}
        className="relative size-8 shrink-0"
        variant="raised"
      >
        {isListening ? <ErrorRounded /> : <EditOutlineRounded />}
      </Button>
      <input
        ref={inputRef}
        aria-label={label}
        tabIndex={-1}
        disabled={disabled}
        readOnly
        className="pointer-events-none absolute size-px opacity-0"
        onBlur={() => finish(false)}
        onKeyDown={(event) => {
          if (!listening.current) return;
          event.preventDefault();
          event.stopPropagation();
          if (event.key === 'Escape') {
            finish(false);
            return;
          }
          if (event.repeat || event.nativeEvent.isComposing) return;
          const key = parseHotkey(event.key, event.code);
          if (key === 'UNIDENTIFIED') return;
          captured.current = [...new Set([...captured.current, key])];
          setCurrentKeys(captured.current);
        }}
        onKeyUp={(event) => {
          if (!listening.current) return;
          event.preventDefault();
          event.stopPropagation();
          finish(true);
        }}
      />
      <Button
        icon
        disabled={disabled || keys.length === 0}
        aria-label={label + ' · ' + m.common_clear()}
        onClick={() => {
          finish(false);
          void onChange([]).catch((error) =>
            message(formatError(error), { kind: 'error' }),
          );
        }}
        className="size-8 shrink-0"
        variant="raised"
      >
        <CloseRounded />
      </Button>
    </div>
  );
};

export default function HotkeyManager() {
  const functions = useHotkeyFunctions();
  const hotkeys = useHotkeys();
  const hotkeyMap = useMemo(() => parseHotkeyMap(hotkeys.data), [hotkeys.data]);
  const [saving, setSaving] = useState(false);
  const pending = useRef(false);
  const disabled =
    saving ||
    hotkeys.isPending ||
    hotkeys.isError ||
    functions.isPending ||
    functions.isError;
  const supportedFuncs = functions.data ?? [];
  const handleChange = async (func: string, keys: string[]) => {
    if (disabled || pending.current) throw new Error(m.common_loading());
    pending.current = true;
    setSaving(true);
    try {
      await hotkeys.mutate(serializeHotkeyMap({ ...hotkeyMap, [func]: keys }));
      const result = await hotkeys.refetch();
      if (result.isError) throw result.error;
    } finally {
      pending.current = false;
      setSaving(false);
    }
  };

  const messages = {
    open_or_close_dashboard:
      m.settings_chimera_hotkey_open_or_close_dashboard(),
    clash_mode_rule: m.settings_chimera_hotkey_clash_mode_rule(),
    clash_mode_global: m.settings_chimera_hotkey_clash_mode_global(),
    clash_mode_direct: m.settings_chimera_hotkey_clash_mode_direct(),
    clash_mode_script: m.settings_chimera_hotkey_clash_mode_script(),
    toggle_system_proxy: m.settings_chimera_hotkey_toggle_system_proxy(),
    enable_system_proxy: m.settings_chimera_hotkey_enable_system_proxy(),
    disable_system_proxy: m.settings_chimera_hotkey_disable_system_proxy(),
    toggle_tun_mode: m.settings_chimera_hotkey_toggle_tun_mode(),
    enable_tun_mode: m.settings_chimera_hotkey_enable_tun_mode(),
    disable_tun_mode: m.settings_chimera_hotkey_disable_tun_mode(),
    toggle_transparent_proxy:
      m.settings_chimera_hotkey_toggle_transparent_proxy(),
    enable_transparent_proxy:
      m.settings_chimera_hotkey_enable_transparent_proxy(),
    disable_transparent_proxy:
      m.settings_chimera_hotkey_disable_transparent_proxy(),
  } satisfies Record<string, string>;

  return (
    <SettingsCard data-slot="hotkey-manager">
      <SettingsCardContent
        className="gap-4 py-4"
        data-slot="hotkey-manager-content"
      >
        {(hotkeys.isError || functions.isError) && (
          <Button
            onClick={() => {
              void hotkeys.refetch();
              void functions.refetch();
            }}
          >
            {m.configuration_retry()}
          </Button>
        )}
        {supportedFuncs.map((func) => (
          <ItemContainer key={func}>
            <ItemLabel>
              <ItemLabelText>
                {messages[func as keyof typeof messages] ?? func}
              </ItemLabelText>
            </ItemLabel>

            <HotkeyItem
              disabled={disabled}
              label={messages[func as keyof typeof messages] ?? func}
              keys={hotkeyMap[func] ?? []}
              onChange={(keys) => handleChange(func, keys)}
            />
          </ItemContainer>
        ))}
      </SettingsCardContent>
    </SettingsCard>
  );
}
