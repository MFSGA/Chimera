import {
  isTauri,
  useServiceView,
  useSetting,
  type ServiceViewKind,
} from '@chimera/interface';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';
import { useServiceOperation } from './use-service-operation';

const isSwitchDisabled = (
  kind: ServiceViewKind,
  checked: boolean,
  isDesktop: boolean,
  loading: boolean,
) => {
  if (!isDesktop || kind === 'loading' || loading) return true;
  // Chimera's settings patch cannot confirm and install/start like ref.
  // Allow explicit recovery first, and always allow clearing a saved choice.
  return !checked && kind !== 'ready';
};

export function useSystemServiceMode() {
  const view = useServiceView();
  const serviceMode = useSetting('enable_service_mode');
  const { pending, run } = useServiceOperation(async (next: boolean) => {
    try {
      await serviceMode.upsert(next);
    } catch (error) {
      const label = next
        ? m.settings_system_proxy_system_service_ctrl_failed_enable_mode()
        : m.settings_system_proxy_system_service_ctrl_failed_disable_mode();
      message(`${label}: ${formatError(error)}`, {
        title: m.common_error(),
        kind: 'error',
      });
    }
  }, 'mode');
  const isDesktop = isTauri();
  const loading =
    view.kind === 'busy' ||
    pending ||
    serviceMode.isPending ||
    (!serviceMode.isError && serviceMode.value === undefined);
  const isDisabled =
    serviceMode.isError ||
    isSwitchDisabled(view.kind, view.modeEnabled, isDesktop, loading);
  const getHint = () => {
    if (serviceMode.isError) {
      return m.settings_system_proxy_service_mode_read_failed();
    }
    if (!isDesktop) {
      return m.settings_system_proxy_service_mode_desktop_only_tooltip();
    }
    if (view.kind === 'unknown') {
      return m.settings_system_proxy_service_mode_unknown();
    }
    if (view.kind === 'incompatible') {
      if (view.serviceVersion && view.requiredVersion) {
        return m.settings_system_proxy_service_mode_incompatible({
          current: view.serviceVersion,
          required: view.requiredVersion,
        });
      }
      return view.serviceVersion
        ? m.settings_system_proxy_system_service_ctrl_status_unverified()
        : m.settings_system_proxy_system_service_ctrl_status_needs_update();
    }
    if (
      !view.modeEnabled &&
      (view.kind === 'not_installed' ||
        view.kind === 'stopped' ||
        view.kind === 'exhausted')
    ) {
      return m.settings_system_proxy_service_mode_disabled_tooltip();
    }
    return null;
  };

  return {
    isDisabled,
    hint: getHint(),
    isPending: loading,
    readError: serviceMode.isError,
    value: Boolean(serviceMode.value),
    toggle: () => {
      if (!isDisabled) run(!view.modeEnabled);
    },
  };
}
