import * as m from '@/paraglide/messages';
import CommandCard from './command-card';

const QUICKSTART_COMMANDS = [
  'chimera-cli status',
  'chimera-cli proxy groups',
  'chimera-cli mode set rule',
  'chimera-cli --help',
].join('\n');

/** A few commands to start from, each runnable as it is. */
export default function CliQuickstartCard() {
  return (
    <CommandCard
      data-slot="integrations-cli-quickstart"
      title={m.settings_integrations_cli_quickstart_title()}
      description={m.settings_integrations_cli_quickstart_description()}
      command={QUICKSTART_COMMANDS}
      copiedMessage={m.settings_integrations_cli_copied()}
    />
  );
}
