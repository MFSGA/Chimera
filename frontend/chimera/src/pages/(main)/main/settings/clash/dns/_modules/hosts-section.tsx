import type { ControlSource } from '@chimera/interface';
import * as m from '@/paraglide/messages';
import {
  SettingsCard,
  SettingsCardContent,
  SettingsGroup,
  SettingsLabel,
} from '../../../_modules/settings-card';
import { useDnsDraft } from './dns-draft';
import { MappingField } from './list-fields';

export default function HostsSection({
  hostsControl,
}: {
  hostsControl: ControlSource | undefined;
}) {
  const { draft, setHosts, features } = useDnsDraft();
  return (
    <div data-slot="dns-hosts-settings">
      <SettingsLabel>{m.dns_hosts()}</SettingsLabel>
      <SettingsGroup>
        {hostsControl !== 'chimera' && (
          <p
            className="text-on-surface-variant px-2 text-sm"
            data-slot="dns-hosts-profile-control-notice"
          >
            {m.dns_hosts_profile_controls_notice()}
          </p>
        )}
        {!features.list_values && (
          <p className="text-on-surface-variant px-2 text-sm">
            {m.dns_single_target_core()}
          </p>
        )}
        <SettingsCard data-slot="dns-hosts-card">
          <SettingsCardContent>
            <MappingField
              label={m.dns_hosts_entries()}
              description={
                features.list_values
                  ? m.settings_clash_dns_hosts_description()
                  : m.settings_clash_dns_single_value_description()
              }
              entries={draft.hosts}
              keyPlaceholder="router.lan"
              valuePlaceholder="192.168.1.1"
              onChange={setHosts}
            />
          </SettingsCardContent>
        </SettingsCard>
      </SettingsGroup>
    </div>
  );
}
