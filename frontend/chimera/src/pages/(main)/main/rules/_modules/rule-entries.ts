import type { ClashRule } from '@chimera/interface';
import { ruleLabel } from '../../_modules/traffic-filters';

export type RuleEntry = {
  index: number;
  rule: ClashRule;
  label: string;
  first: boolean;
};
/** Retain core order and first-match attribution, even when a filter hides earlier rows. */
export function ruleEntries(
  rules: readonly ClashRule[],
  search: string,
  proxy?: string | null,
) {
  const seen = new Set<string>();
  const term = search.trim().toLowerCase();
  const all = rules.map<RuleEntry>((rule, index) => {
    const label = ruleLabel(rule.type, rule.payload);
    const first = !seen.has(label);
    seen.add(label);
    return { index: index + 1, rule, label, first };
  });
  return all.filter(
    ({ rule }) =>
      (!proxy || rule.proxy === proxy) &&
      (!term ||
        [rule.type, rule.payload, rule.proxy].some((value) =>
          value?.toLowerCase().includes(term),
        )),
  );
}
