import { useSetting } from '@chimera/interface';
import { alpha, BaseCard, SwitchItem } from '@chimera/ui';
import { Box, Button, List, ListItem, Paper, Typography } from '@mui/material';
import { useLockFn } from 'ahooks';
import { useSetAtom } from 'jotai';
import appIcon from '@root/backend/tauri/icons/128x128@2x.png';
import { version } from '@root/package.json';
import { useChimeraUpdate } from '@/components/providers/chimera-update-provider';
import ChimeraUpdatePreferences from '@/components/setting/chimera-update-preferences';
import * as m from '@/paraglide/messages';
import { UpdaterInstanceAtom } from '@/store/updater';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

const AutoCheckUpdate = () => {
  const { value, upsert } = useSetting('enable_auto_check_update');

  return (
    <SwitchItem
      label={m.settings_label_about_auto_check_updates()}
      checked={value ?? true}
      onChange={() => upsert(!value)}
    />
  );
};

export const SettingChimeraVersion = () => {
  const setUpdaterInstance = useSetAtom(UpdaterInstanceAtom);
  const { checkNewVersion, isChecking, isSupported } = useChimeraUpdate();
  const onCheckUpdate = useLockFn(async () => {
    try {
      const update = await checkNewVersion();

      if (update.release) {
        setUpdaterInstance(update);
      } else if (update.phase === 'up_to_date') {
        message(m.settings_label_about_update_no_update(), {
          title: m.common_info(),
          kind: 'info',
        });
      }
    } catch (e) {
      message(
        m.settings_about_update_check_failed() + '\n\n' + formatError(e),
        {
          title: m.common_error(),
          kind: 'error',
        },
      );
    }
  });

  return (
    <BaseCard label={m.settings_label_about()}>
      <List disablePadding>
        <ListItem sx={{ pl: 0, pr: 0 }}>
          <Paper
            elevation={0}
            sx={(theme) => ({
              mt: 1,
              padding: 2,

              backgroundColor: alpha(theme.vars.palette.primary.main, 0.1),
              borderRadius: 6,
              width: '100%',
            })}
          >
            <Box
              sx={{
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                gap: 2,
              }}
            >
              <img
                src={appIcon}
                width={96}
                height={96}
                alt=""
                draggable={false}
              />

              <Typography noWrap sx={{ fontWeight: 700 }}>
                {'Clash Chimera~(∠・ω< )⌒☆'}&nbsp;
              </Typography>

              <Typography>
                <b>{m.settings_label_about_version({ version })}</b>
              </Typography>
            </Box>
          </Paper>
        </ListItem>

        {isSupported && (
          <>
            <div className="mt-1 mb-1">
              <AutoCheckUpdate />
            </div>

            <ListItem sx={{ pl: 0, pr: 0 }}>
              <ChimeraUpdatePreferences />
            </ListItem>

            <ListItem sx={{ pl: 0, pr: 0 }}>
              <Button
                variant="contained"
                size="large"
                loading={isChecking}
                onClick={onCheckUpdate}
                sx={{ width: '100%' }}
              >
                {m.settings_label_about_update()}
              </Button>
            </ListItem>
          </>
        )}
      </List>
    </BaseCard>
  );
};

export default SettingChimeraVersion;
