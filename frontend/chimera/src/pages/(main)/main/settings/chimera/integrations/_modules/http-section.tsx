import {
  useClashInfo,
  useRemoteAccess,
  useRemoteAccessTokens,
  type HttpServerFault,
} from '@chimera/interface';
import {
  Item,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemSection,
  ItemSectionHeader,
  ItemSectionTitle,
  ItemTitle,
} from '@chimera/ui/item-group';
import { Link } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import * as m from '@/paraglide/messages';

type HttpServerStatusQuery = ReturnType<typeof useRemoteAccess>['status'];

const REMOTE_ACCESS_PATH = '/main/settings/chimera/remote-access';

function HttpServerDescription({ status }: { status: HttpServerStatusQuery }) {
  const faultMessages = {
    port_in_use: m.settings_remote_access_fault_port_in_use(),
    bind_failed: m.settings_remote_access_fault_bind_failed(),
    tls_unavailable: m.settings_remote_access_fault_tls_unavailable(),
  } satisfies Record<HttpServerFault, string>;

  if (status.data?.fault) {
    return (
      <span className="text-error" role="alert">
        {faultMessages[status.data.fault]}
      </span>
    );
  }

  if (status.isError) {
    return (
      <span className="text-error" role="alert">
        {m.settings_remote_access_status_error()}
      </span>
    );
  }

  if (status.data == null) {
    return m.settings_integrations_http_server_loading();
  }

  if (status.data.url != null) {
    return m.settings_integrations_http_server_running({
      url: status.data.url,
    });
  }

  return m.settings_integrations_http_server_off();
}

/** These summaries link back to the existing native remote access controls. */
function RemoteAccessRow({
  title,
  description,
  'data-slot': slot,
  to = REMOTE_ACCESS_PATH,
}: {
  title: string;
  description: ReactNode;
  'data-slot': string;
  to?: typeof REMOTE_ACCESS_PATH | '/main/settings/clash/control';
}) {
  return (
    <Item asChild interactive data-slot={slot}>
      <Link to={to}>
        <ItemContent>
          <ItemTitle>{title}</ItemTitle>
          <ItemDescription>{description}</ItemDescription>
        </ItemContent>
      </Link>
    </Item>
  );
}
function AccessTokensItem() {
  const { query } = useRemoteAccessTokens();

  const description = () => {
    if (query.isError) {
      return m.settings_remote_access_tokens_error();
    }

    if (query.data == null) {
      return m.settings_integrations_http_server_loading();
    }

    if (query.data.length === 0) {
      return m.settings_integrations_http_tokens_none();
    }

    return m.settings_integrations_http_tokens_count({
      count: query.data.length,
    });
  };

  return (
    <RemoteAccessRow
      data-slot="integrations-access-tokens"
      title={m.settings_remote_access_tokens_title()}
      description={description()}
    />
  );
}

function ClashApiItem() {
  const { data } = useClashInfo();

  return (
    <RemoteAccessRow
      to="/main/settings/clash/control"
      data-slot="integrations-clash-api"
      title={m.settings_integrations_clash_api_title()}
      description={
        data?.server
          ? m.settings_integrations_clash_api_description({
              address: data.server,
            })
          : m.settings_integrations_clash_api_hint()
      }
    />
  );
}

export default function HttpSection() {
  const { status } = useRemoteAccess();
  return (
    <ItemSection data-slot="integrations-http-section">
      <ItemSectionHeader>
        <ItemSectionTitle>
          {m.settings_integrations_http_label()}
        </ItemSectionTitle>
      </ItemSectionHeader>
      <ItemGroup>
        <RemoteAccessRow
          data-slot="integrations-http-server"
          title={m.settings_integrations_http_server_title()}
          description={<HttpServerDescription status={status} />}
        />
        <AccessTokensItem />
        <ClashApiItem />
      </ItemGroup>
    </ItemSection>
  );
}
