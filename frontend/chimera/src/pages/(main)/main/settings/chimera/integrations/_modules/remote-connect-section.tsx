import { useQueryApi } from '@chimera/interface';
import {
  ItemGroup,
  ItemSection,
  ItemSectionHeader,
  ItemSectionTitle,
} from '@chimera/ui/item-group';
import { useQuery } from '@tanstack/react-query';
import * as m from '@/paraglide/messages';
import CommandCard from './command-card';

/**
 * The `context add` line that lets the CLI on this device reach the app the browser is talking to:
 * the browser's own origin, the pinned certificate authority when the server speaks HTTPS, and
 * the token read from standard input so it never lands in shell history.
 */
export function remoteConnectCommand(
  origin: string,
  fingerprint: string | null,
) {
  // With --token-stdin the CLI cannot also prompt to trust a certificate.
  // Do not assume system trust when a reverse proxy terminates TLS.
  if (
    !/^https?:\/\/(?:[a-z0-9._-]+|\[[a-f0-9:]+\])(?::[0-9]+)?$/i.test(origin) ||
    origin.startsWith('https:') !== (fingerprint != null)
  ) {
    return null;
  }
  if (
    fingerprint != null &&
    !/^[a-f0-9]{2}(?::?[a-f0-9]{2}){31}$/i.test(fingerprint)
  ) {
    return null;
  }
  const pin = fingerprint == null ? [] : [`  --fingerprint ${fingerprint} \\`];

  return [
    'chimera-cli context add home \\',
    `  --url ${origin} \\`,
    ...pin,
    '  --token-stdin',
  ].join('\n');
}

/** In the WebUI, the command-line tool runs on the visitor's device and connects over HTTP. */
export default function RemoteConnectSection() {
  const api = useQueryApi();
  const status = useQuery(api.queries.getHttpServerStatus());
  if (!status.data && !status.isError) {
    return <p role="status">{m.settings_integrations_http_server_loading()}</p>;
  }
  const command = remoteConnectCommand(
    window.location.origin,
    status.data?.tls?.fingerprint ?? null,
  );
  if (status.isError || !command) {
    return (
      <p className="text-error" role="alert">
        {status.isError
          ? m.settings_remote_access_status_error()
          : m.settings_integrations_remote_connect_tls_mismatch()}
      </p>
    );
  }

  return (
    <ItemSection data-slot="integrations-remote-connect-section">
      <ItemSectionHeader>
        <ItemSectionTitle>
          {m.settings_integrations_cli_label()}
        </ItemSectionTitle>
      </ItemSectionHeader>

      <ItemGroup>
        <CommandCard
          data-slot="integrations-remote-connect-card"
          title={m.settings_integrations_remote_connect_title()}
          description={m.settings_integrations_remote_connect_description()}
          command={command}
          copiedMessage={m.settings_integrations_cli_copied()}
        />
      </ItemGroup>
    </ItemSection>
  );
}
