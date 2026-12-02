import {
  useSetting,
  type CoreLogCompression,
  type CoreLogSettings,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@chimera/ui/dropdown-menu';
import ArrowForwardIosRounded from '~icons/material-symbols/arrow-forward-ios-rounded';
import { useRef, useState } from 'react';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { byteUnitLabel } from '@/utils/information-unit';
import { message } from '@/utils/notification';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
  SettingsCard,
  SettingsCardContent,
} from '../../../_modules/settings-card';
import { SettingsSliderRow } from '../../../_modules/settings-slider-row';
import { coreLogShardPatch } from './core-log-policy';

// MiB, the bounds `CoreLogSettings::validate` accepts: a shard of at least
// 4 MiB, and a budget that holds at least two shards.
const MIN_SHARD_SIZE = 4;
const MAX_SHARD_SIZE = 64;
const SHARD_SIZE_STEP = 4;
const MAX_BUDGET = 1024;
const BUDGET_STEP = 8;

// `CoreLogSettings::default`, only shown before the config has loaded.
const DEFAULT_SETTINGS = {
  shard_size_mib: 16,
  max_size_mib: 64,
  compression: 'preset',
} as const satisfies Required<CoreLogSettings>;

export default function CoreLogStorageConfig() {
  const { value, upsert, isPending, refetch } = useSetting('core_logs');
  const [saving, setSaving] = useState(false);
  const pending = useRef(false);
  const disabled = !value || isPending || saving;

  const settings = { ...DEFAULT_SETTINGS, ...value };

  const compressionMessages = {
    none: m.settings_clash_settings_core_log_compression_none(),
    preset: m.settings_clash_settings_core_log_compression_preset(),
    trained: m.settings_clash_settings_core_log_compression_trained(),
  } satisfies Record<CoreLogCompression, string>;

  // The owner replaces this settings object as a whole. Do not issue two
  // overlapping patches built from the same stale snapshot.
  const commit = async (change: Partial<CoreLogSettings>) => {
    if (!value || pending.current || isPending) {
      throw new Error(m.common_loading());
    }
    pending.current = true;
    setSaving(true);
    try {
      await upsert({ ...settings, ...change });
      await refetch();
    } finally {
      pending.current = false;
      setSaving(false);
    }
  };
  const handleShardSizeCommit = (shardSize: number) =>
    commit(coreLogShardPatch(settings.max_size_mib, shardSize));
  const handleBudgetCommit = (budget: number) =>
    commit({ max_size_mib: budget });
  const handleCompressionChange = useLockFn(
    async (compression: CoreLogCompression) => {
      try {
        await commit({ compression });
      } catch (error) {
        await message(formatError(error), { kind: 'error' });
      }
    },
  );

  return (
    <>
      <SettingsCard data-slot="core-log-storage-config-card">
        <SettingsCardContent
          data-slot="core-log-storage-config-card-content"
          className="gap-4"
        >
          <SettingsSliderRow
            label={m.settings_clash_settings_core_log_shard_size_label()}
            committedValue={settings.shard_size_mib}
            min={MIN_SHARD_SIZE}
            max={Math.max(MAX_SHARD_SIZE, settings.shard_size_mib)}
            step={SHARD_SIZE_STEP}
            unit={` ${byteUnitLabel('MiB')}`}
            disabled={disabled}
            onCommit={handleShardSizeCommit}
          />

          <SettingsSliderRow
            label={m.settings_clash_settings_core_log_max_size_label()}
            committedValue={settings.max_size_mib}
            min={settings.shard_size_mib * 2}
            max={Math.max(
              MAX_BUDGET,
              settings.max_size_mib,
              settings.shard_size_mib * 2,
            )}
            step={BUDGET_STEP}
            unit={` ${byteUnitLabel('MiB')}`}
            disabled={disabled}
            onCommit={handleBudgetCommit}
          />
        </SettingsCardContent>
      </SettingsCard>

      <SettingsCard data-slot="core-log-compression-selector">
        <DropdownMenu align="end">
          <DropdownMenuTrigger asChild>
            <SettingsCardContent
              data-slot="core-log-compression-selector-trigger"
              asChild
            >
              <Button
                disabled={disabled}
                className="text-on-surface! h-auto w-full rounded-none px-5 text-left text-base"
              >
                <ItemContainer>
                  <ItemLabel>
                    <ItemLabelText>
                      {m.settings_clash_settings_core_log_compression_label()}
                    </ItemLabelText>

                    <ItemLabelDescription>
                      {compressionMessages[settings.compression]}
                    </ItemLabelDescription>
                  </ItemLabel>

                  <ArrowForwardIosRounded />
                </ItemContainer>
              </Button>
            </SettingsCardContent>
          </DropdownMenuTrigger>

          <DropdownMenuContent sideOffset={-16} alignOffset={16}>
            {Object.entries(compressionMessages).map(([key, message]) => (
              <DropdownMenuCheckboxItem
                disabled={disabled}
                checked={settings.compression === key}
                key={key}
                onSelect={() =>
                  handleCompressionChange(key as CoreLogCompression)
                }
              >
                {message}
              </DropdownMenuCheckboxItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      </SettingsCard>
    </>
  );
}
