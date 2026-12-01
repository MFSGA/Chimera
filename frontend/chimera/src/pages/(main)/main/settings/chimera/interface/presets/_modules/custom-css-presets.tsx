import { Button } from '@chimera/ui/button';
import { Modal, ModalTrigger } from '@chimera/ui/modal';
import { Switch } from '@chimera/ui/switch';
import ContentCopyOutlineRounded from '~icons/material-symbols/content-copy-outline-rounded';
import { CUSTOM_CSS_PRESETS } from '@/assets/custom-css-presets';
import { OS } from '@/consts';
import useCustomCss, { reportCustomCssError } from '@/hooks/use-custom-css';
import * as m from '@/paraglide/messages';
import CustomCssNameDialog from '../../_modules/custom-css-name-dialog';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
  SettingsCard,
  SettingsCardContent,
  SettingsGroup,
} from '../../../../_modules/settings-card';

/**
 * The stylesheets bundled with the app. They cannot be edited; duplicate one
 * to start from it. Renders nothing when the app ships none.
 */
export default function CustomCssPresets() {
  const customCss = useCustomCss();

  const presets = CUSTOM_CSS_PRESETS.filter(
    (preset) => preset.platform !== 'macos' || OS === 'macos',
  );

  if (!customCss.isMigrated || customCss.isLoading || customCss.readError) {
    return (
      <div className="text-on-surface-variant p-4">
        {customCss.readError ? m.custom_css_save_error() : m.common_loading()}
      </div>
    );
  }

  if (presets.length === 0) {
    return null;
  }

  return (
    <div data-slot="custom-css-presets-container">
      <SettingsGroup>
        {presets.map((preset) => (
          <Modal key={preset.id}>
            <SettingsCard data-slot="custom-css-preset">
              <SettingsCardContent>
                <ItemContainer>
                  <ItemLabel>
                    <ItemLabelText>{preset.name()}</ItemLabelText>

                    <ItemLabelDescription>
                      {preset.description()}
                    </ItemLabelDescription>
                  </ItemLabel>

                  <div className="flex shrink-0 items-center gap-2">
                    <ModalTrigger asChild>
                      <Button
                        type="button"
                        icon
                        aria-label={m.settings_user_interface_custom_css_preset_duplicate()}
                        title={m.settings_user_interface_custom_css_preset_duplicate()}
                        className="text-on-surface-variant size-9"
                        data-slot="custom-css-preset-duplicate"
                      >
                        <ContentCopyOutlineRounded
                          className="size-5"
                          aria-hidden
                        />
                      </Button>
                    </ModalTrigger>

                    <Switch
                      aria-label={preset.name()}
                      checked={customCss.state.enabledPresets.includes(
                        preset.id,
                      )}
                      onCheckedChange={(enabled) =>
                        customCss
                          .setPreset(preset.id, enabled)
                          .catch(reportCustomCssError)
                      }
                    />
                  </div>
                </ItemContainer>
              </SettingsCardContent>
            </SettingsCard>
            <CustomCssNameDialog
              title={m.settings_user_interface_custom_css_duplicate_title()}
              initialName={m.settings_user_interface_custom_css_preset_copy_name(
                { name: preset.name() },
              )}
              onSubmit={async (name) => {
                await customCss.duplicatePreset(preset.id, name);
              }}
            />
          </Modal>
        ))}
      </SettingsGroup>
    </div>
  );
}
