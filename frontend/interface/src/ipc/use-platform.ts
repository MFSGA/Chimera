import { unwrapResult } from '@interface/utils';
import { useMutation, useQuery } from '@tanstack/react-query';
import { commands } from './bindings';
import { IS_APPIMAGE_QUERY_KEY } from './consts';
import { nativeCommands } from './rpc-transport/native';
import { useRefreshCliIntegration } from './use-cli-integration';

export const useIsAppImage = () => {
  return useQuery({
    queryKey: [IS_APPIMAGE_QUERY_KEY],
    queryFn: async () => unwrapResult(await commands.isAppimage()),
    staleTime: Infinity,
  });
};

/** Native installation only. A lost response must not replay filesystem placement. */
export const useInstallCli = () =>
  useMutation({
    mutationKey: ['install-cli'],
    mutationFn: nativeCommands.installCli,
    retry: false,
    onSettled: useRefreshCliIntegration(),
  });
