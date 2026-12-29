import { useContainerBreakpointValue, useLockFn } from '@chimera/hooks';
import {
  useClashRulesProvider,
  type ClashRulesProviderQueryItem,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { ScrollArea } from '@chimera/ui/scroll-area';
import { cn } from '@chimera/utils';
import { createFileRoute } from '@tanstack/react-router';
import RefreshRounded from '~icons/material-symbols/refresh-rounded';
import { useRef } from 'react';
import { useCapabilities } from '@/components/auth/capabilities';
import { ProviderCapabilities } from '@/components/auth/provider-capabilities';
import { BackButton, PageTitle } from '@/components/page-title';
import PageToolbar from '@/components/page-toolbar';
import * as m from '@/paraglide/messages';
import { useProviderGroup } from '../_modules/provider-batch';
import { useRulesProviderUpdate } from '../_modules/use-rules-provider-update';
import { InfoCard } from './_modules/info-card';
import {
  ProviderRules,
  ProviderRulesList,
  ProviderRulesSearch,
} from './_modules/provider-rules-section';
import { ReferencesCard } from './_modules/references-card';

export const Route = createFileRoute('/(main)/main/providers/rules/$key')({
  component: RouteComponent,
  staticData: {
    crumb: { title: ({ params }) => params.key },
    layout: 'fill',
  },
});

interface RuleProviderDetailProps {
  provider: string;
  data: ClashRulesProviderQueryItem;
}

export function RuleProviderDetail(props: RuleProviderDetailProps) {
  return (
    <ProviderCapabilities>
      <RuleProviderDetailContent {...props} />
    </ProviderCapabilities>
  );
}

function RuleProviderDetailContent({
  provider,
  data,
}: RuleProviderDetailProps) {
  const { canCall } = useCapabilities();
  const canUpdate = canCall('clash_api_update_providers_rules');
  const sectionRef = useRef<HTMLElement>(null);

  const isTwoPane = useContainerBreakpointValue(
    sectionRef,
    { xs: false, sm: false, md: true },
    true,
  );

  const group = useProviderGroup('retryRule');
  const blockTask = useRulesProviderUpdate(data);

  const handleRefresh = useLockFn(async () => {
    try {
      await group.updateMember(data.name, blockTask.execute);
    } catch {
      // The update hook reports this member. Other failures stay on the list.
    }
  });

  const updateAction = canUpdate && (
    <Button
      variant="flat"
      onClick={handleRefresh}
      loading={blockTask.isPending}
      disabled={group.task.isPending}
      aria-label={m.providers_update_provider()}
      data-slot="providers-rules-update-button"
      className="inline-flex items-center justify-center gap-2 whitespace-nowrap max-sm:size-10 max-sm:min-w-0 max-sm:px-0"
    >
      <RefreshRounded className="size-4" aria-hidden />
      <span className="max-sm:sr-only">{m.providers_update_provider()}</span>
    </Button>
  );

  return (
    <section
      ref={sectionRef}
      data-slot="providers-rules-detail"
      className="@container relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden"
    >
      <ProviderRules
        provider={provider}
        onUpdateProvider={canUpdate ? handleRefresh : undefined}
        isUpdatingProvider={blockTask.isPending || group.task.isPending}
      >
        {isTwoPane ? (
          <>
            <PageToolbar
              title={provider}
              start={<BackButton />}
              subtitle={`${data.vehicleType}/${data.type}`}
              className="shadow-none"
              actions={
                <>
                  <ProviderRulesSearch fieldClassName="w-72 shrink-0 xl:w-96" />

                  {updateAction}
                </>
              }
            />

            <div
              data-slot="providers-rules-detail-body"
              className="flex min-h-0 flex-1 gap-4 overflow-hidden p-4 pt-3"
            >
              <aside
                aria-label={m.providers_info_title()}
                data-slot="providers-rules-supporting-pane"
                className="flex min-h-0 w-80 shrink-0 flex-col xl:w-96"
              >
                <ScrollArea
                  data-slot="providers-rules-supporting-scroll-area"
                  className="min-h-0 flex-1"
                  type="hover"
                >
                  <div className="flex flex-col gap-4">
                    <InfoCard data={data} />

                    {canCall('clash_api_get_rules') && (
                      <ReferencesCard provider={provider} />
                    )}
                  </div>
                </ScrollArea>
              </aside>

              <div
                data-slot="providers-rules-main-pane"
                className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden"
              >
                <ProviderRulesList layout="pane" />
              </div>
            </div>
          </>
        ) : (
          <ScrollArea
            data-slot="providers-rules-detail-scroll-area"
            className="min-h-0 flex-1 [&>[data-slot=scroll-area-viewport]]:scroll-pt-32"
            type="hover"
          >
            <PageTitle title={provider} actions={updateAction} />

            <div className="grid grid-cols-1 gap-4 px-4 pb-4 sm:grid-cols-2">
              <InfoCard data={data} />

              {canCall('clash_api_get_rules') && (
                <ReferencesCard provider={provider} />
              )}
            </div>

            <ProviderRulesSearch
              className={cn(
                'sticky top-16 z-20 px-4 py-2',
                'bg-surface-container-low dark:bg-surface',
              )}
            />

            <ProviderRulesList layout="inline" />
          </ScrollArea>
        )}
      </ProviderRules>
    </section>
  );
}

function RouteComponent() {
  const { key } = Route.useParams();

  const rulesProvider = useClashRulesProvider();

  const currentRule = rulesProvider.data?.[key];

  if (!currentRule) {
    return null;
  }

  return <RuleProviderDetail provider={key} data={currentRule} />;
}
