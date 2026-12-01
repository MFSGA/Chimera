import { useProxyMode, type ProxyMode } from '@chimera/interface';
import {
  MenubarCheckboxItem,
  MenubarContent,
  MenubarMenu,
  MenubarRadioGroup,
  MenubarRadioItem,
  MenubarSeparator,
  MenubarSub,
  MenubarSubContent,
  MenubarSubTrigger,
  MenubarTrigger,
} from '@chimera/ui/menubar';
import { CircularProgress } from '@chimera/ui/progress';
import { useLanguage } from '@/components/providers/language-provider';
import {
  ThemeMode,
  useExperimentalThemeContext,
} from '@/components/providers/theme-provider';
import {
  useSystemProxyAction,
  useTransparentProxyAction,
  useTunModeAction,
} from '@/features/system-proxy/use-proxy-settings';
import * as m from '@/paraglide/messages';
import { locales, type Locale } from '@/paraglide/runtime';

const LanguageSelector = () => {
  const { language, setLanguage } = useLanguage();

  return (
    <MenubarSub>
      <MenubarSubTrigger>
        {m.header_settings_action_language()}
      </MenubarSubTrigger>
      <MenubarSubContent>
        <MenubarRadioGroup
          value={language}
          onValueChange={(value) => void setLanguage(value as Locale)}
        >
          {locales.map((locale) => (
            <MenubarRadioItem key={locale} value={locale}>
              {m.language({}, { locale })}
            </MenubarRadioItem>
          ))}
        </MenubarRadioGroup>
      </MenubarSubContent>
    </MenubarSub>
  );
};

const ThemeModeSelector = () => {
  const { themeMode, setThemeMode } = useExperimentalThemeContext();
  const labels = {
    [ThemeMode.LIGHT]: m.settings_user_interface_theme_mode_light(),
    [ThemeMode.DARK]: m.settings_user_interface_theme_mode_dark(),
    [ThemeMode.SYSTEM]: m.settings_user_interface_theme_mode_system(),
  } satisfies Record<ThemeMode, string>;

  return (
    <MenubarSub>
      <MenubarSubTrigger>
        {m.header_settings_action_theme_mode()}
      </MenubarSubTrigger>
      <MenubarSubContent>
        <MenubarRadioGroup
          value={themeMode}
          onValueChange={(value) => void setThemeMode(value as ThemeMode)}
        >
          {Object.entries(labels).map(([mode, label]) => (
            <MenubarRadioItem key={mode} value={mode}>
              {label}
            </MenubarRadioItem>
          ))}
        </MenubarRadioGroup>
      </MenubarSubContent>
    </MenubarSub>
  );
};

const ProxySettings = () => {
  const systemProxy = useSystemProxyAction();
  const tunMode = useTunModeAction();
  const transparentProxy = useTransparentProxyAction();
  const proxyMode = useProxyMode();
  const labels = {
    global: m.settings_system_proxy_global_mode_label(),
    direct: m.settings_system_proxy_direct_mode_label(),
    rule: m.settings_system_proxy_rule_mode_label(),
    script: m.settings_system_proxy_script_mode_label(),
  } satisfies Record<ProxyMode, string>;
  const activeMode = Object.entries(proxyMode.value).find(
    ([, enabled]) => enabled,
  )?.[0];

  return (
    <MenubarSub>
      <MenubarSubTrigger data-slot="proxy-settings-trigger">
        {m.header_settings_action_proxy_settings()}
      </MenubarSubTrigger>
      <MenubarSubContent>
        <MenubarCheckboxItem
          className="group relative"
          checked={systemProxy.isActive}
          disabled={!systemProxy.isReady || systemProxy.isPending}
          onCheckedChange={() => void systemProxy.execute()}
          data-loading={String(systemProxy.isPending)}
        >
          <span className="text-nowrap">
            {m.settings_system_proxy_system_proxy_label()}
          </span>
          <CircularProgress
            className="invisible size-4 group-data-[loading=true]:visible"
            indeterminate
          />
        </MenubarCheckboxItem>
        <MenubarCheckboxItem
          className="group relative"
          checked={tunMode.isActive}
          disabled={tunMode.blocked || tunMode.isPending}
          title={tunMode.blockedReason}
          onCheckedChange={() => void tunMode.execute()}
          data-loading={String(tunMode.isPending)}
        >
          <span className="text-nowrap">
            {m.settings_system_proxy_tun_mode_label()}
          </span>
          <CircularProgress
            className="invisible size-4 group-data-[loading=true]:visible"
            indeterminate
          />
        </MenubarCheckboxItem>
        {transparentProxy.visible && (
          <MenubarCheckboxItem
            className="group relative"
            checked={transparentProxy.isActive}
            disabled={transparentProxy.disabled || transparentProxy.isPending}
            title={transparentProxy.reason}
            onCheckedChange={() => void transparentProxy.execute()}
            data-loading={String(transparentProxy.isPending)}
          >
            <span className="text-nowrap">
              {m.settings_clash_transparent_proxy_label()}
            </span>
            <CircularProgress
              className="invisible size-4 group-data-[loading=true]:visible"
              indeterminate
            />
          </MenubarCheckboxItem>
        )}
        <MenubarSeparator />
        <MenubarRadioGroup
          value={activeMode}
          onValueChange={(value) => void proxyMode.upsert(value as ProxyMode)}
        >
          {Object.keys(proxyMode.value).map((mode) => (
            <MenubarRadioItem
              key={mode}
              className="[&>div]:pl-1.5"
              value={mode}
              data-proxy-mode={mode}
            >
              {labels[mode as ProxyMode]}
            </MenubarRadioItem>
          ))}
        </MenubarRadioGroup>
      </MenubarSubContent>
    </MenubarSub>
  );
};

export default function HeaderSettingsAction() {
  return (
    <MenubarMenu value="settings">
      <MenubarTrigger className="min-h-8 py-1" data-slot="header-settings-menu">
        {m.header_settings_action_title()}
      </MenubarTrigger>
      <MenubarContent>
        <LanguageSelector />
        <ThemeModeSelector />
        <ProxySettings />
      </MenubarContent>
    </MenubarMenu>
  );
}
