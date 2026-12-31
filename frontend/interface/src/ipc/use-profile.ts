import {
  useMutation,
  useQuery,
  useQueryClient,
  type QueryKey,
} from '@tanstack/react-query';
import { unwrapResult } from '../utils/index.js';
import {
  type FolderId,
  type MutationOutcome,
  type NewProfileRequest_Deserialize,
  type ProfileDefinition_Deserialize,
  type ProfileDocument_Serialize,
  type ProfileId,
  type ProfileItem_Serialize,
  type ProfileLayout,
  type ProfileMetadataPatch_Deserialize,
  type ProfileSource_Serialize,
  type ProxyGroupLayout,
  type RemoteProfileImportMode,
  type RemoteProfileOptionsPatch_Deserialize,
  type TransformKind,
} from './bindings.js';
import { remoteProfileDefinitionOf } from './profile-definition.js';
import { applyProfileLayout } from './profile-folders.js';
import { applyProxyGroupLayout } from './proxy-group-layout.js';
import { mutations, queries } from './query-bindings.js';
import { invokeMutation, invokeQuery } from './query-options.js';

export const isConfigItem = (
  item: ProfileItem_Serialize,
): item is Extract<ProfileItem_Serialize, { type: 'config' }> =>
  item.type === 'config';

export const isTransformItem = (
  item: ProfileItem_Serialize,
): item is Extract<ProfileItem_Serialize, { type: 'transform' }> =>
  item.type === 'transform';

export const isFileConfigItem = (
  item: ProfileItem_Serialize,
): item is Extract<ProfileItem_Serialize, { type: 'config' }> & {
  config: Extract<
    Extract<ProfileItem_Serialize, { type: 'config' }>['config'],
    { type: 'file' }
  >;
} => isConfigItem(item) && item.config.type === 'file';

export const getProfileSource = (
  item: ProfileItem_Serialize,
): ProfileSource_Serialize | undefined => {
  if (isFileConfigItem(item)) return item.config.source;
  if (isTransformItem(item)) return item.transform.source;
  return undefined;
};

export const getRemoteSource = (
  item: ProfileItem_Serialize,
): Extract<ProfileSource_Serialize, { type: 'remote' }> | undefined => {
  const source = getProfileSource(item);
  return source?.type === 'remote' ? source : undefined;
};

export const isRemoteItem = (item: ProfileItem_Serialize): boolean =>
  getRemoteSource(item) !== undefined;

export const scopedTransformsOf = (
  item: ProfileItem_Serialize,
): ProfileId[] => {
  if (!isConfigItem(item)) return [];
  return item.config.transforms ?? [];
};

export { remoteProfileDefinitionOf };

export interface ProfileHelperFn {
  view: () => Promise<unknown>;
  update: (
    option?: RemoteProfileOptionsPatch_Deserialize | null,
  ) => Promise<MutationOutcome<null>>;
  drop: () => Promise<MutationOutcome<null>>;
}

export type ProfileQueryResultItem = ProfileItem_Serialize &
  Partial<ProfileHelperFn>;

/** Independent cache snapshot shape, not a recursive ReturnType<typeof useProfile>. */
type ProfileQueryData = Omit<ProfileDocument_Serialize, 'items'> & {
  items: ProfileQueryResultItem[];
};

export type ProfileQueryResult = NonNullable<
  ReturnType<typeof useProfile>['query']['data']
>;

export type CreateParams =
  | {
      type: 'url';
      data: {
        url: string;
        name?: string | null;
        option?: RemoteProfileOptionsPatch_Deserialize | null;
        mode?: RemoteProfileImportMode;
        transform?: TransformKind | null;
        /** Folder to receive the new Config in the same durable commit. */
        folder?: FolderId | null;
      };
    }
  | {
      type: 'manual';
      data: {
        request: NewProfileRequest_Deserialize;
        fileData: string | null;
      };
    };

/** One fresh download per explicit import attempt; never refetch on focus. */
export const useProfileUrlProbe = (
  probe: {
    url: string;
    option: RemoteProfileOptionsPatch_Deserialize | null;
    attempt: number;
  } | null,
) => {
  const options = queries.probeProfileUrl(
    probe?.url ?? '',
    probe?.option ?? null,
  );
  return useQuery({
    queryKey: [...options.queryKey, probe?.attempt],
    queryFn: async () => unwrapResult(await invokeQuery(options)),
    enabled: probe !== null,
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  });
};

/** Read the same identity when a task settles, even after its page unmounts. */
export const currentProfileUid = (client: ReturnType<typeof useQueryClient>) =>
  client.getQueryData<ProfileDocument_Serialize>(queries.getProfiles().queryKey)
    ?.current;

/** A successful document can omit current when no config is selected. */
export const useCurrentProfileUidQuery = (enabled = true) => {
  const profilesOptions = queries.getProfiles();
  return useQuery({
    queryKey: profilesOptions.queryKey,
    queryFn: async () => unwrapResult(await invokeQuery(profilesOptions)),
    select: (data) => data?.current,
    enabled,
  });
};

/** The active config's uid; subscribes to the shared Profiles query cache. */
export const useCurrentProfileUid = () => useCurrentProfileUidQuery().data;

export const useProfile = (options?: {
  enabled?: boolean;
  without_helper_fn?: boolean;
  /** Optional low-frequency refresh for dashboard subscription summaries. */
  refetchInterval?: number | false;
}) => {
  const queryClient = useQueryClient();
  const profilesOptions = queries.getProfiles();
  const importProfile = mutations.importProfile;
  const importProfileWithMode = mutations.importProfileWithMode;
  const createProfile = mutations.createProfile;
  const updateProfile = mutations.updateProfile;
  const patchProfileMetadata = mutations.patchProfileMetadata;
  const patchRemoteProfileOptions = mutations.patchRemoteProfileOptions;
  const replaceProfileDefinition = mutations.replaceProfileDefinition;
  const viewProfile = mutations.viewProfile;
  const activateProfile = mutations.activateProfile;
  const setProfileValidFields = mutations.setProfileValidFields;
  const setGlobalTransformsMutation = mutations.setGlobalTransforms;
  const reorderProfilesByList = mutations.reorderProfilesByList;
  const setProfileLayout = mutations.setProfileLayout;
  const createProfileFolder = mutations.createProfileFolder;
  const setProxyGroupLayoutMutation = mutations.setProxyGroupLayout;
  const createProxyGroupFolderMutation = mutations.createProxyGroupFolder;
  const deleteProfile = mutations.deleteProfile;
  const invalidate = () =>
    queryClient.invalidateQueries({ queryKey: profilesOptions.queryKey });

  const query = useQuery({
    enabled: options?.enabled,
    queryKey: profilesOptions.queryKey,
    refetchInterval: options?.refetchInterval,
    queryFn: async () => {
      const result = unwrapResult(await invokeQuery(profilesOptions));
      if (!result) return undefined;
      const items = result.items ?? [];
      if (options?.without_helper_fn) return { ...result, items };
      return {
        ...result,
        items: items.map((item) => ({
          ...item,
          view: () => invokeMutation(viewProfile, { uid: item.uid }),
          update: (option?: RemoteProfileOptionsPatch_Deserialize | null) =>
            update.mutateAsync({ uid: item.uid, option: option ?? null }),
          drop: () => drop.mutateAsync(item.uid),
        })),
      };
    },
  });

  const create = useMutation({
    mutationKey: createProfile.mutationKey,
    mutationFn: async (params: CreateParams) => {
      if (params.type === 'url') {
        if (params.data.mode) {
          if (params.data.transform) {
            throw new Error('Direct import mode supports Config profiles only');
          }
          return unwrapResult(
            await invokeMutation(importProfileWithMode, [
              params.data.url,
              params.data.name ?? null,
              params.data.option ?? null,
              params.data.mode,
              params.data.folder ?? null,
            ]),
          );
        }
        return unwrapResult(
          await invokeMutation(importProfile, [
            params.data.url,
            params.data.name ?? null,
            params.data.option ?? null,
            params.data.transform ?? null,
            params.data.folder ?? null,
          ]),
        );
      }
      return unwrapResult(
        await invokeMutation(createProfile, [
          params.data.request,
          params.data.fileData,
        ]),
      );
    },
    onSuccess: invalidate,
  });

  const update = useMutation({
    mutationKey: updateProfile.mutationKey,
    mutationFn: async ({
      uid,
      option,
    }: {
      uid: ProfileId;
      option?: RemoteProfileOptionsPatch_Deserialize | null;
    }) =>
      unwrapResult(await invokeMutation(updateProfile, [uid, option ?? null])),
    onSuccess: invalidate,
  });

  const patchMetadata = useMutation({
    mutationKey: patchProfileMetadata.mutationKey,
    mutationFn: async ({
      uid,
      patch,
    }: {
      uid: ProfileId;
      patch: ProfileMetadataPatch_Deserialize;
    }) =>
      unwrapResult(await invokeMutation(patchProfileMetadata, [uid, patch])),
    onSuccess: invalidate,
  });

  const patchRemoteOptions = useMutation({
    mutationKey: patchRemoteProfileOptions.mutationKey,
    mutationFn: async ({
      uid,
      patch,
    }: {
      uid: ProfileId;
      patch: RemoteProfileOptionsPatch_Deserialize;
    }) =>
      unwrapResult(
        await invokeMutation(patchRemoteProfileOptions, [uid, patch]),
      ),
    onSuccess: invalidate,
  });

  const replaceDefinition = useMutation({
    mutationKey: replaceProfileDefinition.mutationKey,
    mutationFn: async ({
      uid,
      definition,
    }: {
      uid: ProfileId;
      definition: ProfileDefinition_Deserialize;
    }) =>
      unwrapResult(
        await invokeMutation(replaceProfileDefinition, [uid, definition]),
      ),
    onSuccess: invalidate,
  });

  const activate = useMutation({
    mutationKey: activateProfile.mutationKey,
    mutationFn: async (uid: ProfileId | null) =>
      unwrapResult(await invokeMutation(activateProfile, [uid])),
    onSuccess: invalidate,
  });

  const setValidFields = useMutation({
    mutationKey: setProfileValidFields.mutationKey,
    mutationFn: async (fields: string[]) =>
      unwrapResult(await invokeMutation(setProfileValidFields, [fields])),
    onSuccess: invalidate,
  });

  const setGlobalTransforms = useMutation({
    mutationKey: setGlobalTransformsMutation.mutationKey,
    mutationFn: async (ids: ProfileId[]) =>
      unwrapResult(await invokeMutation(setGlobalTransformsMutation, [ids])),
    onSuccess: invalidate,
  });

  const sort = useMutation({
    mutationKey: reorderProfilesByList.mutationKey,
    mutationFn: async (uids: ProfileId[]) =>
      unwrapResult(await invokeMutation(reorderProfilesByList, [uids])),
    onSuccess: invalidate,
  });

  // Match ref: serialize layout edits and keep the Profile list responsive.
  // Domain refusals roll back the optimistic change; the final mutation
  // invalidates the cache so the committed server document wins.
  const setLayout = useMutation({
    mutationKey: setProfileLayout.mutationKey,
    scope: { id: 'profile-layout' },
    mutationFn: async (layout: ProfileLayout) =>
      unwrapResult(await invokeMutation(setProfileLayout, [layout])),
    onMutate: async (layout) => {
      const queryKey: QueryKey = profilesOptions.queryKey;
      await queryClient.cancelQueries({ queryKey });
      const previous = queryClient.getQueryData<ProfileQueryData>(queryKey);
      if (previous) {
        queryClient.setQueryData<ProfileQueryData>(
          queryKey,
          applyProfileLayout(previous, layout),
        );
      }
      return { previous };
    },
    onError: (_error, _layout, context) => {
      if (context?.previous) {
        queryClient.setQueryData<ProfileQueryData>(
          profilesOptions.queryKey,
          context.previous,
        );
      }
    },
    onSettled: () => {
      const queued = queryClient.isMutating({
        mutationKey: setProfileLayout.mutationKey,
      });
      return queued > 1 ? undefined : invalidate();
    },
  });

  const createFolder = useMutation({
    mutationKey: createProfileFolder.mutationKey,
    mutationFn: async ({
      name,
      members,
    }: {
      name: string;
      members: ProfileId[];
    }) =>
      unwrapResult(await invokeMutation(createProfileFolder, [name, members])),
    onSuccess: invalidate,
  });

  // The proxy group arrangement is presentation-only, and its mutation must
  // stay serialized with an optimistic document visible to every UI window.
  const setProxyGroupLayout = useMutation({
    mutationKey: setProxyGroupLayoutMutation.mutationKey,
    scope: { id: 'proxy-group-layout' },
    mutationFn: async ({
      profile,
      layout,
    }: {
      profile: ProfileId;
      layout: ProxyGroupLayout;
    }) =>
      unwrapResult(
        await invokeMutation(setProxyGroupLayoutMutation, [profile, layout]),
      ),
    onMutate: async ({ profile, layout }) => {
      const queryKey = profilesOptions.queryKey;
      await queryClient.cancelQueries({ queryKey });
      const previous = queryClient.getQueryData<ProfileQueryData>(queryKey);
      if (previous) {
        queryClient.setQueryData<ProfileQueryData>(
          queryKey,
          applyProxyGroupLayout(previous, profile, layout),
        );
      }
      return { previous };
    },
    onError: (_error, _args, context) => {
      if (context?.previous) {
        queryClient.setQueryData<ProfileQueryData>(
          profilesOptions.queryKey,
          context.previous,
        );
      }
    },
    onSettled: () => {
      const queued = queryClient.isMutating({
        mutationKey: setProxyGroupLayoutMutation.mutationKey,
      });
      return queued > 1 ? undefined : invalidate();
    },
  });

  const createProxyGroupFolder = useMutation({
    mutationKey: createProxyGroupFolderMutation.mutationKey,
    mutationFn: async ({
      profile,
      name,
      members,
    }: {
      profile: ProfileId;
      name: string;
      members: string[];
    }) =>
      unwrapResult(
        await invokeMutation(createProxyGroupFolderMutation, [
          profile,
          name,
          members,
        ]),
      ),
    onSuccess: invalidate,
  });

  const drop = useMutation({
    mutationKey: deleteProfile.mutationKey,
    mutationFn: async (uid: ProfileId) =>
      unwrapResult(await invokeMutation(deleteProfile, [uid])),
    onSuccess: invalidate,
  });

  return {
    query,
    create,
    update,
    patchMetadata,
    patchRemoteOptions,
    replaceDefinition,
    activate,
    setValidFields,
    setGlobalTransforms,
    sort,
    setLayout,
    createFolder,
    setProxyGroupLayout,
    createProxyGroupFolder,
    drop,
  };
};
