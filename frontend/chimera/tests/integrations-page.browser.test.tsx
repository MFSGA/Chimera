/**
 * Browser component fixtures aligned with ref's integrations-page.browser.test.tsx.
 * The local hooks are mocked at the application boundary; no host files, registry
 * entries, agent folders or credentials are changed.
 */
import type { AgentSkillReport, CliPathReport } from '@chimera/interface';
import type { ReactNode } from 'react';
import { beforeEach, expect, test, vi, type TestContext } from 'vitest';
import { render } from 'vitest-browser-react';
import { overwriteGetLocale } from '@/paraglide/runtime';
import AgentPromptCard from '../src/pages/(main)/main/settings/chimera/integrations/_modules/agent-prompt-card';
import AgentSkillItem from '../src/pages/(main)/main/settings/chimera/integrations/_modules/agent-skill-item';
import CliToolItem from '../src/pages/(main)/main/settings/chimera/integrations/_modules/cli-tool-item';
import CoreAgentSkillCard from '../src/pages/(main)/main/settings/chimera/integrations/_modules/core-agent-skill-card';
import ManualSkillSection from '../src/pages/(main)/main/settings/chimera/integrations/_modules/manual-skill-section';
import { remoteConnectCommand } from '../src/pages/(main)/main/settings/chimera/integrations/_modules/remote-connect-section';

const fixture = vi.hoisted(() => ({
  skill: {
    mutate: vi.fn(),
    isPending: false,
    error: null as string | null,
    variables: undefined as { agent: string; force: boolean } | undefined,
  },
  path: { mutate: vi.fn(), isPending: false, error: null as string | null },
  cli: { mutate: vi.fn(), isPending: false, error: null as string | null },
  appImage: { data: false as boolean | undefined },
}));
vi.mock('@chimera/interface', () => ({
  useInstallAgentSkill: () => fixture.skill,
  useSetCliUserPath: () => fixture.path,
  useInstallCli: () => fixture.cli,
  useIsAppImage: () => fixture.appImage,
  useCliIntegration: () => {
    throw new Error('unexpected integration query');
  },
  useQueryApi: () => {
    throw new Error('unexpected remote query');
  },
  isTauri: () => false,
}));
vi.mock('@/consts', () => ({ isMacOS: false, OS: 'windows' }));
vi.mock('@/utils', () => ({ formatError: String }));
vi.mock('@/utils/clipboard', () => ({
  writeClipboardText: vi.fn(async () => undefined),
}));

beforeEach(() => {
  overwriteGetLocale(() => 'en');
  for (const mutation of [fixture.skill, fixture.path, fixture.cli]) {
    mutation.mutate.mockReset();
    mutation.error = null;
  }
  fixture.skill.variables = undefined;
  fixture.appImage.data = false;
});

async function mount(
  onTestFinished: TestContext['onTestFinished'],
  ui: ReactNode,
) {
  const view = await render(ui);
  onTestFinished(() => view.unmount());
  return view;
}

function agentReport(
  state: AgentSkillReport['state'],
  agent: AgentSkillReport['agent'] = 'codex',
): AgentSkillReport {
  return { agent, state, directory: '/kept', target: '/other' };
}

const agentStates = [
  ['not_installed', 'Install', false],
  ['copy_stale', 'Refresh', false],
  ['dangling', 'Repair', false],
  ['linked_elsewhere', 'Repair', true],
  ['linked', 'updates with the app', null],
  ['copy_current', 'matches this version', null],
  ['conflict', 'left unchanged', null],
] as const;

test.for(agentStates)(
  'agent skill state %s shows the applicable action',
  async ([state, label, force], { onTestFinished }) => {
    const view = await mount(
      onTestFinished,
      <AgentSkillItem report={agentReport(state)} />,
    );
    await expect
      .element(view.getByText('Codex', { exact: true }))
      .toBeVisible();
    expect(view.container.textContent).toContain(label);
    expect(fixture.skill.mutate).not.toHaveBeenCalled();
    expect(view.container.querySelectorAll('button')).toHaveLength(
      force === null ? 0 : 1,
    );
    if (force !== null) {
      await view.getByRole('button', { name: label, exact: true }).click();
      expect(fixture.skill.mutate).toHaveBeenCalledExactlyOnceWith({
        agent: 'codex',
        force,
      });
    }
  },
);

test('a failed skill install stays in its row with a retry', async ({
  onTestFinished,
}) => {
  fixture.skill.error = 'permission denied';
  fixture.skill.variables = { agent: 'claude', force: false };
  const view = await mount(
    onTestFinished,
    <AgentSkillItem report={agentReport('not_installed', 'claude')} />,
  );
  await expect
    .element(view.getByRole('alert'))
    .toHaveTextContent('Could not install the skill: permission denied');
  await view.getByRole('button', { name: 'Retry', exact: true }).click();
  expect(fixture.skill.mutate).toHaveBeenCalledExactlyOnceWith({
    agent: 'claude',
    force: false,
  });
});

test('a conflicting agent folder is not retried', async ({
  onTestFinished,
}) => {
  fixture.skill.error = 'permission denied';
  fixture.skill.variables = { agent: 'claude', force: false };
  const view = await mount(
    onTestFinished,
    <AgentSkillItem report={agentReport('conflict', 'claude')} />,
  );
  expect(view.container.textContent).toContain('/kept');
  expect(view.container.querySelector('button')).toBeNull();
  expect(fixture.skill.mutate).not.toHaveBeenCalled();
});

function cliItem(state: CliPathReport['state']) {
  const report: CliPathReport = {
    state,
    executable: 'tool.exe',
    link: '/kept',
    on_path: null,
    path_command: null,
    system_command: null,
  };
  return (
    <CliToolItem
      install={
        fixture.cli as unknown as Parameters<typeof CliToolItem>[0]['install']
      }
      integration={
        { data: { cli: report } } as unknown as Parameters<
          typeof CliToolItem
        >[0]['integration']
      }
    />
  );
}

const cliStates = [
  ['user_path', 'Remove from PATH', false],
  ['not_installed', 'Add to PATH', true],
  ['on_path', 'On PATH', null],
  ['conflict', 'left unchanged', null],
] as const;

test.for(cliStates)(
  'Windows tool state %s only offers the applicable action',
  async ([state, label, enabled], { onTestFinished }) => {
    const view = await mount(onTestFinished, cliItem(state));
    expect(view.container.textContent).toContain(label);
    expect(fixture.path.mutate).not.toHaveBeenCalled();
    expect(fixture.cli.mutate).not.toHaveBeenCalled();
    expect(view.container.querySelectorAll('button')).toHaveLength(
      enabled === null ? 0 : 1,
    );
    if (enabled !== null) {
      await view.getByRole('button', { name: label, exact: true }).click();
      expect(fixture.path.mutate).toHaveBeenCalledExactlyOnceWith(enabled);
      expect(fixture.cli.mutate).not.toHaveBeenCalled();
    }
  },
);

test('a stale install error never authorizes changing a conflicting CLI path', async ({
  onTestFinished,
}) => {
  fixture.cli.error = 'lost reply';
  const view = await mount(onTestFinished, cliItem('conflict'));
  expect(view.container.textContent).toContain('left unchanged');
  expect(view.container.querySelector('button')).toBeNull();
  expect(fixture.path.mutate).not.toHaveBeenCalled();
  expect(fixture.cli.mutate).not.toHaveBeenCalled();
});

test('other agents display their own folder and action', async ({
  onTestFinished,
}) => {
  const view = await mount(
    onTestFinished,
    <AgentSkillItem report={agentReport('not_installed', 'agents')} />,
  );
  expect(view.container.textContent).toContain('~/.agents/skills');
  await view.getByRole('button', { name: 'Install', exact: true }).click();
  expect(fixture.skill.mutate).toHaveBeenCalledExactlyOnceWith({
    agent: 'agents',
    force: false,
  });
});

test('the agent prompt names the installed skill folder', async ({
  onTestFinished,
}) => {
  const view = await mount(
    onTestFinished,
    <AgentPromptCard skill="/test/skill" />,
  );
  expect(view.container.textContent).toMatch(
    /Install the skill in \/test\/skill.*SKILL.md/s,
  );
});

test('the agent prompt waits for AppImage status', async ({
  onTestFinished,
}) => {
  fixture.appImage.data = undefined;
  const view = await mount(
    onTestFinished,
    <AgentPromptCard skill="/not-ready" />,
  );
  expect(view.container.textContent).toBe('');
});

test('the AppImage prompt obtains the persistent skill path from the CLI', async ({
  onTestFinished,
}) => {
  fixture.appImage.data = true;
  const view = await mount(
    onTestFinished,
    <AgentPromptCard skill="/not-ready" />,
  );
  expect(view.container.textContent).toMatch(
    /install the CLI.*chimera-cli skill path/s,
  );
  expect(view.container.textContent).not.toContain('/not-ready');
});

test('remote connection commands require the matching validated fingerprint', () => {
  const pin = Array(32).fill('BA').join(':');
  const context = remoteConnectCommand('https://app.example', pin);
  expect(context).toContain('--url https://app.example');
  expect(context).toContain('--fingerprint ' + pin);
  expect(context?.endsWith('--token-stdin')).toBe(true);
  expect(remoteConnectCommand('http://app.example', null)).not.toContain(
    '--fingerprint',
  );
  expect(remoteConnectCommand('https://app.example', 'invalid pin')).toBeNull();
  expect(remoteConnectCommand('https://app.example', null)).toBeNull();
  expect(remoteConnectCommand('http://app.example', pin)).toBeNull();
  expect(remoteConnectCommand('https://app.example;echo', pin)).toBeNull();
  expect(remoteConnectCommand('file://app.example', null)).toBeNull();
  expect(remoteConnectCommand('https://[::1]:8080', pin)).toContain(
    '--fingerprint',
  );
});

test('WebUI shows manual installation without host writes', async ({
  onTestFinished,
}) => {
  const view = await mount(onTestFinished, <ManualSkillSection />);
  expect(view.container.textContent).toContain(
    'chimera-cli skill install --agent claude',
  );
  expect(view.container.textContent).toMatch(/MCP.*Planned/s);
  expect(
    view.container.querySelector('[data-slot="integrations-agent-skill"]'),
  ).toBeNull();
  expect(
    view.container.querySelector('[data-slot="integrations-cli-tool"]'),
  ).toBeNull();
  expect(fixture.skill.mutate).not.toHaveBeenCalled();
  expect(fixture.cli.mutate).not.toHaveBeenCalled();
  expect(fixture.path.mutate).not.toHaveBeenCalled();
});

test('a bundled core skill reports its folder and service mode restriction', async ({
  onTestFinished,
}) => {
  const view = await mount(
    onTestFinished,
    <CoreAgentSkillCard
      skill={{ name: 'test-core', installed: true, dir: '/fixture/skill' }}
      serviceMode
    />,
  );
  expect(view.container.textContent).toContain('/fixture/skill');
  expect(view.container.textContent).toContain('Service mode is on');
});
