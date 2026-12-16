import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { unwrapResult } from '../utils';
import {
  commands,
  type CreateRemoteAccessTokenRequest,
  type HttpAccessConfig,
  type LocalSocketAccessConfig,
} from './bindings';

const settingsKey = ['remote-access', 'settings'] as const;
const statusKey = ['remote-access', 'http-status'] as const;
const socketKey = ['remote-access', 'socket-status'] as const;
const certificateKey = ['remote-access', 'certificate'] as const;
const tokensKey = ['remote-access', 'tokens'] as const;
const sessionsKey = ['remote-access', 'sessions'] as const;

/** Read committed settings independently of the legacy, unprivileged app-config view. */
export function useRemoteAccess() {
  const queryClient = useQueryClient();
  const settings = useQuery({
    queryKey: settingsKey,
    queryFn: async () => unwrapResult(await commands.getRemoteAccessSettings()),
  });
  const status = useQuery({
    queryKey: statusKey,
    queryFn: async () => unwrapResult(await commands.getHttpServerStatus()),
    refetchInterval: 2000,
  });
  const socketStatus = useQuery({
    queryKey: socketKey,
    queryFn: async () => unwrapResult(await commands.getLocalSocketStatus()),
    refetchInterval: 2000,
  });
  const invalidate = () =>
    Promise.all(
      [settingsKey, statusKey, socketKey, certificateKey].map((queryKey) =>
        queryClient.invalidateQueries({ queryKey }),
      ),
    );
  // The command replaces the section. Read the committed value when the serialized mutation
  // starts, so overlapping edits from this page do not reuse an earlier rendered snapshot.
  const update = useMutation({
    mutationKey: ['remote-access', 'set-http'],
    scope: { id: 'remote-access-settings' },
    retry: false,
    mutationFn: async (patch: HttpAccessConfig) => {
      const current = unwrapResult(await commands.getRemoteAccessSettings());
      return unwrapResult(
        await commands.setRemoteAccess({
          ...current,
          http: { ...current.http, ...patch },
        }),
      );
    },
    onSuccess: invalidate,
  });
  const updateLocalSocket = useMutation({
    mutationKey: ['remote-access', 'set-socket'],
    scope: { id: 'remote-access-settings' },
    retry: false,
    mutationFn: async (patch: LocalSocketAccessConfig) => {
      const current = unwrapResult(await commands.getRemoteAccessSettings());
      return unwrapResult(
        await commands.setRemoteAccess({
          ...current,
          local_socket: { ...current.local_socket, ...patch },
        }),
      );
    },
    onSuccess: invalidate,
  });
  const resetCertificate = useMutation({
    mutationKey: ['remote-access', 'reset-certificate'],
    scope: { id: 'remote-access-settings' },
    retry: false,
    mutationFn: async () => unwrapResult(await commands.resetRemoteAccessTls()),
    onSuccess: invalidate,
  });
  return {
    settings,
    status,
    socketStatus,
    http: settings.data?.http,
    localSocket: settings.data?.local_socket,
    update,
    updateLocalSocket,
    resetCertificate,
  };
}

export function useRemoteAccessCertificate() {
  const query = useQuery({
    queryKey: certificateKey,
    queryFn: async () =>
      unwrapResult(await commands.getRemoteAccessCertificate()),
  });
  return { query };
}

/** Fresh interface networks, not a cached scan of a previous connection. */
export function useLocalNetworks({ enabled }: { enabled: boolean }) {
  return useQuery({
    queryKey: ['remote-access', 'local-networks'],
    queryFn: async () => unwrapResult(await commands.listLocalNetworks()),
    enabled,
    staleTime: 0,
  });
}

/** The returned secret belongs to the create mutation, never the token-list cache. */
export function useRemoteAccessTokens() {
  const queryClient = useQueryClient();
  const query = useQuery({
    queryKey: tokensKey,
    queryFn: async () => unwrapResult(await commands.listRemoteAccessTokens()),
  });
  const create = useMutation({
    mutationKey: ['remote-access', 'create-token'],
    mutationFn: async (request: CreateRemoteAccessTokenRequest) =>
      unwrapResult(await commands.createRemoteAccessToken(request)),
    gcTime: 0,
    retry: false,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: tokensKey }),
  });
  const revoke = useMutation({
    mutationKey: ['remote-access', 'revoke-token'],
    retry: false,
    mutationFn: async (id: string) =>
      unwrapResult(await commands.revokeRemoteAccessToken(id)),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: tokensKey }),
        queryClient.invalidateQueries({ queryKey: sessionsKey }),
      ]),
  });
  return { query, create, revoke };
}

export function useRemoteBrowserSessions() {
  const queryClient = useQueryClient();
  const query = useQuery({
    queryKey: sessionsKey,
    queryFn: async () =>
      unwrapResult(await commands.listRemoteBrowserSessions()),
    refetchInterval: 10_000,
  });
  const revoke = useMutation({
    mutationKey: ['remote-access', 'revoke-session'],
    retry: false,
    mutationFn: async (id: string) =>
      unwrapResult(await commands.revokeRemoteBrowserSession(id)),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: sessionsKey }),
  });
  return { query, revoke };
}
