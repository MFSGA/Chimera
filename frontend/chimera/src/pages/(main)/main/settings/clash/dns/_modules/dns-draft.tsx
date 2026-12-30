import {
  dnsKeySupported,
  useClashSettings,
  type DnsFeatures,
  type DnsKey,
} from '@chimera/interface';
import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  type PropsWithChildren,
} from 'react';
import {
  useDnsEdits,
  type DnsDraft,
  type DnsValues,
  type Hosts,
} from '@/hooks/use-dns-settings';

type DnsDraftContextValue = {
  draft: DnsDraft;
  features: DnsFeatures;
  reads: (key: DnsKey) => boolean;
  dirty: boolean;
  saving: boolean;
  updateDns: (patch: Partial<DnsValues>) => void;
  setHosts: (hosts: Hosts) => void;
  replaceDraft: (draft: DnsDraft) => void;
  discard: () => void;
  confirmSave: () => Promise<boolean>;
  save: () => Promise<void>;
};

const DnsDraftContext = createContext<DnsDraftContextValue | null>(null);

export function useDnsDraft() {
  const value = useContext(DnsDraftContext);
  if (!value) throw new Error('DNS draft must be inside DnsDraftProvider');
  return value;
}

export function DnsDraftProvider({
  saved,
  features,
  children,
}: PropsWithChildren<{ saved: DnsDraft; features: DnsFeatures }>) {
  const { upsert } = useClashSettings();
  const { draft, setDraft, dirty, confirmSave } = useDnsEdits(saved, saved);

  const updateDns = useCallback(
    (patch: Partial<DnsValues>) =>
      setDraft((current) => ({
        ...current,
        dns: { ...current.dns, ...patch },
      })),
    [setDraft],
  );
  const setHosts = useCallback(
    (hosts: Hosts) => setDraft((current) => ({ ...current, hosts })),
    [setDraft],
  );
  const discard = useCallback(() => setDraft(saved), [saved, setDraft]);
  const save = useCallback(async () => {
    if (!dirty || !(await confirmSave())) return;
    // Both tables are committed by one typed ClashConfigPatch. Do not patch
    // just one list and accidentally leave the other half unsaved.
    await upsert.mutateAsync({ dns: draft.dns, hosts: draft.hosts });
  }, [upsert, draft, dirty, confirmSave]);

  const value = useMemo(
    () => ({
      draft,
      features,
      reads: (key: DnsKey) => dnsKeySupported(features, key),
      dirty,
      saving: upsert.isPending,
      updateDns,
      setHosts,
      replaceDraft: setDraft,
      discard,
      confirmSave,
      save,
    }),
    [
      draft,
      features,
      dirty,
      upsert.isPending,
      setDraft,
      updateDns,
      setHosts,
      discard,
      confirmSave,
      save,
    ],
  );

  return (
    <DnsDraftContext.Provider value={value}>
      {children}
    </DnsDraftContext.Provider>
  );
}
