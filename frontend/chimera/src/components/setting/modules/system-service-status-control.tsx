import { LoadingButton } from '@chimera/ui';
import { Button, ListItem, ListItemText } from '@mui/material';
import { useSystemServiceActions } from '@/features/system-service/use-system-service-actions';
import * as m from '@/paraglide/messages';
import { useServerManualPromptDialog } from './service-manual-prompt-dialog';

export const ServiceStatusControl = () => {
  const promptDialog = useServerManualPromptDialog();
  const actions = useSystemServiceActions(promptDialog.show);

  return (
    <ListItem sx={{ pl: 0, pr: 0 }}>
      <ListItemText
        primary={m.common_current_status() + ': ' + actions.statusLabel}
        secondary={actions.hint}
      />

      <div className="flex gap-2">
        {actions.showRestart && (
          <LoadingButton
            variant="contained"
            loading={actions.restartPending}
            disabled={actions.controlDisabled}
            onClick={actions.handleRestart}
          >
            {m.settings_system_proxy_system_service_ctrl_action_restart()}
          </LoadingButton>
        )}
        {actions.controlLabel && (
          <LoadingButton
            variant="contained"
            loading={actions.controlPending}
            disabled={actions.controlDisabled}
            onClick={actions.handleControl}
          >
            {actions.controlLabel}
          </LoadingButton>
        )}
        {actions.installLabel && (
          <LoadingButton
            variant="contained"
            loading={actions.installPending}
            disabled={actions.installDisabled}
            onClick={actions.handleInstall}
          >
            {actions.installLabel}
          </LoadingButton>
        )}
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
  );
};
