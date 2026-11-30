import { LauncherMenuChipButton } from '@chimera/ui/launcher-menu';
import { NumberStepper } from '@chimera/ui/number-stepper';
import { Switch } from '@chimera/ui/switch';
import SwapHorizRounded from '~icons/material-symbols/swap-horiz-rounded';
import { useId } from 'react';
import * as m from '@/paraglide/messages';
import { ConfigRow } from './widget-config-row';
import { WidgetOptionSelect } from './widget-reference-fields';

/** A labelled switch row for a boolean widget option. */
export function ConfigToggle({
  label,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  checked: boolean;
  disabled: boolean;
  onChange: (value: boolean) => void;
}) {
  const id = useId();

  return (
    <div
      className="flex items-center justify-between gap-3"
      data-slot="widget-config-toggle"
    >
      <label htmlFor={id} className="text-sm">
        {label}
      </label>
      <Switch
        id={id}
        checked={checked}
        disabled={disabled}
        onCheckedChange={onChange}
      />
    </div>
  );
}

/**
 * A labelled choice. Two-way choices flip in place; longer lists use the
 * shared select so every widget form has one control pattern.
 */
export function ConfigChoice<T extends string>({
  field,
  label,
  value,
  options,
  disabled,
  onChange,
}: {
  field?: string;
  label: string;
  value: T;
  options: { value: T; label: string; disabled?: boolean }[];
  disabled: boolean;
  onChange: (value: T) => void;
}) {
  const selected = options.find((option) => option.value === value);
  const other = options.find((option) => option.value !== value);

  if (options.length === 2) {
    return (
      <ConfigRow label={label}>
        <LauncherMenuChipButton
          data-slot="widget-config-choice"
          data-config-field={field}
          aria-label={`${label}: ${selected?.label ?? value}`}
          disabled={disabled || !other || other.disabled}
          onClick={() => {
            if (other && !other.disabled) onChange(other.value);
          }}
        >
          <span className="truncate">{selected?.label ?? value}</span>

          <SwapHorizRounded className="size-4 shrink-0" aria-hidden="true" />
        </LauncherMenuChipButton>
      </ConfigRow>
    );
  }

  return (
    <WidgetOptionSelect
      label={label}
      value={value}
      field={field}
      options={options}
      disabled={disabled}
      onChange={(next) => {
        const option = options.find((item) => item.value === next);
        if (option && !option.disabled) onChange(option.value);
      }}
    />
  );
}

/** A bounded integer row backed by the shared number stepper. */
export function ConfigStepper({
  label,
  value,
  range,
  disabled,
  onChange,
}: {
  label: string;
  value: number;
  range: readonly [number, number];
  disabled: boolean;
  onChange: (value: number) => void;
}) {
  return (
    <div data-slot="widget-config-stepper">
      <NumberStepper
        variant="filled"
        layout="inline"
        label={label}
        value={value}
        min={range[0]}
        max={range[1]}
        decrementLabel={`${m.dashboard_widget_config_decrease()} ${label}`}
        incrementLabel={`${m.dashboard_widget_config_increase()} ${label}`}
        disabled={disabled}
        onChange={onChange}
      />
    </div>
  );
}
