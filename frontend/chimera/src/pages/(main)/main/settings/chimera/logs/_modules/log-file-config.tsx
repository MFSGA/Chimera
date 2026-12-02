import { useSetting } from '@chimera/interface';
import * as m from '@/paraglide/messages';
import {
  SettingsCard,
  SettingsCardContent,
} from '../../../_modules/settings-card';
import { SettingsSliderRow } from '../../../_modules/settings-slider-row';

const MAX_LOG_FILES = 7;

export default function LogFileConfig() {
  const files = useSetting('max_log_files');
  return (
    <SettingsCard data-slot="log-file-config-card">
      <SettingsCardContent
        data-slot="log-file-config-card-content"
        className="gap-4"
      >
        <SettingsSliderRow
          label={m.settings_chimera_max_log_files_label()}
          committedValue={files.value ?? 1}
          max={Math.max(MAX_LOG_FILES, files.value ?? 1)}
          disabled={files.value === undefined || files.isPending}
          onCommit={async (value) => {
            await files.upsert(value);
            await files.refetch();
          }}
        />
      </SettingsCardContent>
    </SettingsCard>
  );
}
