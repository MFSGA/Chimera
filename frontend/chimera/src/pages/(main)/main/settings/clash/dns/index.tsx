import {
  useClashSettings,
  useDnsFeatures,
  useSetting,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { createFileRoute } from '@tanstack/react-router';
import { PageTitle } from '@/components/page-title';
import { useSavedDns } from '@/hooks/use-dns-settings';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import {
  SettingsCard,
  SettingsCardContent,
} from '../../_modules/settings-card';
import DnsControlSwitches from './_modules/dns-control-switches';
import { DnsDraftProvider } from './_modules/dns-draft';
import DnsGeneralSection from './_modules/dns-general-section';
import DnsSaveBar from './_modules/dns-save-bar';
import DnsTools from './_modules/dns-tools';
import DnsUpstreamSection from './_modules/dns-upstream-section';
import DnsYamlEntry from './_modules/dns-yaml-entry';
import HostsSection from './_modules/hosts-section';

export const Route = createFileRoute('/(main)/main/settings/clash/dns/')({
  component: RouteComponent,
  staticData: {
    crumb: {
      title: () => m.dns_title(),
      parent: () => ({ to: '/main/settings' }),
    },
  },
});

function RouteComponent() {
  const core = useSetting('core');
  const { query, upsert } = useClashSettings();
  const { saved } = useSavedDns();
  const featureQuery = useDnsFeatures(core.value);
  const features = featureQuery.data;
  const supported = features?.keys.kind === 'values';

  const disableTakeover = useLockFn(async () => {
    try {
      await upsert.mutateAsync({
        dns_control: 'profile',
        hosts_control: 'profile',
      });
    } catch (error) {
      message(`${m.dns_control_failed()}\n${formatError(error)}`, {
        title: m.common_error(),
        kind: 'error',
      });
    }
  });

  const takeoverActive =
    query.data?.dns_control === 'chimera' ||
    query.data?.hosts_control === 'chimera';

  return (
    <>
      <PageTitle />
      <div className="space-y-4 px-4 pb-4" data-slot="dns-settings-page">
        <p className="text-on-surface-variant text-sm">
          {m.dns_takeover_description()}
        </p>
        {(query.isPending ||
          core.value === undefined ||
          featureQuery.isPending) && <p role="status">{m.inspect_loading()}</p>}
        {(query.isError || featureQuery.isError) && (
          <p role="alert" className="text-error">
            {m.dns_read_failed()}
          </p>
        )}
        {featureQuery.isSuccess && !supported && core.value !== undefined && (
          <SettingsCard data-slot="dns-unsupported-card">
            <SettingsCardContent className="flex flex-col gap-3">
              <p role="status">{m.dns_core_unsupported()}</p>
              {takeoverActive && (
                <Button
                  variant="stroked"
                  disabled={upsert.isPending}
                  onClick={disableTakeover}
                >
                  {m.dns_return_to_profile()}
                </Button>
              )}
            </SettingsCardContent>
          </SettingsCard>
        )}
        {supported && features && query.data && (
          <>
            {saved ? (
              <DnsDraftProvider saved={saved} features={features}>
                <DnsControlSwitches
                  dnsControl={query.data.dns_control}
                  hostsControl={query.data.hosts_control}
                />
                {query.data.dns_control !== 'chimera' && (
                  <SettingsCard data-slot="dns-profile-control-card">
                    <SettingsCardContent className="text-on-surface-variant text-sm">
                      <p data-slot="dns-profile-control-notice">
                        {m.dns_profile_controls_notice()}
                      </p>
                    </SettingsCardContent>
                  </SettingsCard>
                )}
                <DnsGeneralSection />
                <DnsUpstreamSection />
                <HostsSection hostsControl={query.data.hosts_control} />
                <DnsYamlEntry />
                <DnsSaveBar />
              </DnsDraftProvider>
            ) : (
              <p role="status" className="text-on-surface-variant text-sm">
                {m.dns_read_missing()}
              </p>
            )}
          </>
        )}
      </div>
      <DnsTools />
    </>
  );
}
