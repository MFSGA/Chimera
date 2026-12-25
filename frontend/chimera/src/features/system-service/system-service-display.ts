import type {
  CoreState,
  CoreType,
  ServiceBusyPhase,
  ServiceView,
} from '@chimera/interface';
import * as m from '@/paraglide/messages';

const getBusyStatusLabel = (busy: ServiceBusyPhase | null) => {
  switch (busy) {
    case 'installing':
      return m.settings_system_proxy_system_service_ctrl_status_installing();
    case 'starting_daemon':
      return m.settings_system_proxy_system_service_ctrl_status_starting();
    case 'restarting':
      return m.settings_system_proxy_system_service_ctrl_status_restarting();
    case 'uninstalling':
      return m.settings_system_proxy_system_service_ctrl_status_uninstalling();
    default:
      return m.settings_system_proxy_system_service_ctrl_status_checking();
  }
};

export function getSystemServiceStatusLabel(view: ServiceView): string {
  switch (view.kind) {
    case 'loading':
      return m.settings_system_proxy_system_service_ctrl_status_checking();
    case 'busy':
      return getBusyStatusLabel(view.busy);
    case 'not_installed':
      return m.settings_system_proxy_system_service_ctrl_status_not_installed();
    case 'stopped':
      return m.settings_system_proxy_system_service_ctrl_status_stopped();
    case 'ready':
      return m.settings_system_proxy_system_service_ctrl_status_running();
    case 'incompatible':
      return view.serviceVersion && !view.requiredVersion
        ? m.settings_system_proxy_system_service_ctrl_status_unverified()
        : m.settings_system_proxy_system_service_ctrl_status_needs_update();
    case 'exhausted':
      return m.settings_system_proxy_system_service_ctrl_status_exhausted();
    case 'unknown':
      return m.settings_system_proxy_system_service_ctrl_status_unknown();
  }
}

export function getAppCoreStatusLabel(status?: CoreState): string {
  if (!status) return m.common_unknown();
  if (status === 'Running') return m.dashboard_widget_core_status_running();

  const stoppedReason = status.Stopped?.trim();
  return stoppedReason
    ? m.dashboard_widget_core_stopped_with_message({ message: stoppedReason })
    : m.dashboard_widget_core_status_stopped();
}

export function getServiceCoreTypeLabel(type?: CoreType | null): string {
  if (!type) return m.common_unknown();
  return typeof type === 'string' ? type : type.clash;
}
