import {
  useClashSettings,
  type DnsSettings,
  type FallbackFilter,
  type OneOrMany,
} from '@chimera/interface';
import { isEqual } from 'lodash-es';
import { useCallback, useMemo, useState } from 'react';
import { m } from '@/paraglide/messages';
import { ask } from '@/utils/notification';

/**
 * The saved DNS settings. Their fields have serde defaults, so the generated
 * type marks them optional, but the backend serializes every one.
 */
export type DnsValues = Required<Omit<DnsSettings, 'fallback-filter'>> & {
  'fallback-filter': Required<FallbackFilter>;
};

export type Hosts = Record<string, OneOrMany>;

/** The `dns` and `hosts` settings, which are saved together. */
export type DnsDraft = {
  dns: DnsValues;
  hosts: Hosts;
};

/** The saved DNS settings and the query used to retry a failed read. */
export const useSavedDns = () => {
  const { query } = useClashSettings();

  const saved = useMemo<DnsDraft | undefined>(
    () =>
      query.data?.dns && query.data.hosts
        ? { dns: query.data.dns as DnsValues, hosts: query.data.hosts }
        : undefined,
    [query.data],
  );

  return { saved, query };
};

/** Both the form and YAML window replace the whole DNS and Hosts document.
 * Follow other saves until editing starts, then keep the original snapshot
 * for the overwrite check. YAML may have user formatting worth preserving.
 */
export function useDnsEdits<T>(saved: DnsDraft | undefined, current: T) {
  const [base, setBase] = useState(saved);
  const [savedValue, setSavedValue] = useState(current);
  const [draft, setDraft] = useState(current);
  const dirty = !isEqual(draft, savedValue);

  if (saved && !isEqual(saved, base) && (!dirty || isEqual(draft, current))) {
    setBase(saved);
    setSavedValue(current);
    setDraft(current);
  }

  const confirmSave = useCallback(
    async () =>
      isEqual(base, saved) ||
      (await ask(m.settings_clash_dns_confirm_overwrite(), {
        kind: 'warning',
      })),
    [base, saved],
  );

  const markSaved = (next: DnsDraft) => {
    setBase(next);
    setSavedValue(draft);
  };

  return { draft, setDraft, dirty, confirmSave, markSaved };
}
