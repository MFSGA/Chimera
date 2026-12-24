import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { unwrapResult } from '../utils';
import { commands, type SkillAgent } from './bindings';

const integrationKey = ['getCliIntegration'] as const;

/** Re-read the CLI and agent folders after external changes and on desktop focus. */
export function useCliIntegration({
  enabled = true,
}: { enabled?: boolean } = {}) {
  return useQuery({
    queryKey: integrationKey,
    queryFn: async () => unwrapResult(await commands.getCliIntegration()),
    enabled,
    refetchOnWindowFocus: 'always',
    retry: false,
  });
}

/** A lost reply can still mean a filesystem or registry write committed. */
export function useRefreshCliIntegration() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: integrationKey });
}

/** The native desktop adapter alone chooses the directory. */
export function useSetCliUserPath() {
  return useMutation({
    mutationKey: ['setCliUserPath'],
    mutationFn: async (enabled: boolean) =>
      unwrapResult(await commands.setCliUserPath(enabled)),
    retry: false,
    onSettled: useRefreshCliIntegration(),
  });
}

export function useInstallAgentSkill() {
  return useMutation({
    mutationKey: ['installAgentSkill'],
    mutationFn: async ({
      agent,
      force,
    }: {
      agent: SkillAgent;
      force: boolean;
    }) => unwrapResult(await commands.installAgentSkill(agent, force)),
    retry: false,
    onSettled: useRefreshCliIntegration(),
  });
}
