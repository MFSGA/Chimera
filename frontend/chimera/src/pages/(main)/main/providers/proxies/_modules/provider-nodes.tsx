import {
  DEFAULT_DELAY_KEY,
  nativeMemberState as memberState,
  useCurrentProfileUidQuery,
  useNativeProxies,
  useNativeProxyActions,
  type Proxy_Serialize as ClashProxiesQueryProxyItem,
} from '@chimera/interface';
import { EmptyState } from '@chimera/ui/empty-state';
import {
  ItemSection,
  ItemSectionHeader,
  ItemSectionTitle,
} from '@chimera/ui/item-group';
import { useCallback, useMemo } from 'react';
import { useCapabilities } from '@/components/auth/capabilities';
import { DelayHistoryTooltip } from '@/components/proxies/delay-history';
import * as m from '@/paraglide/messages';
import ProxyNodeButton from '../../../_modules/proxy-node-button';

const NODE_SOURCE = { delayKey: DEFAULT_DELAY_KEY };

// A provider's nodes are only listed here; the button still asks for a handler.
const handleSelect = async () => {};

export const ProviderNodes = ({ provider }: { provider: string }) => {
  const { isDesktop, hasPermissions } = useCapabilities();
  const canTest = isDesktop && hasPermissions(['proxy:write', 'profile:read']);
  const profile = useCurrentProfileUidQuery(canTest);
  const proxies = useNativeProxies();
  const { updateProviderNodeDelay: updateProxiesDelay } =
    useNativeProxyActions();

  const { mutateAsync: mutateProxyDelay } = updateProxiesDelay;

  // The query holds only the nodes a group uses, so a provider no group
  // references has none to show.
  const nodes = useMemo(
    () =>
      Object.values(proxies.data?.nodes ?? {}).filter(
        (node) => node.provider === provider && !node.all,
      ),
    [proxies.data, provider],
  );

  // No group is named, so the node is tested with the app's default test URL.
  const handleDelayTest = useCallback(
    async (proxy: ClashProxiesQueryProxyItem) => {
      await mutateProxyDelay([proxy.name, proxy.provider]);
    },
    [mutateProxyDelay],
  );

  const snapshot = proxies.data;

  if (!snapshot) {
    return null;
  }

  return (
    <ItemSection data-slot="providers-nodes">
      <ItemSectionHeader>
        <ItemSectionTitle>{m.providers_proxies_nodes_title()}</ItemSectionTitle>
      </ItemSectionHeader>

      {nodes.length ? (
        <DelayHistoryTooltip>
          <div
            className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,14rem),1fr))] gap-2 px-2"
            data-slot="providers-nodes-list"
          >
            {nodes.map((node) => {
              const state = memberState(node.name, NODE_SOURCE, snapshot);

              // An older profile's pending task must not cover a replacement node.
              const identity = JSON.stringify([
                profile.data,
                provider,
                node.id,
                node.name,
              ]);
              return (
                <div
                  key={identity}
                  className="group"
                  data-active="false"
                  data-slot="providers-node"
                >
                  <ProxyNodeButton
                    proxy={node}
                    selectable={false}
                    delayTaskKey={`proxy-delay-check-${identity}`}
                    canProxy={
                      canTest && profile.isSuccess && !profile.isFetching
                    }
                    fixed={false}
                    onSelect={handleSelect}
                    onDelayTest={handleDelayTest}
                    history={state.history}
                    delay={state.delay}
                  />
                </div>
              );
            })}
          </div>
        </DelayHistoryTooltip>
      ) : (
        <EmptyState
          className="min-h-40"
          message={m.providers_proxies_nodes_empty()}
        />
      )}
    </ItemSection>
  );
};
