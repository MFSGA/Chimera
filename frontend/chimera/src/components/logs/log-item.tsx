import { type ClashLog } from '@chimera/interface';
import { cn } from '@chimera/ui';
import { Box, type SxProps, type Theme } from '@mui/material';

const colorMapping: Record<string, SxProps<Theme>> = {
  debug: (theme) => ({
    color: theme.vars.palette.text.secondary,
  }),
  error: (theme) => ({
    color: theme.vars.palette.error.main,
  }),
  err: (theme) => ({
    color: theme.vars.palette.error.main,
  }),
  warning: (theme) => ({
    color: theme.vars.palette.warning.main,
  }),
  warn: (theme) => ({
    color: theme.vars.palette.warning.main,
  }),
  info: (theme) => ({
    color: theme.vars.palette.info.main,
  }),
  inf: (theme) => ({
    color: theme.vars.palette.info.main,
  }),
};

export const LogItem = ({
  value,
  className,
}: {
  value: ClashLog;
  className?: string;
}) => {
  return (
    <div
      className={cn('w-full p-4 pt-2 pb-0 font-mono select-text', className)}
    >
      <div className="flex gap-2">
        <span className="font-thin">{value.time}</span>

        <Box
          component="span"
          className="inline-block font-semibold uppercase"
          sx={colorMapping[value.type]}
        >
          {value.type}
        </Box>
      </div>

      <div className="pb-2 [overflow-wrap:anywhere] whitespace-pre-wrap">
        {value.payload}
      </div>
    </div>
  );
};

export default LogItem;
