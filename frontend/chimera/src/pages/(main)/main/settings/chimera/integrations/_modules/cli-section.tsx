import { useCliIntegration, useInstallCli } from '@chimera/interface';
import {
  ItemGroup,
  ItemSection,
  ItemSectionHeader,
  ItemSectionTitle,
} from '@chimera/ui/item-group';
import * as m from '@/paraglide/messages';
import CliPathCards from './cli-path-card';
import CliQuickstartCard from './cli-quickstart-card';
import CliToolItem from './cli-tool-item';
import LocalSocketSwitch from './local-socket-switch';

/**
 * The command-line tool on this computer: whether it is callable, the switch that lets it connect,
 * and commands to start from.
 */
export default function CliSection() {
  // The row starts the installation; the report it refreshes drives the row and the cards.
  const install = useInstallCli();
  const integration = useCliIntegration();

  return (
    <ItemSection data-slot="integrations-cli-section">
      <ItemSectionHeader>
        <ItemSectionTitle>
          {m.settings_integrations_cli_label()}
        </ItemSectionTitle>
      </ItemSectionHeader>

      <div className="flex flex-col gap-2">
        <ItemGroup>
          <CliToolItem install={install} integration={integration} />

          <LocalSocketSwitch />
        </ItemGroup>

        {!integration.error && <CliPathCards report={integration.data?.cli} />}

        <CliQuickstartCard />
      </div>
    </ItemSection>
  );
}
