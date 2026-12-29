import { useSetting } from '@chimera/interface';
import { useToast } from '@chimera/ui/toast';
import { m } from '@/paraglide/messages';
import { formatError } from '@/utils';
import { byteUnitLabel } from '@/utils/information-unit';
import { LogLimitRow } from './log-limit-row';

const DEFAULT_LOG_FILES = 7;
const DEFAULT_LOG_FILE_SIZE = 10;

export default function LogFileConfig() {
  const files = useSetting('max_log_files');
  const size = useSetting('max_log_file_size');
  const toast = useToast();
  const reportError = (error: unknown) => {
    toast.show({ message: formatError(error), tone: 'error' });
  };

  return (
    <div data-slot="log-file-config-card">
      <div data-slot="log-file-config-card-content" className="flex flex-col">
        <LogLimitRow
          label={m.settings_chimera_max_log_files_label()}
          value={files.value ?? DEFAULT_LOG_FILES}
          defaultValue={DEFAULT_LOG_FILES}
          min={1}
          max={365}
          presets={[3, DEFAULT_LOG_FILES, 14, 30]}
          disabled={files.value == null || files.isPending}
          onCommit={(value) => void files.upsert(value).catch(reportError)}
        />

        <LogLimitRow
          label={m.settings_chimera_max_log_file_size_label()}
          value={size.value ?? DEFAULT_LOG_FILE_SIZE}
          defaultValue={DEFAULT_LOG_FILE_SIZE}
          min={1}
          max={1024}
          presets={[5, DEFAULT_LOG_FILE_SIZE, 20, 50, 100]}
          unit={byteUnitLabel('MiB')}
          disabled={size.value == null || size.isPending}
          onCommit={(value) => void size.upsert(value).catch(reportError)}
        />
      </div>
    </div>
  );
}
