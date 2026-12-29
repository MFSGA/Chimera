import { useClashRules } from '@chimera/interface';
import { BasePage, cn } from '@chimera/ui';
import { createFileRoute } from '@tanstack/react-router';
import { lazy, Suspense, useDeferredValue, useMemo, useState } from 'react';
import { z } from 'zod';
import { ruleLabel } from '@/pages/(main)/main/_modules/traffic-filters';
import * as m from '@/paraglide/messages';

const RulePageComponent = lazy(() => import('@/components/rules/rule-page'));

export const Route = createFileRoute('/(legacy)/rules')({
  validateSearch: z.object({ q: z.string().optional() }),
  component: RulesPage,
});

function RulesPage() {
  const { data } = useClashRules();
  const { q } = Route.useSearch();
  const [filterText, setFilterText] = useState(q ?? '');
  const deferredFilterText = useDeferredValue(filterText);
  const [viewportElement, setViewportElement] = useState<HTMLDivElement | null>(
    null,
  );

  const filteredRules = useMemo(() => {
    const search = deferredFilterText.trim().toLowerCase();
    const rules = data?.rules ?? [];

    if (!search) {
      return rules;
    }

    return rules.filter((rule) =>
      [
        rule.type,
        rule.payload,
        rule.proxy,
        ruleLabel(rule.type, rule.payload),
      ].some((value) => value?.toLowerCase().includes(search)),
    );
  }, [data?.rules, deferredFilterText]);

  return (
    <BasePage
      full
      title={m.navbar_label_rules()}
      header={
        <input
          autoComplete="off"
          spellCheck="false"
          value={filterText}
          placeholder="Filter conditions"
          onChange={(event) => {
            setFilterText(event.target.value);
            viewportElement?.scrollTo({ top: 0 });
          }}
          className={cn(
            'bg-primary/10 h-10 min-w-0 rounded-full border-0 px-4 text-sm outline-none',
            'placeholder:text-on-surface-variant focus:ring-primary/40 focus:ring-2',
          )}
        />
      }
      viewportRef={setViewportElement}
    >
      <Suspense fallback={null}>
        <RulePageComponent
          data={filteredRules}
          viewportElement={viewportElement}
          searchText={deferredFilterText}
        />
      </Suspense>
    </BasePage>
  );
}
