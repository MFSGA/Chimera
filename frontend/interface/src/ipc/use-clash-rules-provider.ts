import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
  type InfiniteData,
} from '@tanstack/react-query';
import { useQueryApi, useRpc } from '../provider/rpc-provider';
import { unwrapResult } from '../utils';
import {
  type RuleProviderContentPage,
  type RuleProviderContentQuery,
  type RuleProviderItem,
} from './bindings';
import { mutations, queries } from './query-bindings.js';
import { invokeMutation, invokeQuery } from './query-options.js';

export type ClashRulesProviderQueryItem = RuleProviderItem;

export type ClashRulesProviderQuery = Record<
  string,
  ClashRulesProviderQueryItem
>;

export const RULE_PROVIDER_CONTENT_PAGE_SIZE = 200;

export const useClashRulesProvider = (
  options: { refetchInterval?: number | false; enabled?: boolean } = {},
) => {
  const rpc = useRpc();
  const providerQuery = queries.clashApiGetProvidersRules();
  return useQuery({
    ...options,
    queryKey: providerQuery.queryKey,
    queryFn: async (): Promise<ClashRulesProviderQuery> =>
      (await rpc.clashApiGetProvidersRules()).providers,
  });
};

export const useClashRuleProviderContent = (
  name: string,
  options: {
    search?: string;
    limit?: number;
    enabled?: boolean;
  } = {},
) => {
  const api = useQueryApi();
  const normalizedSearch = options.search?.trim()
    ? options.search.trim()
    : null;
  const limit = options.limit ?? RULE_PROVIDER_CONTENT_PAGE_SIZE;

  return useInfiniteQuery({
    queryKey: [
      ...api.queryKeys.clashApiGetRuleProviderContent(),
      { name, limit, search: normalizedSearch },
    ],
    initialPageParam: 0,
    enabled: Boolean(name) && (options.enabled ?? true),
    // Keep the previous page on screen while filtering the same provider so
    // search updates never collapse the virtualized list into a spinner.
    placeholderData: (
      previousData: InfiniteData<RuleProviderContentPage, number> | undefined,
      previousQuery,
    ) => {
      const prevParams = previousQuery?.queryKey.at(-1) as
        { name?: string } | undefined;
      return prevParams?.name === name ? previousData : undefined;
    },
    queryFn: async ({ pageParam }): Promise<RuleProviderContentPage> => {
      const query: RuleProviderContentQuery = {
        name,
        offset: pageParam,
        limit,
        search: normalizedSearch,
      };
      return await invokeQuery(
        api.queries.clashApiGetRuleProviderContent(query),
      );
    },
    getNextPageParam: (lastPage) => {
      if (lastPage.status !== 'ready') {
        return undefined;
      }
      const nextOffset = lastPage.offset + lastPage.entries.length;
      return nextOffset < lastPage.matchedRules ? nextOffset : undefined;
    },
  });
};

export const useUpdateClashRulesProvider = () => {
  const api = useQueryApi();
  const queryClient = useQueryClient();
  const updateProvidersRules = mutations.clashApiUpdateProvidersRules;
  return useMutation({
    mutationKey: updateProvidersRules.mutationKey,
    mutationFn: async (name: string) =>
      unwrapResult(await invokeMutation(updateProvidersRules, [name])),
    onSuccess: async () => {
      // An initial read has no data yet. Invalidating it alone would reuse
      // the pre-update promise instead of fetching the new provider.
      const keys = [
        queries.clashApiGetProvidersRules().queryKey,
        api.queryKeys.clashApiGetRuleProviderContent(),
      ];
      await Promise.all(
        keys.map(async (queryKey) => {
          await queryClient.cancelQueries({ queryKey });
          await queryClient.invalidateQueries({ queryKey });
        }),
      );
    },
  });
};
