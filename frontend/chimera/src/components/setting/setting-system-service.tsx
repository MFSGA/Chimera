import { useCoreActorStatus, useCoreStatus } from '@chimera/interface';
import { BaseCard, SwitchItem } from '@chimera/ui';
import {
  Button,
  List,
  ListItem,
  ListItemText,
  Typography,
} from '@mui/material';
import { useMemoizedFn } from 'ahooks';
import { useTransition } from 'react';
import {
  getRoutedCoreHostLabel,
  getRoutedCoreStatusMessage,
} from '@/features/dashboard/core-service-status';
import {
  getAppCoreStatusLabel,
  getServiceCoreTypeLabel,
} from '@/features/system-service/system-service-display';
import { useSystemServiceActions } from '@/features/system-service/use-system-service-actions';
import { useSystemServiceMode } from '@/features/system-service/use-system-service-mode';
import * as m from '@/paraglide/messages';
import {
  ServerManualPromptDialogWrapper,
  useServerManualPromptDialog,
} from './modules/service-manual-prompt-dialog';

export const SettingSystemService = () => {
  const actorStatusQuery = useCoreActorStatus();
  const coreStatusQuery = useCoreStatus({ enabled: !actorStatusQuery.data });
  const promptDialog = useServerManualPromptDialog();
  const actions = useSystemServiceActions(promptDialog.show);
  const { query } = actions;
  const serviceMode = useSystemServiceMode();

  const isDisabled = serviceMode.isDisabled;

  const [refreshPending, startRefresh] = useTransition();
  const handleRefreshClick = useMemoizedFn(() => {
    startRefresh(async () => {
      await Promise.all([
        query.refetch(),
        actions.refreshSettings(),
        coreStatusQuery.refetch(),
        actorStatusQuery.refetch(),
      ]);
    });
  });

  const serviceServer = query.data?.server;
  const runtimeInfos = serviceServer?.runtime_infos;
  const serviceCoreInfos = serviceServer?.core_infos;

  const actorStatus = actorStatusQuery.data;
  const currentCoreStatus = actorStatus
    ? getRoutedCoreStatusMessage(actorStatus)
    : getAppCoreStatusLabel(coreStatusQuery.data?.status);
  const currentRunType = actorStatus
    ? getRoutedCoreHostLabel(actorStatus)
    : (coreStatusQuery.data?.type ?? m.common_unknown());
  const serviceCoreType = getServiceCoreTypeLabel(serviceCoreInfos?.type);

  const currentCoreChangedAt =
    actorStatus?.state_changed_at ?? coreStatusQuery.data?.startAt;
  const serviceCoreChangedAt = serviceCoreInfos?.state_changed_at;

  return (
    <BaseCard label={m.settings_system_proxy_system_service_ctrl_label()}>
      <ServerManualPromptDialogWrapper />
      <List disablePadding>
        <SwitchItem
          label={m.settings_system_proxy_service_mode_label()}
          disabled={isDisabled}
          checked={serviceMode.value}
          onChange={serviceMode.toggle}
        />

        {isDisabled && (
          <ListItem sx={{ pl: 0, pr: 0 }}>
            <Typography>
              {serviceMode.hint ??
                m.settings_system_proxy_service_mode_description()}
            </Typography>
          </ListItem>
        )}

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.common_current_status() + ': ' + actions.statusLabel}
            secondary={actions.hint}
          />
          <div className="flex gap-2">
            {actions.showRestart && (
              <Button
                variant="contained"
                loading={actions.restartPending}
                disabled={actions.controlDisabled || refreshPending}
                onClick={actions.handleRestart}
              >
                {m.settings_system_proxy_system_service_ctrl_action_restart()}
              </Button>
            )}
            {actions.controlLabel && (
              <Button
                variant="contained"
                loading={actions.controlPending}
                disabled={actions.controlDisabled || refreshPending}
                onClick={actions.handleControl}
              >
                {actions.controlLabel}
              </Button>
            )}
            {actions.installLabel && (
              <Button
                variant="contained"
                loading={actions.installPending}
                disabled={actions.installDisabled || refreshPending}
                onClick={actions.handleInstall}
              >
                {actions.installLabel}
              </Button>
            )}
            <Button
              variant="contained"
              onClick={handleRefreshClick}
              loading={refreshPending}
              disabled={actions.isBusy || refreshPending}
            >
              {m.common_refresh()}
            </Button>

            {import.meta.env.DEV && (
              <Button
                variant="contained"
                onClick={() => promptDialog.show('install')}
              >
                {'Prompt'}
              </Button>
            )}
          </div>
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_service_name_label()}
            secondary={query.data?.name || m.common_unknown()}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_service_version_label()}
            secondary={query.data?.version || m.common_unknown()}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_server_version_label()}
            secondary={serviceServer?.version || m.common_unknown()}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_app_core_status_label()}
            secondary={currentCoreStatus}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_run_type_label()}
            secondary={currentRunType}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_core_type_label()}
            secondary={serviceCoreType}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_core_config_path_label()}
            secondary={serviceCoreInfos?.config_path || m.common_unknown()}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_app_core_state_changed_at_label()}
            secondary={
              currentCoreChangedAt
                ? new Date(currentCoreChangedAt).toLocaleString()
                : m.common_unknown()
            }
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_service_core_state_changed_at_label()}
            secondary={
              serviceCoreChangedAt
                ? new Date(serviceCoreChangedAt).toLocaleString()
                : m.common_unknown()
            }
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_service_config_dir_label()}
            secondary={runtimeInfos?.service_config_dir || m.common_unknown()}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_service_data_dir_label()}
            secondary={runtimeInfos?.service_data_dir || m.common_unknown()}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_bound_config_dir_label()}
            secondary={runtimeInfos?.nyanpasu_config_dir || m.common_unknown()}
          />
        </ListItem>

        <ListItem sx={{ pl: 0, pr: 0 }}>
          <ListItemText
            primary={m.settings_bound_data_dir_label()}
            secondary={runtimeInfos?.nyanpasu_data_dir || m.common_unknown()}
          />
        </ListItem>
      </List>
    </BaseCard>
  );
};

export default SettingSystemService;
