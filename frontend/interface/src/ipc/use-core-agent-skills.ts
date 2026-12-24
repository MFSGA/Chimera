import { useQuery } from '@tanstack/react-query';
import { unwrapResult } from '../utils';
import { commands, type ClashCore_Serialize } from './bindings';

/** Native integration shows host paths. The WebUI uses the separate summary query. */
export const useCoreAgentSkills = (core?: ClashCore_Serialize | null) =>
  useQuery({
    queryKey: ['getCoreAgentSkills', core],
    queryFn: async () =>
      core ? unwrapResult(await commands.getCoreAgentSkills(core)) : [],
    enabled: !!core,
  });
