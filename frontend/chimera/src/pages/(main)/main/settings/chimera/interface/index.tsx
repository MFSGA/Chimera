import { isTauri } from '@chimera/interface';
import {
  ItemGroup,
  ItemSection,
  ItemSectionHeader,
  ItemSectionTitle,
} from '@chimera/ui/item-group';
import { createFileRoute } from '@tanstack/react-router';
import { CUSTOM_CSS_PRESETS } from '@/assets/custom-css-presets';
import { PageTitle } from '@/components/page-title';
import { OS } from '@/consts';
import useCustomCss from '@/hooks/use-custom-css';
import * as m from '@/paraglide/messages';
import LightenAnimationEffectsSwitch from '../_modules/lighten-animation-effects-switch';
import { SettingsGroup, SettingsLabel } from '../../_modules/settings-card';
import { SettingsLinkRow } from '../../_modules/settings-link-row';
import LanguageSelector from '../../user-interface/_modules/language-selector';
import ThemeColorConfig from '../../user-interface/_modules/theme-color-config';
import ThemeModeSelector from '../../user-interface/_modules/theme-mode-selector';
import ProfileFileOpenerSelector from './_modules/profile-file-opener-selector';

export const Route = createFileRoute(
  '/(main)/main/settings/chimera/interface/',
)({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.settings_user_interface_title(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
  head: () => ({
    meta: [{ title: m.settings_user_interface_title() }],
  }),
});

const LanguageSettings = () => (
  <div data-slot="language-settings-container">
    <SettingsLabel>{m.settings_user_interface_language_group()}</SettingsLabel>
    <SettingsGroup>
      <LanguageSelector />
    </SettingsGroup>
  </div>
);

const ThemeModeSettings = () => (
  <div data-slot="theme-mode-settings-container">
    <SettingsLabel>
      {m.settings_user_interface_theme_mode_group()}
    </SettingsLabel>
    <SettingsGroup>
      <ThemeModeSelector />
      <ThemeColorConfig />
      <LightenAnimationEffectsSwitch />
    </SettingsGroup>
  </div>
);

const FileHandlingSettings = () => {
  if (!isTauri()) return null;
  return (
    <ItemSection data-slot="file-handling-settings-container">
      <ItemSectionHeader>
        <ItemSectionTitle>
          {m.settings_user_interface_file_handling_group()}
        </ItemSectionTitle>
      </ItemSectionHeader>

      <ItemGroup>
        <ProfileFileOpenerSelector />
      </ItemGroup>
    </ItemSection>
  );
};

const CustomCssPresetsEntry = () => {
  const { state } = useCustomCss();
  const enabled = CUSTOM_CSS_PRESETS.filter(
    (preset) =>
      (!preset.platform || preset.platform === OS) &&
      state.enabledPresets.includes(preset.id),
  ).length;
  return (
    <div data-slot="custom-css-presets-section">
      <SettingsLabel>
        {m.settings_user_interface_custom_css_presets_group()}
      </SettingsLabel>
      <SettingsGroup>
        <SettingsLinkRow
          to="/main/settings/chimera/interface/presets"
          title={m.settings_user_interface_custom_css_presets_group()}
          description={m.settings_user_interface_custom_css_presets_entry_count(
            { count: enabled },
          )}
          data-slot="custom-css-presets-entry"
        />
      </SettingsGroup>
    </div>
  );
};
const CustomCssItemsEntry = () => {
  const { state } = useCustomCss();
  return (
    <div data-slot="custom-css-items-section">
      <SettingsLabel>
        {m.settings_user_interface_custom_css_group()}
      </SettingsLabel>
      <SettingsGroup>
        <SettingsLinkRow
          to="/main/settings/chimera/interface/custom-css"
          title={m.settings_user_interface_custom_css_group()}
          description={m.settings_user_interface_custom_css_entry_count({
            count: state.items.length,
          })}
          data-slot="custom-css-items-entry"
        />
      </SettingsGroup>
    </div>
  );
};

function RouteComponent() {
  return (
    <>
      <PageTitle legacySlot="settings-title" />
      <div className="space-y-4 px-4 pb-4">
        <LanguageSettings />
        <ThemeModeSettings />
        <FileHandlingSettings />
        <CustomCssPresetsEntry />
        <CustomCssItemsEntry />
      </div>
    </>
  );
}
