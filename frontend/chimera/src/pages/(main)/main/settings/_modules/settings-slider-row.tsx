import { Slider } from '@chimera/ui/slider';
import { useEffect, useRef, useState } from 'react';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

export function SettingsSliderRow({
  label,
  committedValue,
  min = 1,
  max,
  step = 1,
  unit,
  onCommit,
  disabled = false,
}: {
  label: string;
  committedValue: number;
  min?: number;
  max: number;
  step?: number;
  unit?: string;
  onCommit: (value: number) => Promise<unknown>;
  disabled?: boolean;
}) {
  const [cachedValue, setCachedValue] = useState(committedValue);
  const [saving, setSaving] = useState(false);
  const pending = useRef(false);
  const committed = useRef(committedValue);
  committed.current = committedValue;

  // sync the cached value with the committed value
  useEffect(() => {
    setCachedValue(committedValue);
  }, [committedValue]);

  return (
    <>
      <div className="flex items-center justify-between">
        <span>{label}</span>

        <span>
          {cachedValue}
          {unit}
        </span>
      </div>

      <Slider
        aria-label={label}
        disabled={disabled || saving}
        value={cachedValue}
        min={min}
        max={max}
        step={step}
        onValueChange={(value) => {
          setCachedValue(value);
        }}
        onValueCommit={(value) => {
          if (disabled || pending.current || value === committedValue) return;
          pending.current = true;
          setSaving(true);
          void onCommit(value)
            .catch(async (error) => {
              setCachedValue(committed.current);
              await message(formatError(error), { kind: 'error' });
            })
            .finally(() => {
              pending.current = false;
              setSaving(false);
            });
        }}
      />
    </>
  );
}
