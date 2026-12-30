import {
  useClashSettings,
  type ClashConfigPatch_Serialize,
  type ControlSource,
} from '@chimera/interface';
import { Switch } from '@chimera/ui/switch';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
  SettingsCard,
  SettingsCardContent,
  SettingsGroup,
  SettingsLabel,
} from '../../../_modules/settings-card';
import { useDnsDraft } from './dns-draft';

function ControlSwitch({
  field,
  label,
  description,
  value,
  pending,
  onChange,
}: {
  field: 'dns_control' | 'hosts_control';
  label: string;
  description: string;
  value: ControlSource | undefined;
  pending: boolean;
  onChange: (
    field: 'dns_control' | 'hosts_control',
    value: ControlSource,
  ) => void;
}) {
  return (
    <SettingsCard data-slot="dns-control-switch-card">
      <SettingsCardContent>
        <ItemContainer>
          <ItemLabel>
            <ItemLabelText>{label}</ItemLabelText>
            <ItemLabelDescription>{description}</ItemLabelDescription>
          </ItemLabel>
          <Switch
            aria-label={label}
            checked={value === 'chimera'}
            data-slot={
              field === 'dns_control'
                ? 'dns-control-dns-switch'
                : 'dns-control-hosts-switch'
            }
            disabled={pending || !value}
            loading={pending}
            onCheckedChange={(checked) =>
              onChange(field, checked ? 'chimera' : 'profile')
            }
          />
        </ItemContainer>
      </SettingsCardContent>
    </SettingsCard>
  );
}

export default function DnsControlSwitches({
  dnsControl,
  hostsControl,
}: {
  dnsControl: ControlSource | undefined;
  hostsControl: ControlSource | undefined;
}) {
  const { draft, dirty, confirmSave } = useDnsDraft();
  const { upsert } = useClashSettings();
  const patchControl = useLockFn(
    async (field: 'dns_control' | 'hosts_control', value: ControlSource) => {
      try {
        if (dirty && !(await confirmSave())) return;
        // A toggle must never activate an older DNS snapshot or discard dirty
        // edits when the query cache refreshes. Commit the two draft tables and
        // selector together in one typed patch.
        const patch: ClashConfigPatch_Serialize = dirty
          ? { [field]: value, dns: draft.dns, hosts: draft.hosts }
          : { [field]: value };
        await upsert.mutateAsync(patch);
      } catch (error) {
        message(`${m.dns_control_failed()}\n${formatError(error)}`, {
          title: m.common_error(),
          kind: 'error',
        });
      }
    },
  );

  return (
    <div data-slot="dns-control-settings">
      <SettingsLabel>{m.dns_control()}</SettingsLabel>
      <SettingsGroup>
        <ControlSwitch
          field="dns_control"
          label={m.dns_control_dns()}
          description={m.dns_control_dns_description()}
          value={dnsControl}
          pending={upsert.isPending}
          onChange={patchControl}
        />
        <ControlSwitch
          field="hosts_control"
          label={m.dns_control_hosts()}
          description={m.dns_control_hosts_description()}
          value={hostsControl}
          pending={upsert.isPending}
          onChange={patchControl}
        />
      </SettingsGroup>
    </div>
  );
}
