import { Button } from '@chimera/ui/button';
import { Link } from '@tanstack/react-router';
import AnimatedLogo from '@/components/logo/animated-logo';
import { useChimeraUpdate } from '@/components/providers/chimera-update-provider';
import * as m from '@/paraglide/messages';
import {
  SettingsCard,
  SettingsCardContent,
  SettingsCardFooter,
} from '../../_modules/settings-card';

export default function ChimeraVersion() {
  const { currentVersion, hasNewVersion, isReady } = useChimeraUpdate();
  return (
    <SettingsCard className="space-y-2">
      <SettingsCardContent className="items-center gap-4">
        <div className="p-4">
          <AnimatedLogo className="size-32" indeterminate />
        </div>
        <div className="truncate text-base font-bold">Clash Chimera</div>
        <div className="text-sm font-semibold">
          {m.settings_label_about_version({ version: currentVersion })}
        </div>
      </SettingsCardContent>
      <SettingsCardFooter>
        <Button variant="flat" className="w-full" asChild>
          <Link to="/main/settings/chimera/updates">
            {isReady
              ? m.settings_about_update_ready_header()
              : hasNewVersion
                ? m.header_new_version()
                : m.settings_label_updates()}
          </Link>
        </Button>
      </SettingsCardFooter>
    </SettingsCard>
  );
}
