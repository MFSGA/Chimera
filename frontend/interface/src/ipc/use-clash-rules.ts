import { useQuery } from '@tanstack/react-query';
import { useRpc } from '../provider/rpc-provider';
import { queries } from './query-bindings.js';

export const useClashRules = (options: { enabled?: boolean } = {}) => {
  const rpc = useRpc();
  return useQuery({
    queryKey: queries.clashApiGetRules().queryKey,
    queryFn: rpc.clashApiGetRules,
    ...options,
  });
};
