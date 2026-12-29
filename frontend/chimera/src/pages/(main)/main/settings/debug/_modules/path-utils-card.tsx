import {
  collectLogs,
  migrateConfigDir,
  openAppConfigDir,
  openAppDataDir,
  openCoreDir,
  openLogsDir,
} from '@chimera/interface';
import { Button, type ButtonProps } from '@chimera/ui/button';
import TextMarquee from '@chimera/ui/text-marquee';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

const PathButton = ({
  children,
  action,
  ...props
}: Omit<ButtonProps, 'onClick'> & {
  action: () => Promise<unknown> | unknown;
}) => {
  const handleClick = useLockFn(async () => {
    try {
      await action();
    } catch (error) {
      message(formatError(error), {
        title: m.common_error(),
        kind: 'error',
      });
    }
  });

  return (
    <Button
      {...props}
      variant="raised"
      className="h-18 w-full rounded-3xl px-5 text-left font-bold"
      onClick={() => void handleClick()}
    >
      <TextMarquee>{children}</TextMarquee>
    </Button>
  );
};

export default function PathUtilsCard() {
  const handleMigrateConfigDir = () =>
    migrateConfigDir(m.settings_migrate_config_dir());

  const items = [
    {
      label: m.settings_debug_utils_open_config_directory(),
      action: openAppConfigDir,
    },
    {
      label: m.settings_debug_utils_open_data_directory(),
      action: openAppDataDir,
    },
    {
      label: m.settings_debug_utils_open_core_directory(),
      action: openCoreDir,
    },
    {
      label: m.settings_debug_utils_open_log_directory(),
      action: openLogsDir,
    },
    { label: m.settings_migrate_config_dir(), action: handleMigrateConfigDir },
    {
      label: m.header_help_action_collect_logs(),
      action: collectLogs,
    },
  ];

  return (
    <div className="grid grid-cols-2 gap-2 md:grid-cols-4">
      {items.map(({ label, action }) => (
        <PathButton key={label} action={action}>
          {label}
        </PathButton>
      ))}
    </div>
  );
}
