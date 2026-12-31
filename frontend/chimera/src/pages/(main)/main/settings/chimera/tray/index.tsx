import { isTauri, useSetting } from '@chimera/interface';
import { createFileRoute } from '@tanstack/react-router';
import { RequireCapability } from '@/components/auth/capabilities';
import { ProviderCapabilities } from '@/components/auth/provider-capabilities';
import { ReadOnlyScope } from '@/components/auth/read-only-scope';
import { PageTitle } from '@/components/page-title';
import { TrayImage } from '@/components/ui/image';
import { isMacOS, OS } from '@/consts';
import { m } from '@/paraglide/messages';
import { SettingsGroup, SettingsLabel } from '../../_modules/settings-card';
import { SettingsLinkRow } from '../../_modules/settings-link-row';
import ActivityNotificationSwitch from './_modules/activity-notification-switch';
import {
  SectionOpenDefaultRow,
  SectionOpenPagesEntry,
} from './_modules/section-open-behavior';
import TrayLeftClickActionSelector from './_modules/tray-left-click-action';
import TrayMenuModeSelector from './_modules/tray-menu-mode';
import TrayProxiesSelector from './_modules/tray-proxies-selector';
import TrayTextSwitch from './_modules/tray-text-switch';
import WindowCloseBehaviorCards from './_modules/window-close-behavior';

export const Route = createFileRoute('/(main)/main/settings/chimera/tray/')({
  component: RouteComponent,
});

function RouteComponent() {
  const { value: trayMenuMode } = useSetting('tray_menu_mode');

  const webview = OS !== 'linux' && trayMenuMode === 'webview';
  return (
    <>
      <PageTitle legacySlot="settings-title" />

      <ProviderCapabilities>
        <ReadOnlyScope permissions={['settings:write']}>
          <div className="space-y-4 px-4 pb-4">
            <div data-slot="tray-settings-container">
              <SettingsLabel>{m.settings_chimera_tray()}</SettingsLabel>

              <SettingsGroup>
                <SettingsLinkRow
                  to="/main/settings/chimera/tray/icon"
                  leading={<TrayImage mode="normal" className="size-6" />}
                  title={m.settings_chimera_tray_icon()}
                  description={m.settings_chimera_tray_icon_entry_description()}
                  data-slot="tray-icon-entry"
                />

                {OS !== 'linux' && <TrayMenuModeSelector />}

                <TrayLeftClickActionSelector />

                {!webview && <TrayProxiesSelector />}

                {(isMacOS || OS === 'linux') && <TrayTextSwitch />}
              </SettingsGroup>
            </div>

            {isTauri() && (
              <div data-slot="section-settings-container">
                <SettingsLabel>{m.section_open_title()}</SettingsLabel>
                <SettingsGroup>
                  <SectionOpenDefaultRow />
                  <SectionOpenPagesEntry />
                </SettingsGroup>
              </div>
            )}
            <div data-slot="window-settings-container">
              <SettingsLabel>{m.settings_chimera_window_close()}</SettingsLabel>

              <SettingsGroup>
                <WindowCloseBehaviorCards showTrayMenu={webview} />
              </SettingsGroup>
            </div>
          </div>
        </ReadOnlyScope>
        <RequireCapability command="set_activity_notifications">
          <div className="px-4 pb-4">
            <SettingsLabel>{m.settings_chimera_notifications()}</SettingsLabel>
            <SettingsGroup>
              <ActivityNotificationSwitch />
            </SettingsGroup>
          </div>
        </RequireCapability>
      </ProviderCapabilities>
    </>
  );
}
