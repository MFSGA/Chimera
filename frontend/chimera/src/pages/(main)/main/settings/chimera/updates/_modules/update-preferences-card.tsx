import { useSetting } from '@chimera/interface';
import { SwitchItem } from '@chimera/ui/switch';
import TuneRounded from '~icons/material-symbols/tune-rounded';
import { useChimeraUpdate } from '@/components/providers/chimera-update-provider';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import {
  SettingsCard,
  SettingsCardContent,
} from '../../../_modules/settings-card';
import AboutCardHeader from './about-card-header';
import ReleaseChannelPreference from './release-channel-preference';

export default function UpdatePreferencesCard() {
  return <UpdatePreferencesControls />;
}

function UpdatePreferencesControls() {
  const { isBusy, isSupported, isLoading, loadError } = useChimeraUpdate();
  const autoCheck = useSetting('enable_auto_check_update');
  const autoDownload = useSetting('enable_auto_download_update');

  const save = async (operation: Promise<unknown>) => {
    try {
      await operation;
    } catch (error) {
      await message(formatError(error), { kind: 'error' });
    }
  };

  return (
    <SettingsCard data-slot="about-update-preferences-card">
      <AboutCardHeader icon={TuneRounded}>
        {m.settings_about_preferences_title()}
      </AboutCardHeader>
      <SettingsCardContent className="gap-2 pt-2">
        <SwitchItem
          className="rounded-[20px]"
          data-slot="auto-check-updates-switch"
          aria-label={m.settings_label_about_auto_check_updates()}
          checked={autoCheck.value ?? true}
          onCheckedChange={(checked) => save(autoCheck.upsert(checked))}
          loading={autoCheck.isPending}
          disabled={
            !isSupported ||
            Boolean(loadError) ||
            isLoading ||
            isBusy ||
            autoCheck.value == null ||
            autoCheck.isPending ||
            autoDownload.isPending
          }
        >
          <div className="flex flex-col gap-0.5">
            <span>{m.settings_label_about_auto_check_updates()}</span>
            <span className="text-on-surface-variant text-xs">
              {m.settings_about_auto_check_description()}
            </span>
          </div>
        </SwitchItem>
        <SwitchItem
          className="rounded-[20px]"
          aria-label={m.settings_about_update_auto_download()}
          checked={autoDownload.value ?? false}
          onCheckedChange={(checked) => save(autoDownload.upsert(checked))}
          loading={autoDownload.isPending}
          disabled={
            !isSupported ||
            Boolean(loadError) ||
            isLoading ||
            isBusy ||
            autoDownload.isPending ||
            autoCheck.isPending ||
            autoDownload.value == null ||
            autoCheck.value !== true
          }
        >
          <div className="flex flex-col gap-0.5">
            <span>{m.settings_about_update_auto_download()}</span>
            <span className="text-on-surface-variant text-xs">
              {m.settings_about_update_auto_download_description()}
            </span>
          </div>
        </SwitchItem>
        <ReleaseChannelPreference />
      </SettingsCardContent>
    </SettingsCard>
  );
}
