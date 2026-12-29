import {
  ClashCores,
  isTauri,
  useClashConfig,
  useClashCoreVersion,
  useClashSetting,
  useCoreActorStatus,
  useCoreStatus,
  useSetting,
  useSystemProxy,
  useSystemService,
} from '@chimera/interface';
import { cn } from '@chimera/ui';
import { Button } from '@chimera/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@chimera/ui/dropdown-menu';
import { LauncherMenuChipButton } from '@chimera/ui/launcher-menu';
import { ShapeToggle } from '@chimera/ui/shape-toggle';
import TextMarquee from '@chimera/ui/text-marquee';
import { Link } from '@tanstack/react-router';
import ArrowDropDownRounded from '~icons/material-symbols/arrow-drop-down-rounded';
import ChevronRightRounded from '~icons/material-symbols/chevron-right-rounded';
import MemoryOutlineRounded from '~icons/material-symbols/memory-outline-rounded';
import NetworkPingRounded from '~icons/material-symbols/network-ping-rounded';
import SettingsEthernetRounded from '~icons/material-symbols/settings-ethernet-rounded';
import ShieldRounded from '~icons/material-symbols/shield-rounded';
import { useMemo, type ReactNode } from 'react';
import {
  SystemProxyButton,
  TransparentProxyButton,
  TunModeButton,
} from '@/components/settings/system-proxy';
import { OS } from '@/consts';
import {
  proxyShortcutPreviewStatus,
  proxyShortcutSelectionSummary,
  toggleProxyShortcutSelection,
  visibleProxyShortcutButtons,
  visibleSelectedProxyShortcutButtons,
} from '@/features/dashboard/proxy-shortcut-buttons';
import { getProxyStatus } from '@/features/dashboard/proxy-status';
import { useTransparentProxyAction } from '@/features/system-proxy/use-proxy-settings';
import useCoreIcon from '@/hooks/use-core-icon';
import * as m from '@/paraglide/messages';
import {
  defineWidget,
  useWidgetConfig,
  useWidgetConfigActions,
  useWidgetInteractive,
  Widget,
  WidgetContent,
  WidgetControls,
  WidgetHeader,
  WidgetTitle,
} from './core';
import { coreControllerChannel } from './dashboard-core-channel';
import {
  DEFAULT_WIDGET_CONFIGS,
  WidgetId,
  type WidgetConfigs,
} from './widget-config';
import { ConfigChoice, ConfigToggle } from './widget-config-fields';
import { ConfigGroup, ConfigRow } from './widget-config-row';
import {
  coreShortcutBadgeMessage,
  coreShortcutCardPresentation,
} from './widget-shortcut-status';

/** Resolve the actual network state; an unapplied transparent config is not active. */
const ProxyTitleRow = ({
  enableSystemProxy,
  enableTunMode,
}: {
  enableSystemProxy: boolean | undefined;
  enableTunMode: boolean | undefined;
}) => {
  const interactive = useWidgetInteractive();
  const { data: systemProxyStatus } = useSystemProxy();
  const transparent = useTransparentProxyAction();
  const {
    query: { data: clashConfigs },
  } = useClashConfig();

  const status = useMemo(
    () =>
      getProxyStatus({
        enableSystemProxy,
        enableTunMode,
        transparentProxyActive: transparent.applied,
        systemProxyEnabled: systemProxyStatus?.enable,
        systemProxyServer: systemProxyStatus?.server,
        mixedPort: clashConfigs?.['mixed-port'],
      }),
    [
      enableSystemProxy,
      enableTunMode,
      transparent.applied,
      systemProxyStatus,
      clashConfigs,
    ],
  );

  const messages = {
    system: m.dashboard_widget_proxy_status_success_system(),
    tun: m.dashboard_widget_proxy_status_success_tun(),
    transparent: m.settings_clash_transparent_proxy_label(),
    occupied: m.dashboard_widget_proxy_status_occupied(),
    disabled: m.dashboard_widget_proxy_status_disabled(),
  };

  return (
    <WidgetHeader>
      <WidgetTitle />
      <WidgetControls>
        <Button
          variant="raised"
          className={cn(
            'flex h-6 min-w-0 items-center px-0',
            status === 'disabled' &&
              'bg-secondary-container hover:bg-on-secondary',
            status === 'occupied' && 'bg-error-container hover:bg-on-error',
            status === 'system' && 'bg-primary-container hover:bg-on-primary',
            (status === 'tun' || status === 'transparent') &&
              'bg-tertiary-container hover:bg-on-tertiary',
          )}
          asChild
        >
          <Link
            aria-disabled={!interactive}
            tabIndex={interactive ? 0 : -1}
            onClick={(event) => {
              if (!interactive) event.preventDefault();
            }}
            to={
              status === 'transparent'
                ? '/main/settings/clash'
                : '/main/settings/system'
            }
          >
            <TextMarquee className="px-2" fadeEdges fadeWidth={8}>
              {messages[status]}
            </TextMarquee>
          </Link>
        </Button>
      </WidgetControls>
    </WidgetHeader>
  );
};

/** Live settings subscriptions are mounted only for an actual dashboard
 * widget, never while dragging a library source or overlay. */
const LiveProxyTitleRow = () => {
  const { value: enableSystemProxy } = useSetting('enable_system_proxy');
  const { value: enableTunMode } = useClashSetting('enable_tun_mode');
  return (
    <ProxyTitleRow
      enableSystemProxy={enableSystemProxy}
      enableTunMode={enableTunMode}
    />
  );
};

function ProxyShortcutsFrame({
  header,
  content,
}: {
  header: ReactNode;
  content: ReactNode;
}) {
  return (
    <Widget scaling="proportional" data-widget-kind="proxy-shortcuts">
      {header}

      <WidgetContent
        className="flex-row items-stretch justify-center gap-[var(--w-gap-sm)] py-[var(--w-pad-y)]"
        data-slot="proxy-shortcut-buttons"
      >
        {content}
      </WidgetContent>
    </Widget>
  );
}

function ProxyShortcutsPreviewHeader() {
  const config = useWidgetConfig(WidgetId.ProxyShortcuts);
  const buttons = visibleProxyShortcutButtons(
    config.buttons,
    config.order,
    isTauri() && OS === 'linux',
  );
  const previewStatus = proxyShortcutPreviewStatus(buttons);
  return (
    <WidgetHeader>
      <WidgetTitle />
      <WidgetControls>
        <Button
          variant="raised"
          disabled
          className={cn(
            'flex h-6 min-w-0 items-center px-2 text-xs',
            previewStatus === 'disabled'
              ? 'bg-secondary-container text-on-secondary-container'
              : previewStatus === 'tun' || previewStatus === 'transparent'
                ? 'bg-tertiary-container text-on-tertiary-container'
                : 'bg-primary-container text-on-primary-container',
          )}
        >
          {previewStatus === 'tun'
            ? m.dashboard_widget_proxy_status_success_tun()
            : previewStatus === 'transparent'
              ? m.settings_clash_transparent_proxy_label()
              : previewStatus === 'disabled'
                ? m.dashboard_widget_proxy_status_disabled()
                : m.dashboard_widget_proxy_status_success_system()}
        </Button>
      </WidgetControls>
    </WidgetHeader>
  );
}

function ProxyShortcutsButtons({ preview }: { preview: boolean }) {
  const config = useWidgetConfig(WidgetId.ProxyShortcuts);
  const interactive = useWidgetInteractive();
  const buttons = visibleProxyShortcutButtons(
    config.buttons,
    config.order,
    isTauri() && OS === 'linux',
  );
  return (
    <>
      {buttons.map((button) => {
        const content = preview ? (
          <ShapeToggle
            disabled
            active={button === 'system'}
            elastic={config.layout === 'flex'}
            icon={
              button === 'system' ? (
                <NetworkPingRounded />
              ) : button === 'tun' ? (
                <SettingsEthernetRounded />
              ) : (
                <ShieldRounded />
              )
            }
            label={
              button === 'system'
                ? m.settings_system_proxy_system_proxy_label()
                : button === 'tun'
                  ? m.settings_system_proxy_tun_mode_label()
                  : m.settings_clash_transparent_proxy_label()
            }
          />
        ) : button === 'system' ? (
          <SystemProxyButton
            presentation="cookie"
            elastic={config.layout === 'flex'}
            disabled={!interactive}
          />
        ) : button === 'tun' ? (
          <TunModeButton
            presentation="cookie"
            elastic={config.layout === 'flex'}
            disabled={!interactive}
          />
        ) : (
          <TransparentProxyButton
            elastic={config.layout === 'flex'}
            disabled={!interactive}
          />
        );
        return (
          <div key={button} className="flex min-w-0 flex-1">
            {content}
          </div>
        );
      })}
    </>
  );
}

/** Build the explanatory badge for the current core/service state. */
const CoreStatusBadge = () => {
  const { query: serviceQuery } = useSystemService();
  const serviceStatus = serviceQuery.data;
  const routedCoreStatusQuery = useCoreActorStatus();
  const coreStatusQuery = useCoreStatus({
    enabled: !routedCoreStatusQuery.data,
  });

  const message = coreShortcutBadgeMessage({
    actor: routedCoreStatusQuery.data,
    actorLoading: routedCoreStatusQuery.isPending,
    actorFailed: routedCoreStatusQuery.isError,
    legacyCoreState: coreStatusQuery.data?.status,
    legacyFailed: coreStatusQuery.isError,
    serviceStatus: serviceStatus?.status,
    serviceCoreState: serviceStatus?.server?.core_infos?.state,
    serviceFailed: serviceQuery.isError,
  });

  return (
    <div
      className={cn(
        'flex h-6 max-w-full min-w-0 items-center rounded-full text-xs font-medium',
        'bg-secondary-container/50 text-on-secondary-container',
      )}
      data-slot="core-status-badge"
    >
      <TextMarquee className="px-2" fadeEdges fadeWidth={8}>
        {message}
      </TextMarquee>
    </div>
  );
};

/** Ref core card layout with Chimera's authoritative CoreActor state. */
const CurrentCoreCard = ({
  config,
}: {
  config: WidgetConfigs[WidgetId.CoreShortcuts];
}) => {
  const interactive = useWidgetInteractive();
  const { value: currentCoreKey } = useSetting('core');
  const currentCoreIcon = useCoreIcon(currentCoreKey);
  const { data: currentVersion } = useClashCoreVersion(currentCoreKey);
  const currentCoreName =
    currentCoreKey && currentCoreKey in ClashCores
      ? ClashCores[currentCoreKey as keyof typeof ClashCores]
      : undefined;
  const actorStatusQuery = useCoreActorStatus();
  const coreStatusQuery = useCoreStatus({ enabled: !actorStatusQuery.data });
  const actorStatus = actorStatusQuery.data;
  const channel = coreControllerChannel(actorStatus?.controller);
  const presentation = coreShortcutCardPresentation({
    actor: actorStatus,
    actorLoading: actorStatusQuery.isPending,
    actorFailed: actorStatusQuery.isError,
    legacyCoreState: coreStatusQuery.data?.status,
    legacyFailed: coreStatusQuery.isError,
  });
  const isRunning = presentation.kind === 'running';
  const isTerminal =
    presentation.kind === 'running' || presentation.kind === 'stopped';

  return (
    <Button
      variant="raised"
      className={cn(
        'group grid h-auto min-w-0 flex-1 rounded-[20px] px-2.5 py-0 text-left',
        config.showChannel
          ? 'grid-rows-[minmax(3.5rem,1fr)_minmax(2rem,0.6fr)]'
          : 'grid-rows-1',
        'bg-surface-variant/30 text-on-surface hover:bg-surface-variant/50 shadow-none hover:shadow-none focus:shadow-none',
        'focus-visible:outline-primary focus-visible:outline-2 focus-visible:-outline-offset-2',
      )}
      data-running={String(isRunning)}
      data-slot="current-core-card"
      asChild
    >
      <Link
        to="/main/settings/clash"
        aria-disabled={!interactive}
        tabIndex={interactive ? 0 : -1}
        onClick={(event) => {
          if (!interactive) event.preventDefault();
        }}
      >
        <div
          className="flex w-full min-w-0 shrink-0 items-center gap-3"
          data-slot="current-core-info"
        >
          <div className="bg-surface/60 grid size-10 shrink-0 place-items-center rounded-xl">
            <img
              src={currentCoreIcon}
              alt=""
              className="size-8 object-contain"
              data-slot="core-icon"
            />
          </div>
          <div className="min-w-0 flex-1" data-slot="core-info">
            <div
              className="flex min-w-0 items-center gap-2 text-base leading-5 font-semibold"
              title={currentCoreName || undefined}
              data-slot="core-name"
            >
              <TextMarquee className="min-w-0">
                {currentCoreName || '—'}
              </TextMarquee>
            </div>
            {config.showVersion && (
              <div
                className="text-on-surface-variant truncate text-xs leading-4 font-normal"
                title={currentVersion || undefined}
                data-slot="core-version"
              >
                <TextMarquee className="w-full">
                  {currentVersion ?? '—'}
                </TextMarquee>
              </div>
            )}
          </div>
          <div
            className={cn(
              'flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium',
              isRunning
                ? 'bg-primary-container text-on-primary-container'
                : presentation.kind === 'error'
                  ? 'bg-error-container text-on-error-container'
                  : 'bg-surface-variant text-on-surface-variant',
            )}
            data-slot="core-status"
            data-state={presentation.kind}
          >
            {isTerminal && (
              <span
                className="size-1.5 shrink-0 rounded-full bg-current"
                aria-hidden="true"
                data-slot="core-status-indicator"
              />
            )}
            <span data-slot="core-status-text">{presentation.message}</span>
          </div>
        </div>
        {config.showChannel && (
          <div
            className="border-outline-variant/40 text-on-surface-variant flex w-full min-w-0 items-center gap-2 border-t text-xs leading-4 font-normal"
            data-slot="core-control-channel"
          >
            <span className="min-w-0 truncate">
              {m.settings_clash_control_channel_label()}
            </span>
            <span className="text-on-surface ml-auto shrink-0 font-medium">
              {channel}
            </span>
            <ChevronRightRounded
              className="size-4 shrink-0"
              aria-hidden="true"
            />
          </div>
        )}
      </Link>
    </Button>
  );
};

/** The ref's inert preview: no system/CoreActor requests while dragging a
 * WidgetSheet source or rendering the overlay. */
const CoreShortcutPreview = ({
  config,
}: {
  config: WidgetConfigs[WidgetId.CoreShortcuts];
}) => {
  const icon = useCoreIcon('mihomo');
  return (
    <Button
      variant="raised"
      disabled
      className={cn(
        'grid h-full w-full min-w-0 rounded-[20px] px-2.5 py-0 text-left',
        config.showChannel
          ? 'grid-rows-[minmax(3.5rem,1fr)_minmax(2rem,0.6fr)]'
          : 'grid-rows-1',
        'bg-surface-variant/30 text-on-surface shadow-none',
      )}
      data-running="true"
      data-slot="current-core-card"
    >
      <div className="flex w-full min-w-0 items-center gap-3">
        <div className="bg-surface/60 grid size-10 shrink-0 place-items-center rounded-xl">
          <img
            src={icon}
            alt=""
            className="size-8 object-contain"
            data-slot="core-icon"
          />
        </div>
        <div className="min-w-0 flex-1" data-slot="core-info">
          <div
            className="truncate text-base leading-5 font-semibold"
            data-slot="core-name"
          >
            Mihomo
          </div>
          {config.showVersion && (
            <div
              className="text-on-surface-variant truncate text-xs leading-4"
              data-slot="core-version"
            >
              v1.19.12
            </div>
          )}
        </div>
        <div
          className="bg-primary-container text-on-primary-container flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium"
          data-slot="core-status"
        >
          <span
            className="size-1.5 shrink-0 rounded-full bg-current"
            aria-hidden="true"
            data-slot="core-status-indicator"
          />
          <span data-slot="core-status-text">
            {m.dashboard_widget_core_status_running()}
          </span>
        </div>
      </div>
      {config.showChannel && (
        <div
          className="border-outline-variant/40 text-on-surface-variant flex w-full min-w-0 items-center gap-2 border-t text-xs leading-4"
          data-slot="core-control-channel"
        >
          <span className="min-w-0 truncate">
            {m.settings_clash_control_channel_label()}
          </span>
          <span className="text-on-surface ml-auto shrink-0 font-medium">
            HTTP
          </span>
          <ChevronRightRounded className="size-4 shrink-0" aria-hidden="true" />
        </div>
      )}
    </Button>
  );
};

function CoreShortcutsFrame({
  header,
  content,
}: {
  header: ReactNode;
  content: ReactNode;
}) {
  return (
    <Widget scaling="proportional" data-widget-kind="core-shortcuts">
      <WidgetHeader>
        <WidgetTitle />

        {header}
      </WidgetHeader>

      <WidgetContent className="pt-2 pb-3">{content}</WidgetContent>
    </Widget>
  );
}

function CoreShortcutsLive() {
  const config = useWidgetConfig(WidgetId.CoreShortcuts);

  return (
    <CoreShortcutsFrame
      header={<CoreStatusBadge />}
      content={<CurrentCoreCard config={config} />}
    />
  );
}

function CoreShortcutsPreview() {
  const config = useWidgetConfig(WidgetId.CoreShortcuts);

  return (
    <CoreShortcutsFrame
      header={
        <div
          className={cn(
            'flex h-6 max-w-full min-w-0 items-center rounded-full px-2 text-xs font-medium',
            'bg-primary-container text-on-primary-container',
          )}
          data-slot="core-status-badge"
        >
          {m.dashboard_widget_core_status_running_by_child_process()}
        </div>
      }
      content={<CoreShortcutPreview config={config} />}
    />
  );
}

function ProxyShortcutsLive() {
  return (
    <ProxyShortcutsFrame
      header={<LiveProxyTitleRow />}
      content={<ProxyShortcutsButtons preview={false} />}
    />
  );
}
function ProxyShortcutsPreview() {
  return (
    <ProxyShortcutsFrame
      header={<ProxyShortcutsPreviewHeader />}
      content={<ProxyShortcutsButtons preview />}
    />
  );
}

function ProxyShortcutsConfigForm() {
  const showTransparent = isTauri() && OS === 'linux';
  const { config, disabled, updateConfig } = useWidgetConfigActions(
    WidgetId.ProxyShortcuts,
  );
  return (
    <ConfigGroup>
      <ConfigChoice
        field="shortcut-layout"
        label={m.dashboard_widget_proxy_shortcuts_config_layout()}
        value={config.layout}
        disabled={disabled}
        options={[
          {
            value: 'equal',
            label: m.dashboard_widget_proxy_shortcuts_config_equal(),
          },
          {
            value: 'flex',
            label: m.dashboard_widget_proxy_shortcuts_config_flex(),
          },
        ]}
        onChange={(layout) => updateConfig({ layout })}
      />
      <ConfigRow label={m.dashboard_widget_proxy_shortcuts_config_buttons()}>
        <DropdownMenu align="end">
          <DropdownMenuTrigger asChild>
            <LauncherMenuChipButton
              data-slot="widget-proxy-shortcut-buttons"
              disabled={disabled}
              aria-label={m.dashboard_widget_proxy_shortcuts_config_buttons()}
            >
              <span className="truncate">
                {proxyShortcutSelectionSummary(
                  config.buttons,
                  showTransparent,
                  {
                    all: m.dashboard_widget_proxy_shortcuts_config_both(),
                    system: m.dashboard_widget_proxy_shortcuts_config_system(),
                    tun: m.settings_system_proxy_tun_mode_label(),
                    transparent: m.settings_clash_transparent_proxy_label(),
                  },
                )}
              </span>
              <ArrowDropDownRounded
                className="size-4 shrink-0"
                aria-hidden="true"
              />
            </LauncherMenuChipButton>
          </DropdownMenuTrigger>
          <DropdownMenuContent>
            {(
              [
                {
                  value: 'system',
                  label: m.dashboard_widget_proxy_shortcuts_config_system(),
                },
                {
                  value: 'tun',
                  label: m.settings_system_proxy_tun_mode_label(),
                },
                ...(showTransparent
                  ? [
                      {
                        value: 'transparent' as const,
                        label: m.settings_clash_transparent_proxy_label(),
                      },
                    ]
                  : []),
              ] as const
            ).map(({ value, label }) => (
              <DropdownMenuCheckboxItem
                key={value}
                checked={config.buttons.includes(value)}
                disabled={
                  disabled ||
                  (config.buttons.includes(value) &&
                    visibleSelectedProxyShortcutButtons(
                      config.buttons,
                      showTransparent,
                    ).length <= 1)
                }
                onSelect={(event) => event.preventDefault()}
                onCheckedChange={(checked) =>
                  updateConfig({
                    buttons: toggleProxyShortcutSelection(
                      config.buttons,
                      value,
                      checked,
                      showTransparent,
                    ),
                  })
                }
              >
                {label}
              </DropdownMenuCheckboxItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      </ConfigRow>
      {config.buttons.includes('system') && config.buttons.includes('tun') && (
        <ConfigChoice
          field="shortcut-order"
          label={m.dashboard_widget_proxy_shortcuts_config_order()}
          value={config.order}
          disabled={disabled}
          options={[
            {
              value: 'system-first',
              label: m.dashboard_widget_proxy_shortcuts_config_system_first(),
            },
            {
              value: 'tun-first',
              label: m.dashboard_widget_proxy_shortcuts_config_tun_first(),
            },
          ]}
          onChange={(order) => updateConfig({ order })}
        />
      )}
    </ConfigGroup>
  );
}

function CoreShortcutsConfigForm() {
  const { config, disabled, updateConfig } = useWidgetConfigActions(
    WidgetId.CoreShortcuts,
  );

  return (
    <ConfigGroup>
      <ConfigToggle
        label={m.dashboard_widget_core_shortcuts_config_version()}
        checked={config.showVersion}
        disabled={disabled}
        onChange={(showVersion) => updateConfig({ showVersion })}
      />
      <ConfigToggle
        label={m.dashboard_widget_core_shortcuts_config_channel()}
        checked={config.showChannel}
        disabled={disabled}
        onChange={(showChannel) => updateConfig({ showChannel })}
      />
    </ConfigGroup>
  );
}

export const proxyShortcutsWidget = defineWidget({
  id: WidgetId.ProxyShortcuts,
  category: 'controls',
  title: m.dashboard_widget_proxy_status,
  description: m.dashboard_widget_proxy_status_description,
  icon: SettingsEthernetRounded,
  size: { minW: 3, minH: 2, defaultW: 3, defaultH: 2 },
  defaultConfig: DEFAULT_WIDGET_CONFIGS[WidgetId.ProxyShortcuts],
  Component: ProxyShortcutsLive,
  Preview: ProxyShortcutsPreview,
  ConfigForm: ProxyShortcutsConfigForm,
});

export const coreShortcutsWidget = defineWidget({
  id: WidgetId.CoreShortcuts,
  category: 'controls',
  title: m.dashboard_widget_core_status,
  description: m.dashboard_widget_core_status_description,
  icon: MemoryOutlineRounded,
  size: { minW: 4, minH: 2, defaultW: 4, defaultH: 2 },
  defaultConfig: DEFAULT_WIDGET_CONFIGS[WidgetId.CoreShortcuts],
  Component: CoreShortcutsLive,
  Preview: CoreShortcutsPreview,
  ConfigForm: CoreShortcutsConfigForm,
});
