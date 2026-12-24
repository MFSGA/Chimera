import { useIsAppImage } from '@chimera/interface';
import * as m from '@/paraglide/messages';
import CommandCard from './command-card';

/** For an agent without a one-click row: a prompt that has it link the bundled skill itself. */
export default function AgentPromptCard({ skill }: { skill: string }) {
  const { data: isAppImage } = useIsAppImage();
  // A read-only AppImage status check does not create the persistent skill directory.
  if (isAppImage == null) return null;

  return (
    <CommandCard
      data-slot="integrations-agent-prompt"
      title={m.settings_integrations_agent_prompt_title()}
      description={m.settings_integrations_agent_prompt_description()}
      command={
        isAppImage
          ? m.settings_integrations_agent_prompt_appimage()
          : m.settings_integrations_agent_prompt({ path: skill })
      }
      copiedMessage={m.settings_integrations_agent_prompt_copied()}
    />
  );
}
