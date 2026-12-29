import { useClashProxiesProvider } from '@chimera/interface';
import { createFileRoute } from '@tanstack/react-router';
import { RequireCapability } from '@/components/auth/capabilities';
import { ProviderCapabilities } from '@/components/auth/provider-capabilities';
import { RestrictedContent } from '@/components/auth/restricted-content';
import { PageTitle } from '@/components/page-title';
import { InfoCard } from './_modules/info-card';
import { ProviderNodes } from './_modules/provider-nodes';
import { SubscriptionCard } from './_modules/subscription-card';

export const Route = createFileRoute('/(main)/main/providers/proxies/$key')({
  component: RouteComponent,
  staticData: { crumb: { title: ({ params }) => params.key } },
});

function RouteComponent() {
  const { key } = Route.useParams();

  const proxiesProvider = useClashProxiesProvider();

  const currentProxy = proxiesProvider.data?.[key];

  if (!currentProxy) {
    return null;
  }

  return (
    <>
      <PageTitle title={key} />

      <div className="flex flex-col gap-6 p-4 pt-0">
        <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,20rem),1fr))] items-start gap-4">
          <InfoCard data={currentProxy} />

          <SubscriptionCard data={currentProxy} />
        </div>

        <ProviderCapabilities>
          <RequireCapability
            command="get_proxies"
            fallback={<RestrictedContent />}
          >
            <ProviderNodes provider={key} />
          </RequireCapability>
        </ProviderCapabilities>
      </div>
    </>
  );
}
