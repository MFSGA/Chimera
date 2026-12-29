import { collectLogs, commands } from '@chimera/interface';
import {
  MenubarContent,
  MenubarItem,
  MenubarMenu,
  MenubarTrigger,
} from '@chimera/ui/menubar';
import { Link } from '@tanstack/react-router';
import { useUiSwitch } from '@/features/ui-switch/use-ui-switch';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import { formatError } from '@/utils';
import { message } from '@/utils/notification';

const CHIMERA_REPOSITORY_URL = 'https://github.com/MFSGA/Chimera';

const GitHubItem = () => {
  const handleClick = useLockFn(async () => {
    await commands.openThat(CHIMERA_REPOSITORY_URL);
  });

  return (
    <MenubarItem onSelect={handleClick}>
      {m.header_help_action_github()}
    </MenubarItem>
  );
};

const IssuesItem = () => {
  const handleClick = useLockFn(async () => {
    const envs = await commands.collectEnvs();

    if (envs.status !== 'ok') {
      return;
    }

    const formattedEnv = encodeURIComponent(
      envs.data
        .split('\n')
        .map((value) => `> ${value}`)
        .join('\n'),
    );

    const params = new URLSearchParams({
      assignees: '',
      labels: 'T%3A+Bug%2CS%3A+Untriaged',
      projects: '',
      template: 'bug_report.yaml',
    });

    await commands.openThat(
      `${CHIMERA_REPOSITORY_URL}/issues/new?${params.toString()}&env_infos=${formattedEnv}`,
    );
  });

  return (
    <MenubarItem onSelect={handleClick}>
      {m.header_help_action_issues()}
    </MenubarItem>
  );
};

const CollectLogItem = () => {
  const handleClick = useLockFn(async () => {
    try {
      await collectLogs();
    } catch (error) {
      await message(formatError(error), {
        title: m.header_help_action_collect_logs(),
        kind: 'error',
      });
    }
  });

  return (
    <MenubarItem onSelect={handleClick}>
      {m.header_help_action_collect_logs()}
    </MenubarItem>
  );
};

const LegacyUiItem = () => {
  const { switchToLegacy, isPending } = useUiSwitch();

  return (
    <MenubarItem disabled={isPending} onSelect={() => void switchToLegacy()}>
      Switch to Legacy UI
    </MenubarItem>
  );
};

export default function HeaderHelpAction() {
  return (
    <MenubarMenu value="help">
      <MenubarTrigger className="min-h-8 py-1" data-slot="header-help-menu">
        {m.header_help_action_title()}
      </MenubarTrigger>

      <MenubarContent>
        <MenubarItem asChild>
          <Link to={'/main/assistant' as never}>{m.agent_title()}</Link>
        </MenubarItem>

        <GitHubItem />

        <IssuesItem />

        <CollectLogItem />

        <LegacyUiItem />

        <MenubarItem asChild>
          <Link to="/main/settings/about">{m.header_help_action_about()}</Link>
        </MenubarItem>
      </MenubarContent>
    </MenubarMenu>
  );
}
