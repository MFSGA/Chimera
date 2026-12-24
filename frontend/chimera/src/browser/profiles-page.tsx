import {
  useQueryApi,
  useRpc,
  type ProfileListingItem_Serialize,
  type SharedMutationOutcome,
} from '@chimera/interface';
import { Button } from '@chimera/ui/button';
import { Card, CardContent } from '@chimera/ui/card';
import { LinearProgress } from '@chimera/ui/progress';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { filesize } from 'filesize';
import { useState } from 'react';
import { useCapabilities } from '@/components/auth/capabilities';
import {
  calculateSubscriptionQuota,
  subscriptionExpiryTimestamp,
} from '@/components/widgets/dashboard-daily-utils';
import * as m from '@/paraglide/messages';
import { BrowserMessage, QueryValue } from './pages';
import {
  listingGroups,
  listingSource,
  profileActions,
  validImportUrl,
} from './profile-model';

const inputClass =
  'w-full rounded-lg border border-outline-variant bg-surface p-2 text-sm';
function Feedback({
  result,
}: {
  result: {
    isError: boolean;
    data: SharedMutationOutcome<unknown> | undefined;
  };
}) {
  return result.isError ? (
    <BrowserMessage>{m.webui_mutation_unconfirmed()}</BrowserMessage>
  ) : result.data?.status === 'committed_degraded' ? (
    <BrowserMessage>{m.mutation_degraded_title()}</BrowserMessage>
  ) : null;
}
function Subscription({ item }: { item: ProfileListingItem_Serialize }) {
  const source = listingSource(item);
  if (source?.type !== 'remote') return null;
  const info = source.subscription;
  const quota = calculateSubscriptionQuota(info);
  const expiry = subscriptionExpiryTimestamp(info?.expire);
  return (
    <div className="text-on-surface-variant space-y-2 text-xs">
      <p>
        {m.profile_card_remaining()}:{' '}
        {quota
          ? filesize(quota.remaining, { standard: 'iec' })
          : m.profile_card_quota_unknown()}
      </p>
      {quota && (
        <>
          <LinearProgress value={quota.usedPercent} />
          <p>
            {filesize(quota.used, { standard: 'iec' })} /{' '}
            {filesize(quota.total, { standard: 'iec' })}
          </p>
        </>
      )}
      {expiry && (
        <p>
          {m.profile_subscription_expires_in({
            expires: new Date(expiry).toLocaleString(),
          })}
        </p>
      )}
    </div>
  );
}
function FileDraft({
  uid,
  initial,
  editable,
  onClose,
}: {
  uid: string;
  initial: string;
  editable: boolean;
  onClose: () => void;
}) {
  const rpc = useRpc();
  const cache = useQueryClient();
  const [base, setBase] = useState(initial);
  const [draft, setDraft] = useState(initial);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState(false);
  const [conflict, setConflict] = useState(false);
  const [degraded, setDegraded] = useState(false);
  async function save() {
    if (!editable || busy || draft === base) return;
    setBusy(true);
    setFailure(false);
    setConflict(false);
    setDegraded(false);
    try {
      // Detect obvious concurrent edits. This is not an atomic server-side CAS.
      if ((await rpc.readProfileFile(uid)) !== base) {
        setConflict(true);
        return;
      }
      const result = await rpc.saveProfileFile(uid, draft);
      setBase(draft);
      setDegraded(result.status === 'committed_degraded');
      cache.removeQueries({
        queryKey: ['rpc', 'readProfileFile', uid],
        exact: true,
        type: 'inactive',
      });
      void cache.invalidateQueries({ queryKey: ['rpc', 'getProfilesListing'] });
    } catch {
      setFailure(true);
    } finally {
      setBusy(false);
    }
  }
  return (
    <Card>
      <CardContent className="space-y-3">
        <h3 className="font-medium">{m.profile_view_content_title()}</h3>
        <textarea
          aria-label={m.profile_view_content_title()}
          className={inputClass + ' min-h-64 font-mono'}
          spellCheck={false}
          autoComplete="off"
          readOnly={!editable || busy}
          value={draft}
          onChange={(e) => setDraft(e.currentTarget.value)}
        />
        {failure && (
          <BrowserMessage>{m.webui_mutation_unconfirmed()}</BrowserMessage>
        )}
        {conflict && (
          <BrowserMessage>{m.webui_profile_conflict()}</BrowserMessage>
        )}
        {degraded && (
          <BrowserMessage>{m.mutation_degraded_title()}</BrowserMessage>
        )}
        <div className="flex gap-2">
          {editable && (
            <Button
              disabled={busy || draft === base || conflict}
              onClick={() => void save()}
            >
              {m.common_save()}
            </Button>
          )}
          <Button
            variant="basic"
            disabled={busy}
            onClick={() => {
              if (
                draft === base ||
                window.confirm(m.webui_discard_profile_edits())
              ) {
                onClose();
              }
            }}
          >
            {m.common_cancel()}
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
function ProfileFile({
  uid,
  editable,
  onClose,
}: {
  uid: string;
  editable: boolean;
  onClose: () => void;
}) {
  const api = useQueryApi();
  const query = useQuery(api.queries.readProfileFile(uid));
  return (
    <QueryValue query={query}>
      {(initial) => (
        <FileDraft
          key={uid}
          uid={uid}
          initial={initial}
          editable={editable}
          onClose={onClose}
        />
      )}
    </QueryValue>
  );
}
export function ProfilesPage() {
  const { canCall } = useCapabilities();
  const api = useQueryApi();
  const cache = useQueryClient();
  const listing = useQuery({
    ...api.queries.getProfilesListing(),
    enabled: canCall('get_profiles_listing'),
    refetchInterval: 10000,
  });
  const [url, setUrl] = useState('');
  const [editing, setEditing] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [name, setName] = useState('');
  const refresh = () =>
    cache.invalidateQueries({ queryKey: ['rpc', 'getProfilesListing'] });
  const activate = useMutation({
    ...api.mutations.activateProfile(),
    onSettled: refresh,
  });
  const update = useMutation({
    ...api.mutations.updateProfile(),
    onSettled: refresh,
  });
  const remove = useMutation({
    ...api.mutations.deleteProfile(),
    onSettled: refresh,
  });
  const rename = useMutation({
    ...api.mutations.patchProfileMetadata(),
    onSettled: refresh,
    onSuccess: () => setRenaming(null),
  });
  const importProfile = useMutation({
    ...api.mutations.importProfile(),
    onSettled: refresh,
    onSuccess: () => setUrl(''),
  });
  const busy =
    activate.isPending ||
    update.isPending ||
    remove.isPending ||
    rename.isPending ||
    importProfile.isPending;
  return (
    <div className="space-y-4">
      {canCall('import_profile') && (
        <form
          className="flex flex-wrap gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (!busy && validImportUrl(url)) {
              importProfile.mutate({ url: url.trim(), name: null });
            }
          }}
        >
          <input
            aria-label={m.profile_import_remote_url_label()}
            placeholder={m.profile_quick_import_placeholder()}
            className={inputClass + ' min-w-48 flex-1'}
            type="url"
            autoComplete="off"
            spellCheck={false}
            value={url}
            disabled={busy}
            onChange={(e) => setUrl(e.currentTarget.value)}
          />
          <Button type="submit" disabled={busy || !validImportUrl(url)}>
            {m.profile_import_title()}
          </Button>
        </form>
      )}
      {[activate, update, remove, rename, importProfile].map((result, i) => (
        <Feedback key={i} result={result} />
      ))}
      <QueryValue query={listing}>
        {(data) => {
          const groups = listingGroups(data);
          const active = data.current;
          const render = (item: ProfileListingItem_Serialize) => {
            const actions = profileActions(item, canCall);
            return (
              <Card
                key={item.uid}
                className={active === item.uid ? 'ring-primary ring-1' : ''}
              >
                <CardContent className="space-y-3">
                  <div className="flex justify-between gap-2">
                    <h3 className="min-w-0 font-medium break-all">
                      {item.name}
                    </h3>
                    {active === item.uid && (
                      <span className="text-primary text-xs">
                        {m.profile_is_active_label()}
                      </span>
                    )}
                  </div>
                  <Subscription item={item} />
                  <div className="flex flex-wrap gap-2">
                    {actions.activate && active !== item.uid && (
                      <Button
                        variant="stroked"
                        disabled={busy || editing !== null}
                        onClick={() => activate.mutate(item.uid)}
                      >
                        {m.profile_active_title()}
                      </Button>
                    )}
                    {actions.update && (
                      <Button
                        variant="basic"
                        disabled={busy || editing !== null}
                        onClick={() => update.mutate(item.uid)}
                      >
                        {m.profile_subscription_update()}
                      </Button>
                    )}
                    {actions.read && (
                      <Button
                        variant="basic"
                        disabled={busy || editing !== null}
                        onClick={() => setEditing(item.uid)}
                      >
                        {m.profile_view_content_title()}
                      </Button>
                    )}
                    {actions.rename && (
                      <Button
                        variant="basic"
                        disabled={busy || editing !== null}
                        onClick={() => {
                          setName(item.name);
                          setRenaming(item.uid);
                        }}
                      >
                        {m.profile_name_editor_title()}
                      </Button>
                    )}
                    {actions.remove && (
                      <Button
                        variant="basic"
                        disabled={busy || editing !== null}
                        onClick={() => {
                          if (
                            window.confirm(
                              active === item.uid
                                ? m.profile_detail_delete_confirm_active({
                                    name: item.name,
                                  })
                                : m.profile_detail_delete_confirm({
                                    name: item.name,
                                  }),
                            )
                          ) {
                            remove.mutate(item.uid);
                          }
                        }}
                      >
                        {m.profile_delete_title()}
                      </Button>
                    )}
                  </div>
                  {renaming === item.uid && actions.rename && (
                    <form
                      className="flex gap-2"
                      onSubmit={(e) => {
                        e.preventDefault();
                        if (name.trim() && !busy) {
                          rename.mutate({
                            uid: item.uid,
                            patch: { name: name.trim() },
                          });
                        }
                      }}
                    >
                      <input
                        className={inputClass}
                        aria-label={m.profile_name_label()}
                        value={name}
                        onChange={(e) => setName(e.currentTarget.value)}
                      />
                      <Button type="submit" disabled={busy || !name.trim()}>
                        {m.common_save()}
                      </Button>
                      <Button
                        variant="basic"
                        type="button"
                        onClick={() => setRenaming(null)}
                      >
                        {m.common_cancel()}
                      </Button>
                    </form>
                  )}
                  {editing === item.uid && actions.read && (
                    <ProfileFile
                      uid={item.uid}
                      editable={actions.edit}
                      onClose={() => setEditing(null)}
                    />
                  )}
                </CardContent>
              </Card>
            );
          };
          return data.items.length === 0 ? (
            <BrowserMessage>{m.profile_empty_list_message()}</BrowserMessage>
          ) : (
            <>
              {groups.ungrouped.length > 0 && (
                <div className="grid gap-3 md:grid-cols-2">
                  {groups.ungrouped.map(render)}
                </div>
              )}
              {groups.folders.map((folder) => (
                <section key={folder.id} className="space-y-2">
                  <h3 className="font-medium">{folder.name}</h3>
                  <div className="grid gap-3 md:grid-cols-2">
                    {folder.items.map(render)}
                  </div>
                </section>
              ))}
              {groups.transforms.length > 0 && (
                <section className="space-y-2">
                  <h3 className="font-medium">
                    {m.profile_chain_editor_title()}
                  </h3>
                  <div className="grid gap-3 md:grid-cols-2">
                    {groups.transforms.map(render)}
                  </div>
                </section>
              )}
            </>
          );
        }}
      </QueryValue>
    </div>
  );
}
