import SystemUpdateAltRounded from '~icons/material-symbols/system-update-alt-rounded';
import { useChimeraUpdate } from '@/components/providers/chimera-update-provider';
import * as m from '@/paraglide/messages';
import { SettingsCard } from '../../../_modules/settings-card';
import AboutCardHeader from './about-card-header';
import UpdateControls from './update-controls';

export default function UpdateStatusCard() {
  const { currentVersion } = useChimeraUpdate();

  return (
    <SettingsCard data-slot="about-update-card">
      <AboutCardHeader icon={SystemUpdateAltRounded}>
        {m.settings_label_about_version({ version: currentVersion })}
      </AboutCardHeader>

      <UpdateControls />
    </SettingsCard>
  );
}
