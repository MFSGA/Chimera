import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { SkillAgent } from './bindings';
import { nativeCommands as commands } from './rpc-transport/native';

const integrationKey = ['getCliIntegration'] as const;

/** Re-read the CLI and agent folders after external changes and on desktop focus. */
export function useCliIntegration({
  enabled = true,
}: { enabled?: boolean } = {}) {
  return useQuery({
    queryKey: integrationKey,
    queryFn: commands.getCliIntegration,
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
    mutationFn: commands.setCliUserPath,
    retry: false,
    onSettled: useRefreshCliIntegration(),
  });
}

export function useInstallAgentSkill() {
  return useMutation({
    mutationKey: ['installAgentSkill'],
    mutationFn: ({ agent, force }: { agent: SkillAgent; force: boolean }) =>
      commands.installAgentSkill(agent, force),
    retry: false,
    onSettled: useRefreshCliIntegration(),
  });
}
