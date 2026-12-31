import {
  canUpdateCoreVersion,
  ClashCore,
  ClashCoresDetail,
  hasNewerCoreVersion,
  useClashCores,
  type UpdaterSummary,
} from '@chimera/interface';
import { alpha, cleanDeepClickEvent, cn } from '@chimera/ui';
import FiberManualRecord from '@mui/icons-material/FiberManualRecord';
import Update from '@mui/icons-material/Update';
import { Box, Button } from '@mui/material';
import ListItem from '@mui/material/ListItem';
import ListItemButton from '@mui/material/ListItemButton';
import Tooltip from '@mui/material/Tooltip';
import { motion } from 'motion/react';
import { useState } from 'react';
import ClashRs from '@/assets/image/core/clash-rs.png';
import ClashMeta from '@/assets/image/core/clash.meta.png';
import Clash from '@/assets/image/core/clash.png';
import {
  run,
  useCoreUpdateProgress,
} from '@/components/activity/bridges/core-download';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { coreBlockMessage } from '@/utils/core-compatibility';
import { message } from '@/utils/notification';
import parseTraffic from '@/utils/parse-traffic';

export const getImage = (core: ClashCore) => {
  switch (core) {
    case 'mihomo':
    case 'mihomo-alpha': {
      return ClashMeta;
    }

    case 'clash-rs':
    case 'chimera-client':
    case 'chimera-client-alpha':
    case 'clash-rs-alpha': {
      return ClashRs;
    }

    default: {
      return Clash;
    }
  }
};

const CardProgress = ({
  data,
  show,
}: {
  data?: UpdaterSummary;
  show?: boolean;
}) => {
  const { progress, stateLabel } = useCoreUpdateProgress(data, !!show);
  const phase =
    data?.state === 'downloading'
      ? m.settings_about_update_status_downloading()
      : (stateLabel ?? m.settings_clash_core_manager_card_loading());

  return (
    <Box
      component={motion.div}
      className={cn(
        'absolute top-0 left-0 z-10 h-full w-full rounded-2xl backdrop-blur',
        'flex flex-col items-center justify-center gap-2',
      )}
      sx={(theme) => ({
        backgroundColor: alpha(theme.vars.palette.primary.main, 0.3),
      })}
      animate={show ? 'open' : 'closed'}
      initial={{ opacity: 0 }}
      variants={{
        open: {
          opacity: 1,
          display: 'flex',
        },
        closed: {
          opacity: 0,
          transitionEnd: {
            display: 'none',
          },
        },
      }}
    >
      <Box
        className="absolute left-0 h-full rounded-2xl transition-all"
        sx={(theme) => ({
          backgroundColor: alpha(theme.vars.palette.primary.main, 0.3),
          width: `${progress}%`,
        })}
      />

      <div className="truncate capitalize">{phase}</div>

      <div className="truncate">
        {progress.toFixed(0)}%{' '}
        <span>({parseTraffic(data?.downloader.speed || 0)}/s)</span>
      </div>
    </Box>
  );
};

export interface ClashCoreItemProps {
  selected: boolean;
  data: ClashCoresDetail;
  core: ClashCore;
  onClick: (core: ClashCore) => void;
  disabled?: boolean;
}

/**
 * @example
 * <ClashCoreItem
    data={core}
    selected={selected}
    onClick={() => changeClashCore(item.core)}
  />
 *
 * `Design for Clash Core used.`
 *
 * @author keiko233 <i@elaina.moe>
 * @copyright LibNyanpasu org. 2024
 */
export const ClashCoreItem = ({
  selected,
  data,
  core,
  onClick,
  disabled = false,
}: ClashCoreItemProps) => {
  const api = useClashCores();

  const haveNewVersion = hasNewerCoreVersion(
    core,
    data.currentVersion,
    data.latestVersion,
  );
  const canUpdate = canUpdateCoreVersion(
    core,
    data.currentVersion,
    data.latestVersion,
    data.versionReadError,
  );
  const updateActionLabel = data.versionReadError
    ? m.settings_clash_core_manager_card_reinstall_core()
    : m.settings_clash_core_update_tooltip();

  const [downloadState, setDownloadState] = useState(false);

  const [updater, setUpdater] = useState<UpdaterSummary>();

  const handleUpdateCore = async () => {
    try {
      setDownloadState(true);
      setUpdater(undefined);

      await run({ core, api }, setUpdater);

      message(m.settings_clash_core_update_success() + data.name, {
        kind: 'info',
        title: m.common_success(),
      });
    } catch (e) {
      message(m.settings_clash_core_update_failed() + formatError(e), {
        kind: 'error',
        title: m.common_error(),
      });
    } finally {
      setDownloadState(false);
    }
  };

  return (
    <ListItem sx={{ pl: 0, pr: 0 }}>
      <ListItemButton
        className="!relative !p-0"
        sx={(theme) => ({
          borderRadius: '16px',
          backgroundColor: alpha(theme.vars.palette.background.paper, 0.3),

          '&.Mui-selected': {
            backgroundColor: alpha(theme.vars.palette.primary.main, 0.3),
          },
        })}
        selected={selected}
        disabled={disabled}
        onClick={() => {
          if (!disabled && !data.slot?.blocked && !downloadState) {
            onClick(core);
          }
        }}
      >
        <CardProgress data={updater} show={downloadState} />

        <div className="flex w-full items-center gap-2 p-4">
          <img style={{ width: '64px' }} src={getImage(core)} />

          <div className="flex-1">
            <div className="truncate font-bold">
              {data.name}

              {haveNewVersion && (
                <FiberManualRecord
                  sx={(theme) => ({
                    height: 10,
                    fill: theme.vars.palette.success.main,
                  })}
                />
              )}
            </div>

            <div className="truncate text-sm">
              {data.slot?.blocked
                ? coreBlockMessage(data.slot.blocked)
                : data.versionReadError
                  ? m.settings_clash_core_manager_card_version_read_error()
                  : data.currentVersion}
            </div>

            {haveNewVersion && (
              <div className="truncate text-sm">
                {m.settings_clash_core_new_version_label({
                  version: data.latestVersion ?? '',
                })}
              </div>
            )}
          </div>

          {canUpdate && (
            <Tooltip title={updateActionLabel}>
              <Button
                aria-label={updateActionLabel}
                variant="text"
                className="!size-8 !min-w-0"
                loading={downloadState}
                disabled={disabled}
                onClick={(e) => {
                  cleanDeepClickEvent(e);
                  handleUpdateCore();
                }}
              >
                <Update />
              </Button>
            </Tooltip>
          )}
        </div>
      </ListItemButton>
    </ListItem>
  );
};
