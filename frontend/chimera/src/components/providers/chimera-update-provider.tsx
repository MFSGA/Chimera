import {
  commands,
  events,
  unwrapResult,
  type AppUpdatePhase,
  type AppUpdateSnapshot,
} from '@chimera/interface';
import {
  createContext,
  PropsWithChildren,
  use,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import packageJson from '@root/package.json';

const terminalCheckPhases: AppUpdatePhase[] = [
  'up_to_date',
  'available',
  'downloading',
  'ready',
  'failed',
];

const ChimeraUpdateContext = createContext<{
  currentVersion: string;
  snapshot: AppUpdateSnapshot | null;
  hasNewVersion: boolean;
  isChecking: boolean;
  isBusy: boolean;
  isSupported: boolean;
  isReady: boolean;
  isLoading: boolean;
  isPending: boolean;
  loadError: string | null;
  refresh: () => Promise<AppUpdateSnapshot>;
  startCheck: () => Promise<AppUpdateSnapshot>;
  checkNewVersion: () => Promise<AppUpdateSnapshot>;
  downloadUpdate: () => Promise<AppUpdateSnapshot>;
  cancelDownload: () => Promise<AppUpdateSnapshot>;
  installUpdate: () => Promise<AppUpdateSnapshot>;
  discardUpdate: () => Promise<AppUpdateSnapshot>;
} | null>(null);

export const useChimeraUpdate = () => {
  const context = use(ChimeraUpdateContext);

  if (!context) {
    throw new Error(
      'useChimeraUpdate must be used within a ChimeraUpdateProvider',
    );
  }

  return context;
};

export default function ChimeraUpdateProvider({ children }: PropsWithChildren) {
  const [snapshot, setSnapshot] = useState<AppUpdateSnapshot | null>(null);
  const snapshotRef = useRef<AppUpdateSnapshot | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [isPending, setIsPending] = useState(false);
  const pending = useRef(false);
  const mounted = useRef(false);

  const publish = useCallback((next: AppUpdateSnapshot) => {
    const previous = snapshotRef.current;
    if (previous && next.revision < previous.revision) return;
    snapshotRef.current = next;
    if (mounted.current) {
      setSnapshot(next);
      setLoadError(null);
      setIsLoading(false);
    }
  }, []);

  const refresh = useCallback(async () => {
    const baseline = snapshotRef.current;
    try {
      const next = unwrapResult(await commands.getAppUpdateState());
      publish(next);
      return next;
    } catch (error) {
      if (mounted.current && snapshotRef.current === baseline) {
        setLoadError(String(error));
        setIsLoading(false);
      }
      throw error;
    }
  }, [publish]);

  useEffect(() => {
    mounted.current = true;
    let active = true;
    let unlisten: (() => void) | undefined;
    let reconnect: number | undefined;
    const connect = async () => {
      try {
        const dispose = await events.appUpdateStateChanged.listen(
          ({ payload }) => {
            if (active) publish(payload);
          },
        );
        if (!active) {
          dispose();
          return;
        }
        unlisten = dispose;
      } catch {
        if (active) reconnect = window.setTimeout(connect, 2_000);
      }
      // Subscribe before the initial read to close the event/snapshot gap.
      if (active) await refresh().catch(() => {});
    };
    void connect();
    const onFocus = () => void refresh().catch(() => {});
    window.addEventListener('focus', onFocus);
    return () => {
      active = false;
      mounted.current = false;
      unlisten?.();
      if (reconnect !== undefined) window.clearTimeout(reconnect);
      window.removeEventListener('focus', onFocus);
    };
  }, [publish, refresh]);

  const runCommand = useCallback(
    async (command: () => ReturnType<typeof commands.downloadAppUpdate>) => {
      if (pending.current) {
        throw new Error('An update request is already pending');
      }
      pending.current = true;
      setIsPending(true);
      try {
        const next = unwrapResult(await command());
        if (!('endpoints' in next)) return await refresh();
        publish(next);
        return next;
      } catch (error) {
        // A missing reply does not prove the command was rejected.
        await refresh().catch(() => {});
        throw error;
      } finally {
        pending.current = false;
        if (mounted.current) setIsPending(false);
      }
    },
    [publish, refresh],
  );

  const startCheck = useCallback(
    () => runCommand(commands.checkAppUpdate),
    [runCommand],
  );

  const checkNewVersion = useCallback(async () => {
    const baseline = snapshotRef.current?.revision ?? 0;
    let finish!: (value: AppUpdateSnapshot) => void;
    const completed = new Promise<AppUpdateSnapshot>((resolve) => {
      finish = resolve;
    });
    const unlisten = await events.appUpdateStateChanged.listen(
      ({ payload }) => {
        publish(payload);
        if (
          payload.revision > baseline &&
          terminalCheckPhases.includes(payload.phase)
        ) {
          finish(payload);
        }
      },
    );
    let timeoutId: number | undefined;

    try {
      const started = await startCheck();
      if (terminalCheckPhases.includes(started.phase)) return started;

      return await Promise.race([
        completed,
        new Promise<AppUpdateSnapshot>((resolve) => {
          timeoutId = window.setTimeout(() => {
            const current = snapshotRef.current;
            if (current) resolve(current);
            else resolve(started);
          }, 45_000);
        }),
      ]);
    } finally {
      unlisten();
      if (timeoutId !== undefined) window.clearTimeout(timeoutId);
    }
  }, [publish, startCheck]);

  const downloadUpdate = useCallback(
    () => runCommand(commands.downloadAppUpdate),
    [runCommand],
  );
  const cancelDownload = useCallback(
    () => runCommand(commands.cancelAppUpdateDownload),
    [runCommand],
  );
  const installUpdate = useCallback(
    () => runCommand(commands.installAppUpdate),
    [runCommand],
  );
  const discardUpdate = useCallback(
    () => runCommand(commands.discardAppUpdatePackage),
    [runCommand],
  );

  const isSupported = snapshot?.supported ?? !WIN_PORTABLE;
  const isBusy =
    isPending ||
    (snapshot != null &&
      [
        'checking',
        'downloading',
        'cancelling',
        'verifying',
        'installing',
      ].includes(snapshot.phase));

  return (
    <ChimeraUpdateContext.Provider
      value={{
        currentVersion: packageJson.version,
        snapshot,
        hasNewVersion: Boolean(
          snapshot?.release &&
          snapshot.phase !== 'idle' &&
          snapshot.phase !== 'up_to_date',
        ),
        isReady: snapshot?.phase === 'ready',
        isLoading,
        isPending,
        loadError,
        refresh,
        startCheck,
        isChecking: snapshot?.phase === 'checking',
        isBusy,
        isSupported,
        checkNewVersion,
        downloadUpdate,
        cancelDownload,
        installUpdate,
        discardUpdate,
      }}
    >
      {children}
    </ChimeraUpdateContext.Provider>
  );
}
