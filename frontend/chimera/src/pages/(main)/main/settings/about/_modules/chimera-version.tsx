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
  const { currentVersion, isReady, hasNewVersion } = useChimeraUpdate();

  return (
    <SettingsCard data-slot="about-version-card">
      <SettingsCardContent className="p-3">
        <div
          className="flex flex-col items-center gap-3 px-5 py-6"
          data-slot="about-version-hero"
        >
          <AnimatedLogo className="size-32" indeterminate />

          <div className="text-on-surface max-w-full truncate text-xl font-semibold">
            Clash Chimera
          </div>

          <span className="bg-surface-variant text-on-surface-variant rounded-full px-3 py-1 text-sm font-medium">
            {m.settings_label_about_version({ version: currentVersion })}
          </span>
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
