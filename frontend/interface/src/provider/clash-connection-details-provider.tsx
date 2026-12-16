import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type PropsWithChildren,
} from 'react';
import {
  commands,
  type ClashConnectionDetails,
  type ClashConnectionsConnectorState,
} from '../ipc/bindings';
import {
  createConnectionDetailsTransport,
  detectRuntime,
} from '../ipc/rpc-transport';
import { unwrapResult } from '../utils';
import { useRpc } from './rpc-provider';

type Registrar = () => () => void;
const RegistrarContext = createContext<Registrar | null>(null);

type ConnectionDetailsState = {
  frame: ClashConnectionDetails | null;
  status: 'idle' | 'connecting' | 'connected' | 'error';
  connectorState: ClashConnectionsConnectorState;
  error: unknown;
  retry: () => void;
};
const FrameContext = createContext<ConnectionDetailsState | null>(null);

/** Latest detail frame shared by every Main/Legacy Connections consumer. */
export const useClashConnectionDetails = () => {
  const register = useContext(RegistrarContext);
  const details = useContext(FrameContext);
  if (!register || !details) {
    throw new Error('useClashConnectionDetails requires its shared provider');
  }
  useEffect(() => register(), [register]);
  return {
    data: details.frame,
    isLoading: details.frame === null,
    status: details.status,
    connectorState: details.connectorState,
    error: details.error,
    retry: details.retry,
  };
};

/** Keeps an exiting/animated page from following new high-frequency frames. */
export function ClashConnectionDetailsFreezeBoundary({
  frozen,
  children,
}: PropsWithChildren<{ frozen: boolean }>) {
  const live = useContext(FrameContext);
  const [captured, setCaptured] = useState<ConnectionDetailsState | null>(null);
  if (frozen && captured === null) {
    setCaptured(live);
  } else if (!frozen && captured !== null) {
    setCaptured(null);
  }
  return (
    <FrameContext.Provider value={frozen ? (captured ?? live) : live}>
      {children}
    </FrameContext.Provider>
  );
}

export function ClashConnectionDetailsProvider({
  connectorState,
  enabled = true,
  children,
}: PropsWithChildren<{
  connectorState: ClashConnectionsConnectorState;
  enabled?: boolean;
}>) {
  const rpc = useRpc();
  const [subscribers, setSubscribers] = useState(0);
  const [frame, setFrame] = useState<ClashConnectionDetails | null>(null);
  const [status, setStatus] =
    useState<ConnectionDetailsState['status']>('idle');
  const [error, setError] = useState<unknown>(null);
  const [retries, setRetries] = useState(0);

  const register = useCallback<Registrar>(() => {
    setSubscribers((value) => value + 1);
    return () => setSubscribers((value) => value - 1);
  }, []);
  const retry = useCallback(() => setRetries((value) => value + 1), []);

  useEffect(() => {
    if (!enabled || connectorState !== 'connected') {
      setFrame(null);
      setStatus('idle');
      setError(null);
    }
  }, [connectorState, enabled]);

  const hasSubscribers = subscribers > 0;
  useEffect(() => {
    if (!enabled || !hasSubscribers || connectorState !== 'connected') {
      return;
    }

    setFrame(null);
    setStatus('connecting');
    setError(null);
    const runtime = detectRuntime();
    const transport = createConnectionDetailsTransport<ClashConnectionDetails>(
      runtime,
      {
        subscribe: async (channel) =>
          unwrapResult(await commands.subscribeClashConnectionDetails(channel)),
        unsubscribe: async (id) => {
          if (typeof id !== 'number') {
            throw new Error('Invalid native subscription ID');
          }
          return unwrapResult(
            await commands.unsubscribeClashConnectionDetails(id),
          );
        },
      },
      { probeAuth: rpc.rpcDescribe },
    );
    const release = transport.listen({
      onOpen: () => {
        setStatus('connecting');
        setError(null);
      },
      onMessage: (value) => {
        setFrame(value);
        setStatus('connected');
        setError(null);
      },
      onError: (reason) => {
        setFrame(null);
        setError(reason);
        setStatus('error');
      },
    });
    return () => {
      release();
      setFrame(null);
      setStatus('idle');
      setError(null);
    };
  }, [connectorState, hasSubscribers, retries, rpc, enabled]);

  const value = useMemo(
    () => ({
      frame: enabled ? frame : null,
      status: enabled ? status : ('idle' as const),
      connectorState,
      error: enabled ? error : null,
      retry,
    }),
    [frame, status, connectorState, error, retry, enabled],
  );

  return (
    <RegistrarContext.Provider value={register}>
      <FrameContext.Provider value={value}>{children}</FrameContext.Provider>
    </RegistrarContext.Provider>
  );
}
