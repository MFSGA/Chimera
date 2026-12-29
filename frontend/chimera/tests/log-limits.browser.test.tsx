import '@/assets/styles/tailwind.css';
import { ToastProvider } from '@chimera/ui/toast';
import { useState } from 'react';
import { expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import { page, userEvent } from 'vitest/browser';
import { m } from '@/paraglide/messages';
import { byteUnitLabel } from '@/utils/information-unit';
import CoreLogStorageConfig from '../src/pages/(main)/main/settings/chimera/logs/_modules/core-log-storage-config';
import LogFileConfig from '../src/pages/(main)/main/settings/chimera/logs/_modules/log-file-config';

const save = vi.hoisted(() => vi.fn());
vi.mock('@chimera/interface', () => ({
  useSetting: (key: string) => {
    const defaults: Record<string, unknown> = {
      core_logs: {
        shard_size_mib: 16,
        max_size_mib: 64,
        compression: 'trained',
      },
      max_log_files: 7,
      max_log_file_size: 10,
    };
    const [value, setValue] = useState(defaults[key]);

    return {
      value,
      isPending: false,
      upsert: async (next: unknown) => {
        await save(key, next);
        setValue(next);
      },
    };
  },
}));

test('an arbitrary shard raises the minimum, preserves compression and disables smaller budgets', async () => {
  save.mockClear();
  await render(
    <ToastProvider>
      <CoreLogStorageConfig />
    </ToastProvider>,
  );

  const shard = page.getByRole('combobox', {
    name: m.settings_clash_settings_core_log_shard_size_label(),
  });
  const budget = page.getByRole('combobox', {
    name: m.settings_clash_settings_core_log_max_size_label(),
  });
  const compression = page.getByRole('combobox', {
    name: m.settings_clash_settings_core_log_compression_label(),
  });
  await expect
    .element(compression)
    .toHaveTextContent(
      m.settings_clash_settings_core_log_compression_trained(),
    );
  const unit = byteUnitLabel('MiB');
  await shard.fill('45');
  await userEvent.keyboard('{Enter}');
  await expect.element(budget).toHaveValue('90');
  expect(save).toHaveBeenCalledWith('core_logs', {
    shard_size_mib: 45,
    max_size_mib: 90,
    compression: 'trained',
  });
  await expect
    .element(page.getByText(m.settings_logs_min_budget({ min: '90 ' + unit })))
    .toBeVisible();

  await compression.click();
  await expect
    .element(
      page.getByRole('option', {
        name: m.settings_clash_settings_core_log_compression_trained(),
      }),
    )
    .toBeVisible();
  await userEvent.keyboard('{Escape}');
  await expect
    .element(compression)
    .toHaveTextContent(
      m.settings_clash_settings_core_log_compression_trained(),
    );
  await budget.click();
  await expect
    .element(page.getByRole('option', { name: /^64 / }))
    .toBeDisabled();
  await budget.fill('89');
  await userEvent.keyboard('{Enter}');
  await expect.element(budget).toHaveAttribute('aria-invalid', 'true');
  expect(save).toHaveBeenCalledTimes(1);
  await budget.fill('4096');
  await userEvent.keyboard('{Enter}');
  expect(save).toHaveBeenLastCalledWith('core_logs', {
    shard_size_mib: 45,
    max_size_mib: 4096,
    compression: 'trained',
  });
  await shard.fill('256');
  await userEvent.keyboard('{Enter}');
  expect(save).toHaveBeenLastCalledWith('core_logs', {
    shard_size_mib: 256,
    max_size_mib: 4096,
    compression: 'trained',
  });
});

test('a larger core log shard expands the budget atomically and a smaller shard keeps it', async () => {
  save.mockClear();
  await render(
    <ToastProvider>
      <CoreLogStorageConfig />
    </ToastProvider>,
  );

  const shard = page.getByRole('combobox', {
    name: m.settings_clash_settings_core_log_shard_size_label(),
  });
  const budget = page.getByRole('combobox', {
    name: m.settings_clash_settings_core_log_max_size_label(),
  });
  await shard.fill('48');
  await userEvent.keyboard('{Enter}');
  await expect.element(budget).toHaveValue('96');
  await budget.fill('128');
  await userEvent.keyboard('{Enter}');
  await expect.element(budget).toHaveValue('128');
  await shard.fill('16');
  await userEvent.keyboard('{Enter}');
  await expect.element(shard).toHaveValue('16');
  await expect.element(budget).toHaveValue('128');
  expect(save.mock.calls).toEqual([
    [
      'core_logs',
      { shard_size_mib: 48, max_size_mib: 96, compression: 'trained' },
    ],
    [
      'core_logs',
      { shard_size_mib: 48, max_size_mib: 128, compression: 'trained' },
    ],
    [
      'core_logs',
      { shard_size_mib: 16, max_size_mib: 128, compression: 'trained' },
    ],
  ]);
});

test('app log limits save the widened maxima and restore invalid drafts with a toast', async () => {
  save.mockClear();
  await render(
    <ToastProvider>
      <LogFileConfig />
    </ToastProvider>,
  );
  const files = page.getByRole('combobox', {
    name: m.settings_chimera_max_log_files_label(),
  });
  const size = page.getByRole('combobox', {
    name: m.settings_chimera_max_log_file_size_label(),
  });
  await files.fill('365');
  await userEvent.keyboard('{Tab}');
  await size.fill('1024');
  await userEvent.keyboard('{Enter}');
  await files.fill('366');
  await userEvent.keyboard('{Tab}');
  await expect.element(files).toHaveValue('365');
  await expect
    .element(
      page.getByText(
        m.settings_logs_reverted({
          value: '365',
          reason: m.settings_logs_range_error({ min: 1, max: '365' }),
        }),
      ),
    )
    .toBeVisible();
  await size.fill('0');
  await userEvent.keyboard('{Enter}');
  await expect.element(size).toHaveAttribute('aria-invalid', 'true');
  expect(save.mock.calls).toEqual([
    ['max_log_files', 365],
    ['max_log_file_size', 1024],
  ]);
});

test('a rejected log size change shows the error and keeps the saved value', async () => {
  save.mockReset().mockRejectedValueOnce(new Error('Could not save log size'));
  await render(
    <ToastProvider>
      <LogFileConfig />
    </ToastProvider>,
  );
  const size = page.getByRole('combobox', {
    name: m.settings_chimera_max_log_file_size_label(),
  });
  await size.fill('50');
  await userEvent.keyboard('{Enter}');
  const alert = page.getByRole('alert');
  await expect.element(alert).toBeVisible();
  await expect
    .element(alert)
    .toHaveTextContent('Error: Could not save log size');
  await expect.element(size).toHaveValue('10');
  expect(save.mock.calls).toEqual([['max_log_file_size', 50]]);
});
