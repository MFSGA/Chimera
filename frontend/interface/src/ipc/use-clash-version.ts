import { useQuery } from '@tanstack/react-query';
import { useRpc } from '../provider/rpc-provider';
import { CLASH_VERSION_QUERY_KEY } from './consts';

export const useClashVersion = () => {
  const rpc = useRpc();
  return useQuery({
    queryKey: [CLASH_VERSION_QUERY_KEY],
    queryFn: rpc.clashApiGetVersion,
  });
};
