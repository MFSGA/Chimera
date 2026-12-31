import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import { expect, test } from 'vitest';
import { render } from 'vitest-browser-react';
import { page } from 'vitest/browser';
import { ConnectionDetailModal } from '@/pages/(main)/main/connections/_modules/table-row';
import * as m from '@/paraglide/messages';

test('connection details keep structured network paths readable and proxy chains ordered', async ({
  onTestFinished,
}) => {
  await page.viewport(420, 690);
  const host = 'a'.repeat(180) + '.example';
  const ui = await render(
    <ConnectionDetailModal
      onClose={() => {}}
      detail={{
        closed: false,
        rowId: '1',
        ruleLabel: 'DIRECT',
        fields: [
          ['chains', ['node', 'group']],
          [
            'networkPaths',
            [{ network: 'TCP', remote: { host } }, { network: 'UDP' }],
          ],
        ],
      }}
    />,
  );
  onTestFinished(() => ui.unmount());
  const dialog = page.getByRole('dialog');
  await expect
    .element(dialog.getByText(m.connections_field_network_paths()))
    .toBeVisible();
  for (const text of [host, 'TCP', 'UDP', 'node / group']) {
    await expect.element(dialog.getByText(text)).toBeVisible();
  }
  expect(dialog.element().textContent).not.toContain('[object Object]');
  const address = dialog.getByText(host).element().getBoundingClientRect();
  expect(address.right).toBeLessThanOrEqual(window.innerWidth);
});
