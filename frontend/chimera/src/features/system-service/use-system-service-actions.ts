import {
  isTauri,
  restartSidecar,
  useServiceView,
  useSystemService,
  type ServiceType,
  type ServiceView,
} from '@chimera/interface';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import {
  runServiceOperation,
  type ManualPromptOperation,
} from './service-operation';
import { getSystemServiceStatusLabel } from './system-service-display';
import { useServiceOperation } from './use-service-operation';

type ShowManualPrompt = (operation: ManualPromptOperation) => void;

const isInstalledKind = (kind: ServiceView['kind']) =>
  kind === 'stopped' ||
  kind === 'ready' ||
  kind === 'incompatible' ||
  kind === 'exhausted';

const notifyOperationFailure = (operation: ServiceType, error: unknown) => {
  const labels = {
    install: m.settings_system_proxy_system_service_ctrl_failed_install,
    uninstall: m.settings_system_proxy_system_service_ctrl_failed_uninstall,
    stop: m.settings_system_proxy_system_service_ctrl_failed_stop,
    start: m.settings_system_proxy_system_service_ctrl_failed_start,
    restart: m.settings_system_proxy_system_service_ctrl_failed_restart,
  };
  message(`${labels[operation]()}: ${formatError(error)}`, {
    kind: 'error',
    title: m.common_error(),
  });
};

export const useSystemServiceActions = (showManualPrompt: ShowManualPrompt) => {
  const { query, upsert } = useSystemService();
  const view = useServiceView();
  const { pending, current, run, refreshSettings } = useServiceOperation(
    async (operation: ServiceType) => {
      // The native restart command already performs the full host transition.
      if (operation === 'restart') {
        try {
          await upsert.mutateAsync(operation);
        } catch (error) {
          notifyOperationFailure(operation, error);
        }
        return;
      }

      const result = await runServiceOperation(
        operation,
        upsert.mutateAsync,
        restartSidecar,
      );
      if (result.stage === 'service_failed') {
        notifyOperationFailure(operation, result.error);
        // A stop/uninstall denial can protect an active Windows TUN host.
        if (operation === 'install' || operation === 'start') {
          showManualPrompt(operation);
        }
      } else if (result.stage === 'core_restart_failed') {
        message(
          `${m.settings_clash_core_restart_failed()}: ${formatError(result.error)}`,
          { kind: 'error', title: m.common_error() },
        );
      }
    },
  );

  const isInstalled = isInstalledKind(view.kind);
  const isBusy = pending || view.kind === 'busy';
  const disabled = !isTauri() || isBusy || query.isError;
  const unverified =
    query.data?.status === 'running' && !query.data.runtime_owned;
  const installDisabled =
    disabled ||
    (isInstalled
      ? !view.canUninstall || view.coreHost !== 'local' || unverified
      : view.kind !== 'not_installed');
  const control =
    view.kind === 'ready'
      ? 'stop'
      : view.kind === 'stopped' || view.kind === 'exhausted'
        ? 'start'
        : null;
  const showRestart = view.kind === 'ready' && view.fallback;
  const controlDisabled = disabled || unverified;

  return {
    query,
    refreshSettings,
    statusLabel: getSystemServiceStatusLabel(view),
    installLabel: isInstalled
      ? m.settings_system_proxy_system_service_ctrl_uninstall()
      : view.kind === 'not_installed'
        ? m.settings_system_proxy_system_service_ctrl_install()
        : null,
    controlLabel:
      control === 'stop'
        ? m.settings_system_proxy_system_service_ctrl_stop()
        : view.kind === 'exhausted'
          ? m.settings_system_proxy_system_service_ctrl_action_restart_exhausted()
          : control === 'start'
            ? m.settings_system_proxy_system_service_ctrl_start()
            : null,
    hint: showRestart
      ? m.settings_system_proxy_system_service_ctrl_fallback_unavailable()
      : isInstalled && view.coreHost === 'service'
        ? m.settings_system_proxy_system_service_ctrl_uninstall_blocked_hosting()
        : null,
    showRestart,
    installDisabled,
    controlDisabled,
    installPending: current === 'install' || current === 'uninstall',
    controlPending: current === 'start' || current === 'stop',
    restartPending: current === 'restart',
    isBusy,
    handleInstall: () => {
      if (!installDisabled) run(isInstalled ? 'uninstall' : 'install');
    },
    handleControl: () => {
      if (!controlDisabled && control) run(control);
    },
    handleRestart: () => {
      if (!controlDisabled && showRestart) run('restart');
    },
  };
};
