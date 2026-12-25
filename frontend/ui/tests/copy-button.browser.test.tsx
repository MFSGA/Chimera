import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import { CopyButton } from '@chimera/ui/copy-button';
import { expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import { page, userEvent } from 'vitest/browser';

test('CopyButton invokes onCopy, transitions copied state, and resets after duration', async () => {
  const onCopy = vi.fn(async () => {});

  await render(
    <CopyButton
      onCopy={onCopy}
      copiedDurationMs={500}
      copyLabel="Copy token"
      copiedLabel="Token copied"
    />,
  );

  const button = page.getByRole('button', { name: 'Copy token' });
  await expect.element(button).toHaveAttribute('data-slot', 'copy-button');
  await expect.element(button).toHaveAttribute('data-copied', 'false');
  await expect.element(button).toHaveAttribute('type', 'button');

  await userEvent.click(button);
  expect(onCopy).toHaveBeenCalledTimes(1);

  const copiedButton = page.getByRole('button', { name: 'Token copied' });
  await expect.element(copiedButton).toHaveAttribute('data-copied', 'true');

  await expect
    .poll(() =>
      document
        .querySelector('[data-slot="copy-button"]')
        ?.getAttribute('data-copied'),
    )
    .toBe('false');
});

test('CopyButton writes value to clipboard and reports errors via onCopyError', async () => {
  const writeText = vi
    .fn<(text: string) => Promise<void>>()
    .mockResolvedValueOnce(undefined)
    .mockRejectedValueOnce(new Error('Clipboard blocked'));
  const onCopyError = vi.fn();

  const originalClipboard = Object.getOwnPropertyDescriptor(
    navigator,
    'clipboard',
  );
  Object.defineProperty(navigator, 'clipboard', {
    configurable: true,
    value: { writeText },
  });

  try {
    await render(
      <CopyButton
        value="127.0.0.1:7890"
        copiedDurationMs={500}
        onCopyError={onCopyError}
      >
        Copy Address
      </CopyButton>,
    );

    const button = page.getByRole('button', { name: 'Copy Address' });
    await userEvent.click(button);
    expect(writeText).toHaveBeenCalledWith('127.0.0.1:7890');
    await expect.element(page.getByRole('status')).toHaveTextContent('Copied');
    await expect.element(button).toHaveAccessibleName('Copy Address');
    await expect
      .poll(() =>
        document
          .querySelector('[data-slot="copy-button"]')
          ?.getAttribute('data-copied'),
      )
      .toBe('false');

    await userEvent.click(button);
    await expect.poll(() => onCopyError.mock.calls.length).toBe(1);
    expect(writeText).toHaveBeenCalledTimes(2);
    expect(onCopyError).toHaveBeenCalledWith(new Error('Clipboard blocked'));
    expect(
      document
        .querySelector('[data-slot="copy-button"]')
        ?.getAttribute('data-copied'),
    ).toBe('false');
  } finally {
    if (originalClipboard) {
      Object.defineProperty(navigator, 'clipboard', originalClipboard);
    } else {
      Reflect.deleteProperty(navigator, 'clipboard');
    }
  }
});
