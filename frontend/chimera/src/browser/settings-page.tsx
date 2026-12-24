import {
  useQueryApi,
  useRpc,
  type LogLevel,
  type ManageableField,
  type ProxyChangeBreakMode,
  type ThemeMode,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { useCapabilities } from '@/components/auth/capabilities';
import ManualSkillSection from '@/pages/(main)/main/settings/chimera/integrations/_modules/manual-skill-section';
import RemoteConnectSection from '@/pages/(main)/main/settings/chimera/integrations/_modules/remote-connect-section';
import * as m from '@/paraglide/messages';
import {
  BrowserMessage,
  MutationFeedback,
  QueryValue,
  Section,
  Values,
} from './pages';

const selectClass =
  'rounded border border-outline-variant bg-surface p-2 text-sm max-w-48';
function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="flex items-center justify-between gap-3 py-2 text-sm">
      <span>{label}</span>
      {children}
    </label>
  );
}
function Toggle({
  label,
  value,
  disabled,
  onChange,
}: {
  label: string;
  value: boolean;
  disabled: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <Field label={label}>
      <input
        type="checkbox"
        checked={value}
        disabled={disabled}
        onChange={(e) => onChange(e.currentTarget.checked)}
      />
    </Field>
  );
}
function Managed({
  label,
  value,
  disabled,
  onChange,
}: {
  label: string;
  value: ManageableField<boolean>;
  disabled: boolean;
  onChange: (value: ManageableField<boolean>) => void;
}) {
  return (
    <Field label={label}>
      <select
        className={selectClass}
        disabled={disabled}
        value={value.kind === 'unmanaged' ? 'profile' : String(value.value)}
        onChange={(e) =>
          onChange(
            e.currentTarget.value === 'profile'
              ? { kind: 'unmanaged' }
              : { kind: 'managed', value: e.currentTarget.value === 'true' },
          )
        }
      >
        <option value="profile">{m.webui_profile_managed()}</option>
        <option value="true">{m.common_enabled()}</option>
        <option value="false">{m.common_disabled()}</option>
      </select>
    </Field>
  );
}
function DnsTools() {
  const { canCall } = useCapabilities();
  const rpc = useRpc();
  const [name, setName] = useState('');
  const [record, setRecord] = useState('A');
  const resolve = useMutation({
    mutationFn: ({ name, record }: { name: string; record: string }) =>
      rpc.clashApiQueryDns(name, record),
    retry: false,
    gcTime: 0,
  });
  const flush = useMutation({
    mutationFn: rpc.clashApiFlushDnsCache,
    retry: false,
  });
  return (
    <Section title={m.dns_title()}>
      {canCall('clash_api_query_dns') && (
        <form
          className="space-y-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (name.trim() && !resolve.isPending) {
              resolve.mutate({ name: name.trim(), record });
            }
          }}
        >
          <p className="text-on-surface-variant text-sm">
            {m.settings_clash_dns_query_description()}
          </p>
          <div className="flex flex-wrap gap-2">
            <input
              required
              aria-label={m.settings_clash_dns_query_label()}
              placeholder="example.com"
              className={selectClass + ' flex-1'}
              value={name}
              onChange={(e) => setName(e.currentTarget.value)}
            />
            <select
              aria-label={m.settings_clash_dns_query_type_label()}
              className={selectClass}
              value={record}
              onChange={(e) => setRecord(e.currentTarget.value)}
            >
              {['A', 'AAAA', 'CNAME', 'TXT', 'MX', 'NS', 'SRV', 'HTTPS'].map(
                (v) => (
                  <option key={v}>{v}</option>
                ),
              )}
            </select>
            <Button type="submit" disabled={resolve.isPending || !name.trim()}>
              {m.settings_clash_dns_query_button()}
            </Button>
          </div>
          {resolve.isError && (
            <BrowserMessage>
              {m.settings_clash_dns_query_failed()}
            </BrowserMessage>
          )}
          {resolve.data && (
            <div className="space-y-1 text-sm">
              {resolve.data.Answer?.length ? (
                resolve.data.Answer.map((answer, i) => (
                  <div key={i} className="font-mono break-all">
                    {answer.name} · {answer.data} · TTL {answer.TTL}
                  </div>
                ))
              ) : (
                <BrowserMessage>
                  {m.settings_clash_dns_query_no_answer({
                    status: String(resolve.data.Status),
                  })}
                </BrowserMessage>
              )}
            </div>
          )}
        </form>
      )}
      {canCall('clash_api_flush_dns_cache') && (
        <div className="mt-3 space-y-2">
          <Button
            variant="stroked"
            disabled={flush.isPending}
            onClick={() => flush.mutate()}
          >
            {m.settings_clash_dns_flush_dns_cache_label()}
          </Button>
          {flush.isError && (
            <BrowserMessage>
              {m.settings_clash_dns_flush_failed()}
            </BrowserMessage>
          )}
          {flush.isSuccess && (
            <BrowserMessage>{m.webui_dns_cache_cleared()}</BrowserMessage>
          )}
        </div>
      )}
    </Section>
  );
}
export function SettingsPage() {
  const { canCall } = useCapabilities();
  const api = useQueryApi();
  const cache = useQueryClient();
  const app = useQuery({
    ...api.queries.getAppSettings(),
    enabled: canCall('get_app_settings'),
  });
  const clash = useQuery({
    ...api.queries.getClashSettings(),
    enabled: canCall('get_clash_settings'),
  });
  const runtime = useQuery({
    ...api.queries.clashApiGetSettings(),
    enabled: canCall('clash_api_get_settings'),
  });
  const refresh = useCallback(
    () =>
      Promise.all(
        ['getAppSettings', 'getClashSettings', 'clashApiGetSettings'].map(
          (key) => cache.invalidateQueries({ queryKey: ['rpc', key] }),
        ),
      ),
    [cache],
  );
  useEffect(() => {
    let disposed = false;
    let stop: (() => void) | undefined;
    const invalidate = () => {
      if (!disposed) void refresh();
    };
    if (canCall('get_app_settings')) {
      api.events
        .listen('state-changed-event', invalidate)
        .then((release) => {
          if (disposed) release();
          else stop = release;
        })
        .catch(() => {});
    }
    const resync = api.events.listenResync(invalidate);
    return () => {
      disposed = true;
      stop?.();
      resync();
    };
  }, [api, canCall, refresh]);
  const patchApp = useMutation({
    ...api.mutations.patchAppPreferences(),
    onSettled: refresh,
  });
  const patchClash = useMutation({
    ...api.mutations.patchClashSettings(),
    onSettled: refresh,
  });
  const patchRuntime = useMutation({
    ...api.mutations.patchRuntimeOverrides(),
    onSettled: refresh,
  });
  const busy =
    patchApp.isPending || patchClash.isPending || patchRuntime.isPending;
  const appDisabled = busy || !canCall('patch_app_config');
  const clashDisabled = busy || !canCall('patch_clash_config');
  const runtimeDisabled = busy || !canCall('patch_runtime_overrides');
  return (
    <div className="grid gap-4 md:grid-cols-2">
      {canCall('get_app_settings') && (
        <Section title={m.settings_label_chimera()}>
          <QueryValue query={app}>
            {(data) => (
              <>
                <Values
                  entries={[
                    [m.webui_language(), data.language],
                    [m.webui_core(), data.core],
                  ]}
                />
                <Field label={m.webui_theme()}>
                  <select
                    className={selectClass}
                    disabled={appDisabled}
                    value={data.theme_mode}
                    onChange={(e) =>
                      patchApp.mutate({
                        theme_mode: e.currentTarget.value as ThemeMode,
                      })
                    }
                  >
                    {['system', 'light', 'dark'].map((v) => (
                      <option key={v}>{v}</option>
                    ))}
                  </select>
                </Field>
                <Toggle
                  label={m.webui_traffic_graph()}
                  value={data.traffic_graph}
                  disabled={appDisabled}
                  onChange={(v) => patchApp.mutate({ traffic_graph: v })}
                />
              </>
            )}
          </QueryValue>
          <MutationFeedback mutation={patchApp} />
        </Section>
      )}
      {canCall('get_clash_settings') && (
        <>
          <Section title={m.settings_label_clash_settings()}>
            <QueryValue query={clash}>
              {(data) => (
                <>
                  <Values
                    entries={[[m.webui_tun(), String(data.enable_tun_mode)]]}
                  />
                  <Toggle
                    label={m.settings_clash_settings_expand_include_all_label()}
                    value={data.expand_include_all}
                    disabled={clashDisabled}
                    onChange={(v) =>
                      patchClash.mutate({ expand_include_all: v })
                    }
                  />
                  <Toggle
                    label={m.settings_chimera_enhance_break_when_profile_change_label()}
                    value={data.break_connection.on_profile_change}
                    disabled={clashDisabled}
                    onChange={(v) =>
                      patchClash.mutate({
                        break_connection: { on_profile_change: v },
                      })
                    }
                  />
                  <Toggle
                    label={m.settings_chimera_enhance_break_when_mode_change_label()}
                    value={data.break_connection.on_mode_change}
                    disabled={clashDisabled}
                    onChange={(v) =>
                      patchClash.mutate({
                        break_connection: { on_mode_change: v },
                      })
                    }
                  />
                  <Field
                    label={m.settings_chimera_enhance_break_when_proxy_change_label()}
                  >
                    <select
                      className={selectClass}
                      value={data.break_connection.on_proxy_change}
                      disabled={clashDisabled}
                      onChange={(e) =>
                        patchClash.mutate({
                          break_connection: {
                            on_proxy_change: e.currentTarget
                              .value as ProxyChangeBreakMode,
                          },
                        })
                      }
                    >
                      <option value="off">
                        {m.settings_chimera_enhance_break_when_proxy_change_none()}
                      </option>
                      <option value="proxy_group">
                        {m.settings_chimera_enhance_break_when_proxy_change_chain()}
                      </option>
                      <option value="all">
                        {m.settings_chimera_enhance_break_when_proxy_change_all()}
                      </option>
                    </select>
                  </Field>
                </>
              )}
            </QueryValue>
            <MutationFeedback mutation={patchClash} />
          </Section>
          <Section title={m.settings_label_runtime()}>
            <QueryValue query={clash}>
              {(data) => (
                <>
                  <Toggle
                    label={m.settings_clash_settings_ipv6_label()}
                    value={data.overrides.ipv6}
                    disabled={runtimeDisabled}
                    onChange={(v) => patchRuntime.mutate({ ipv6: v })}
                  />
                  <Field label={m.settings_clash_settings_log_level_label()}>
                    <select
                      className={selectClass}
                      disabled={runtimeDisabled}
                      value={data.overrides['log-level']}
                      onChange={(e) =>
                        patchRuntime.mutate({
                          'log-level': e.currentTarget.value as LogLevel,
                        })
                      }
                    >
                      {['silent', 'error', 'warning', 'info', 'debug'].map(
                        (v) => (
                          <option key={v}>{v}</option>
                        ),
                      )}
                    </select>
                  </Field>
                  <Managed
                    label={m.settings_clash_settings_unified_delay_label()}
                    value={data.overrides['unified-delay']}
                    disabled={runtimeDisabled}
                    onChange={(v) =>
                      patchRuntime.mutate({ 'unified-delay': v })
                    }
                  />
                  <Managed
                    label={m.settings_clash_settings_tcp_concurrent_label()}
                    value={data.overrides['tcp-concurrent']}
                    disabled={runtimeDisabled}
                    onChange={(v) =>
                      patchRuntime.mutate({ 'tcp-concurrent': v })
                    }
                  />
                  <Values
                    entries={[
                      [m.dns_control_dns(), data.dns_control],
                      [m.dns_control_hosts(), data.hosts_control],
                    ]}
                  />
                </>
              )}
            </QueryValue>
            <MutationFeedback mutation={patchRuntime} />
          </Section>
        </>
      )}
      {canCall('clash_api_get_settings') && (
        <Section title={m.webui_core()}>
          <QueryValue query={runtime}>
            {(data) => (
              <Values
                entries={[
                  [m.webui_mode(), data.mode],
                  [m.webui_ipv6(), String(data.ipv6)],
                  [m.webui_mixed_port(), data['mixed-port']],
                ]}
              />
            )}
          </QueryValue>
        </Section>
      )}
      {(canCall('clash_api_query_dns') ||
        canCall('clash_api_flush_dns_cache')) && <DnsTools />}
      {canCall('get_http_server_status') && <RemoteConnectSection />}
      <ManualSkillSection />
    </div>
  );
}
