import { useSetting, type UpdateSource } from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { SwitchItem } from '@chimera/ui/switch';
import { Tooltip, TooltipContent, TooltipTrigger } from '@chimera/ui/tooltip';
import { move } from '@dnd-kit/helpers';
import { DragDropProvider } from '@dnd-kit/react';
import { useSortable } from '@dnd-kit/react/sortable';
import ArrowDownwardRounded from '~icons/material-symbols/arrow-downward-rounded';
import ArrowUpwardRounded from '~icons/material-symbols/arrow-upward-rounded';
import DnsRounded from '~icons/material-symbols/dns-rounded';
import { useState } from 'react';
import { useChimeraUpdate } from '@/components/providers/chimera-update-provider';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { WHOLE_ITEM_DRAG_SENSORS } from '@/utils/dnd-sensors';
import { message } from '@/utils/notification';
import {
  SettingsCard,
  SettingsCardContent,
} from '../../../_modules/settings-card';
import AboutCardHeader from './about-card-header';
import {
  DEFAULT_UPDATE_SOURCES,
  moveUpdateSource,
  UPDATE_SOURCES as SOURCES,
  toggleUpdateSource,
} from './update-policy';

const SOURCE_HOSTS: Record<UpdateSource, string> = {
  chimera: 'gh-proxy.com',
  github: 'github.com',
  ghfast: 'ghfast.top',
  sourceforge: 'downloads.sourceforge.net',
};

function SortableSource({
  source,
  index,
  label,
  disabled,
  onToggle,
  count,
  onMove,
}: {
  source: UpdateSource;
  index: number;
  label: string;
  disabled: boolean;
  onToggle: (checked: boolean) => void;
  count: number;
  onMove: (offset: -1 | 1) => void;
}) {
  const { ref, isDragging } = useSortable({
    id: source,
    index,
    disabled,
  });

  return (
    <Tooltip delayDuration={600}>
      <TooltipTrigger asChild>
        <div
          ref={ref}
          tabIndex={disabled ? -1 : 0}
          aria-label={`${m.update_sources_reorder()} ${label}`}
          className={`bg-surface-variant/30 dark:bg-surface-variant/10 flex min-h-16 items-center gap-2 rounded-[20px] p-4 ${disabled ? '' : 'cursor-grab'} ${isDragging ? 'opacity-60' : ''}`}
          data-slot="about-package-source-item"
          data-source={source}
        >
          <div className="flex min-w-0 flex-1 flex-col gap-0.5">
            <span className="truncate text-sm">{label}</span>
            <span className="text-on-surface-variant truncate text-xs">
              {SOURCE_HOSTS[source]} · {index + 1}
            </span>
          </div>
          <Button
            icon
            aria-label={m.settings_about_update_source_move_up({
              source: label,
            })}
            disabled={disabled || index === 0}
            onClick={() => onMove(-1)}
          >
            <ArrowUpwardRounded />
          </Button>
          <Button
            icon
            aria-label={m.settings_about_update_source_move_down({
              source: label,
            })}
            disabled={disabled || index === count - 1}
            onClick={() => onMove(1)}
          >
            <ArrowDownwardRounded />
          </Button>
          <SwitchItem
            className="h-auto w-auto shrink-0 bg-transparent p-0 dark:bg-transparent"
            checked
            aria-label={label}
            disabled={disabled}
            onCheckedChange={onToggle}
          />
        </div>
      </TooltipTrigger>

      <TooltipContent>{m.update_sources_reorder()}</TooltipContent>
    </Tooltip>
  );
}

function FixedSource({
  source,
  label,
  disabled,
  onToggle,
}: {
  source: UpdateSource;
  label: string;
  disabled: boolean;
  onToggle: (checked: boolean) => void;
}) {
  return (
    <div
      className="bg-surface-variant/30 dark:bg-surface-variant/10 flex min-h-16 items-center gap-2 rounded-[20px] p-4"
      data-slot="about-package-source-item"
      data-source={source}
    >
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate text-sm">{label}</span>
        <span className="text-on-surface-variant truncate text-xs">
          {SOURCE_HOSTS[source]}
        </span>
      </div>
      <SwitchItem
        className="h-auto w-auto shrink-0 bg-transparent p-0 dark:bg-transparent"
        checked={false}
        aria-label={label}
        disabled={disabled}
        onCheckedChange={onToggle}
      />
    </div>
  );
}

export default function UpdateSourceSelector() {
  return <UpdateSourceSelectorControls />;
}

function UpdateSourceSelectorControls() {
  const { value, upsert, isPending, refetch } = useSetting('update_sources');
  const { isBusy, isSupported, isLoading, loadError } = useChimeraUpdate();
  const [isSaving, setIsSaving] = useState(false);
  const isDisabled =
    !isSupported ||
    isLoading ||
    Boolean(loadError) ||
    !value ||
    isPending ||
    isSaving ||
    isBusy;
  const enabledSources: UpdateSource[] = value?.length
    ? value
    : DEFAULT_UPDATE_SOURCES;
  const saveSources = useLockFn(async (sources: UpdateSource[]) => {
    if (
      isDisabled ||
      !sources.length ||
      new Set(sources).size !== sources.length
    ) {
      return;
    }
    setIsSaving(true);
    try {
      await upsert(sources);
      await refetch();
    } catch (error) {
      message(formatError(error), { kind: 'error' });
    } finally {
      setIsSaving(false);
    }
  });

  const toggleSource = async (source: UpdateSource, checked: boolean) => {
    if (isDisabled) return;

    const next = toggleUpdateSource(enabledSources, source, checked);
    if (next !== enabledSources) await saveSources(next);
  };

  const labels: Record<UpdateSource, string> = {
    chimera: m.settings_about_update_source_chimera(),
    github: m.settings_about_update_source_github(),
    ghfast: m.settings_about_update_source_ghfast(),
    sourceforge: m.settings_about_update_source_sourceforge(),
  };

  return (
    <SettingsCard data-slot="about-package-source-card">
      <AboutCardHeader icon={DnsRounded}>
        {m.settings_about_update_sources()}
      </AboutCardHeader>
      <SettingsCardContent className="gap-3 pt-2">
        <p className="text-on-surface-variant text-sm">
          {m.settings_about_update_sources_description()}
        </p>
        <DragDropProvider
          sensors={WHOLE_ITEM_DRAG_SENSORS}
          onDragEnd={async (event) => {
            if (isDisabled || event.canceled) return;
            const next = move(enabledSources, event);
            if (
              next.some((source, index) => source !== enabledSources[index])
            ) {
              await saveSources(next);
            }
          }}
        >
          <div className="flex flex-col gap-3">
            {enabledSources.map((source, index) => (
              <SortableSource
                key={source}
                source={source}
                index={index}
                label={labels[source]}
                count={enabledSources.length}
                onMove={(offset) => {
                  const next = moveUpdateSource(enabledSources, index, offset);
                  if (next !== enabledSources) void saveSources(next);
                }}
                disabled={isDisabled || enabledSources.length === 1}
                onToggle={(checked) => toggleSource(source, checked)}
              />
            ))}
            {SOURCES.filter((source) => !enabledSources.includes(source)).map(
              (source) => (
                <FixedSource
                  key={source}
                  source={source}
                  label={labels[source]}
                  disabled={isDisabled}
                  onToggle={(checked) => toggleSource(source, checked)}
                />
              ),
            )}
          </div>
        </DragDropProvider>
      </SettingsCardContent>
    </SettingsCard>
  );
}
