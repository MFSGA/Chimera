import useCustomCss from '@/hooks/use-custom-css';
import * as m from '@/paraglide/messages';
import { SettingsLinkRow } from '../../_modules/settings-link-row';

export default function CustomCssCard() {
  const { state } = useCustomCss();
  return (
    <SettingsLinkRow
      to="/main/settings/chimera/interface/custom-css"
      title={m.settings_user_interface_custom_css_group()}
      description={m.settings_user_interface_custom_css_entry_count({
        count: state.items.length,
      })}
      data-slot="custom-css-card"
    />
  );
}
