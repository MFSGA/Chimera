/**
 * Inject synthetic skill metadata and a clipboard adapter fixture. A real click
 * must copy the full prompt with its folder, or show the clipboard failure.
 * These fixtures exercise the card only and make no claim about bundled skills.
 */
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router';
import { expect, test, vi, type TestContext } from 'vitest';
import { render } from 'vitest-browser-react';
import * as m from '@/paraglide/messages';
import CoreAgentSkillCard from '../src/pages/(main)/main/settings/chimera/integrations/_modules/core-agent-skill-card';

const skill = {
  name: 'sample-cli',
  dir: '/home/test/.local/share/chimera/cores/sample/skills/sample-cli',
  installed: true,
};

const writeText = vi.hoisted(() => vi.fn(async (_value: string) => undefined));
vi.mock('@chimera/interface', () => ({ isTauri: () => true }));
vi.mock('@/utils/clipboard', () => ({ writeClipboardText: writeText }));

// The card links to Core Manager, which needs a router.
const renderCard = async (
  onTestFinished: TestContext['onTestFinished'],
  { installed = true, serviceMode = false } = {},
) => {
  onTestFinished(() => {
    writeText.mockReset();
  });
  const router = createRouter({
    routeTree: createRootRoute({
      component: () => (
        <CoreAgentSkillCard
          skill={{ ...skill, installed }}
          serviceMode={serviceMode}
        />
      ),
    }),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  });

  const view = await render(<RouterProvider router={router} />);
  onTestFinished(() => view.unmount());
  return view;
};

test('the copied prompt names the installed skill folder', async ({
  onTestFinished,
}) => {
  const view = await renderCard(onTestFinished);
  const prompt = m.settings_integrations_core_skill_prompt({
    path: skill.dir,
  });
  await expect.element(view.getByText(prompt)).toBeVisible();

  await view.getByRole('button', { name: m.common_copy() }).click();
  await expect.poll(() => writeText.mock.calls).toEqual([[prompt]]);
  expect(prompt).toContain(skill.dir);
  expect(
    view.getByText(m.settings_integrations_core_skill_service_mode()).query(),
  ).toBeNull();
});

test('a failed copy reports the error and leaves the prompt available to retry', async ({
  onTestFinished,
}) => {
  const view = await renderCard(onTestFinished);
  writeText.mockRejectedValueOnce(new Error('clipboard unavailable'));
  const copy = view.getByRole('button', { name: m.common_copy() });
  await copy.click();
  await expect
    .element(view.getByRole('alert'))
    .toHaveTextContent('Error: clipboard unavailable');
  expect(writeText).toHaveBeenCalledTimes(1);

  await copy.click();
  const prompt = m.settings_integrations_core_skill_prompt({ path: skill.dir });
  await expect.poll(() => writeText.mock.calls).toEqual([[prompt], [prompt]]);
  await expect.element(view.getByRole('alert')).not.toBeInTheDocument();
});

test('service mode warns that the skill cannot find the core', async ({
  onTestFinished,
}) => {
  const view = await renderCard(onTestFinished, { serviceMode: true });
  await expect
    .element(view.getByText(m.settings_integrations_core_skill_service_mode()))
    .toBeVisible();
});

test('an uninstalled skill points to Core Manager', async ({
  onTestFinished,
}) => {
  const view = await renderCard(onTestFinished, { installed: false });
  await expect
    .element(view.getByText(m.settings_integrations_core_skill_not_installed()))
    .toBeVisible();
  await expect
    .element(view.getByRole('link', { name: m.settings_label_core_manager() }))
    .toHaveAttribute('href', '/main/settings/clash/core-manager');
  expect(
    view.getByRole('button', { name: m.common_copy() }).query(),
  ).toBeNull();
});
