import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type Context,
  type PropsWithChildren,
} from 'react';
import {
  type ClashWsEvent,
  type ClashWsKind,
  type ClashWsSnapshot,
} from '../ipc/bindings';
import { applyClashWsEvent } from './clash-ws-state';
import { useRpc } from './rpc-provider';

type History = Pick<ClashWsSnapshot, 'connections' | 'traffic' | 'memory'>;
type Status = {
  isLoading: boolean;
  connectorState: ClashWsSnapshot['state'];
  error: unknown;
  clearHistory: (kind: ClashWsKind) => Promise<void>;
  retrySnapshot: () => Promise<void>;
};
const ConnectionsContext = createContext<History['connections'] | null>(null);
const TrafficContext = createContext<History['traffic'] | null>(null);
const MemoryContext = createContext<History['memory'] | null>(null);
const StatusContext = createContext<Status | null>(null);
const historyContexts = {
  connections: ConnectionsContext,
  traffic: TrafficContext,
  memory: MemoryContext,
};
export function useClashWSHistory<K extends keyof History>(
  kind: K,
): History[K] {
  const history = useContext(
    historyContexts[kind] as Context<History[K] | null>,
  );
  if (!history) throw new Error('Clash ws hooks require ClashWSProvider');
  return history;
}
export function useClashWSStatus() {
  const status = useContext(StatusContext);
  if (!status) throw new Error('Clash ws hooks require ClashWSProvider');
  return status;
}
export function useClashWSContext() {
  return {
    ...useClashWSStatus(),
    connections: useClashWSHistory('connections'),
    traffic: useClashWSHistory('traffic'),
    memory: useClashWSHistory('memory'),
  };
}
type Values = {
  connections: History['connections'] | null;
  traffic: History['traffic'] | null;
  memory: History['memory'] | null;
  status: Status | null;
};
function ValuesProvider({
  values,
  children,
}: PropsWithChildren<{ values: Values }>) {
  return (
    <StatusContext.Provider value={values.status}>
      <ConnectionsContext.Provider value={values.connections}>
        <TrafficContext.Provider value={values.traffic}>
          <MemoryContext.Provider value={values.memory}>
            {children}
          </MemoryContext.Provider>
        </TrafficContext.Provider>
      </ConnectionsContext.Provider>
    </StatusContext.Provider>
  );
}
/** A leaving page keeps the stream samples it had before the route changed. */
export function ClashWSFreezeBoundary({
  frozen,
  children,
}: PropsWithChildren<{ frozen: boolean }>) {
  const live: Values = {
    connections: useContext(ConnectionsContext),
    traffic: useContext(TrafficContext),
    memory: useContext(MemoryContext),
    status: useContext(StatusContext),
  };
  const [captured, setCaptured] = useState<Values | null>(null);
  if (frozen && !captured) setCaptured(live);
  else if (!frozen && captured) setCaptured(null);
  return (
    <ValuesProvider values={frozen && captured ? captured : live}>
      {children}
    </ValuesProvider>
  );
}

export const ClashWSProvider = ({
  enabled = true,
  children,
}: PropsWithChildren<{ enabled?: boolean }>) => {
  const rpc = useRpc();
  const [snapshot, setSnapshot] = useState<ClashWsSnapshot>();
  const [isLoading, setIsLoading] = useState(enabled);
  const [error, setError] = useState<unknown>(null);
  const retry = useRef<() => Promise<void>>(async () => {});
  useEffect(() => {
    setSnapshot(undefined);
    setError(null);
    setIsLoading(enabled);
    if (!enabled) return;
    let disposed = false;
    let current: ClashWsSnapshot | undefined;
    let syncing = false;
    let syncRequested = false;
    let pending: ClashWsEvent[] = [];
    let unlisten: (() => void) | undefined;
    let subscribing = false;
    const resync = async () => {
      if (disposed || !unlisten) return;
      if (syncing) {
        syncRequested = true;
        return;
      }
      syncing = true;
      try {
        do {
          syncRequested = false;
          const result = await rpc.getClashWsSnapshot();
          if (disposed) return;
          if (!current || result.sequence >= current.sequence) current = result;
          const buffered = pending;
          pending = [];
          let gap = false;
          for (const event of buffered) {
            const next = applyClashWsEvent(current, event);
            if (!next) {
              gap = true;
              break;
            }
            current = next;
          }
          if (!gap && !syncRequested) break;
        } while (!disposed);
        setSnapshot(current);
        setError(null);
      } catch (cause) {
        if (!disposed) setError(cause);
      } finally {
        syncing = false;
        if (!disposed) setIsLoading(false);
      }
    };
    const subscribe = async () => {
      if (disposed || subscribing || unlisten) return;
      subscribing = true;
      try {
        const stop = await rpc.events.listen<ClashWsEvent>(
          'clash-ws-event',
          ({ payload }) => {
            if (disposed) return;
            if (syncing || !current) {
              pending = [...pending, payload].slice(-256);
              if (!syncing) void resync();
              return;
            }
            const next = applyClashWsEvent(current, payload);
            if (!next) {
              pending = [payload];
              void resync();
              return;
            }
            current = next;
            if (document.visibilityState !== 'hidden') setSnapshot(next);
          },
        );
        if (disposed) {
          stop();
          return;
        }
        unlisten = stop;
        await resync();
      } catch (cause) {
        if (!disposed) {
          setError(cause);
          setIsLoading(false);
        }
      } finally {
        subscribing = false;
      }
    };
    retry.current = async () => {
      setIsLoading(true);
      if (unlisten) await resync();
      else await subscribe();
    };
    const resume = () => {
      if (document.visibilityState !== 'hidden') {
        if (current) setSnapshot(current);
        void retry.current();
      }
    };
    const stopResync = rpc.events.listenResync(() => {
      void resync();
    });
    document.addEventListener('visibilitychange', resume);
    window.addEventListener('focus', resume);
    void subscribe();
    return () => {
      disposed = true;
      stopResync();
      unlisten?.();
      document.removeEventListener('visibilitychange', resume);
      window.removeEventListener('focus', resume);
      retry.current = async () => {};
    };
  }, [rpc, enabled]);
  const clearHistory = useCallback(
    async (kind: ClashWsKind) => {
      if (!enabled) throw new Error('Clash stream is disabled');
      await rpc.clearClashWsHistory(kind);
      await retry.current();
    },
    [rpc, enabled],
  );
  const retrySnapshot = useCallback(() => retry.current(), []);
  const connections = useMemo(
    () => snapshot?.connections ?? [],
    [snapshot?.connections],
  );
  const traffic = useMemo(() => snapshot?.traffic ?? [], [snapshot?.traffic]);
  const memory = useMemo(() => snapshot?.memory ?? [], [snapshot?.memory]);
  const connectorState = snapshot?.state ?? 'disconnected';
  const status = useMemo(
    () => ({ isLoading, connectorState, error, clearHistory, retrySnapshot }),
    [isLoading, connectorState, error, clearHistory, retrySnapshot],
  );
  return (
    <ValuesProvider values={{ connections, traffic, memory, status }}>
      {children}
    </ValuesProvider>
  );
};
