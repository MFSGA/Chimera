import '@/assets/styles/tailwind.css';
import { ToastProvider } from '@chimera/ui/toast';
import { useState } from 'react';
import { expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import { page, userEvent } from 'vitest/browser';
import { m } from '@/paraglide/messages';
import LogFileConfig from '../src/pages/(main)/main/settings/chimera/logs/_modules/log-file-config';

const save = vi.hoisted(() => vi.fn());
vi.mock('@chimera/interface', () => ({
  useSetting: (key: string) => {
    const defaults: Record<string, unknown> = {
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
