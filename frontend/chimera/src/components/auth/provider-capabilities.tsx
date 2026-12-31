import { useQueryApi } from '@chimera/interface';
import { useQuery } from '@tanstack/react-query';
import type { PropsWithChildren } from 'react';
import { CapabilitiesProvider } from '@/components/auth/capabilities';
import * as m from '@/paraglide/messages';
import { windowBoot } from '@/utils/window-boot';

// The desktop root provides the RPC transport but, unlike the WebUI, has no
// session bootstrap. Discover native permissions without browser login effects.
export function ProviderCapabilities({ children }: PropsWithChildren) {
  const api = useQueryApi();
  const discovery = useQuery({
    ...api.queries.rpcDescribe(),
    initialData: windowBoot.constants?.describe,
  });
  if (discovery.isError) {
    return (
      <div className="p-4" role="alert">
        <p>{m.webui_connection_error()}</p>
        <button
          className="underline"
          type="button"
          onClick={() => void discovery.refetch()}
        >
          {m.webui_retry()}
        </button>
      </div>
    );
  }
  if (discovery.isPending) {
    return (
      <div role="status" className="p-4">
        {m.common_loading()}
      </div>
    );
  }
  return (
    <CapabilitiesProvider snapshot={discovery.data}>
      {children}
    </CapabilitiesProvider>
  );
}
