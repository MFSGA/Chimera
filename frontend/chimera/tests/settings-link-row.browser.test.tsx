import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router';
import { expect, test } from 'vitest';
import { render } from 'vitest-browser-react';
import { SettingsLinkRow } from '../src/pages/(main)/main/settings/_modules/settings-link-row';

test('a settings entry row is one link with its own and shared slots', async () => {
  const root = createRootRoute({
    component: () => (
      <SettingsLinkRow
        to="/main/settings/about/credits"
        title="Open Source Credits"
        description="Packages and licenses"
        data-slot="about-credits-entry"
      />
    ),
  });
  const router = createRouter({
    routeTree: root,
    history: createMemoryHistory({ initialEntries: ['/'] }),
  });

  const view = await render(<RouterProvider router={router} />);

  const link = view.getByRole('link', { name: /Open Source Credits/ });
  await expect.element(link).toBeVisible();
  expect(link.element().getAttribute('href')).toBe(
    '/main/settings/about/credits',
  );
  expect(link.element().getAttribute('data-slot')).toBe('about-credits-entry');
  expect(
    view.container.querySelector('[data-slot="settings-link-row"]'),
  ).not.toBeNull();

  await view.unmount();
});
