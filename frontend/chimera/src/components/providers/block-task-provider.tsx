import {
  createContext,
  useContext,
  useState,
  useSyncExternalStore,
  type PropsWithChildren,
} from 'react';
import { useLockFn } from '@/hooks/use-lock-fn';
import { createBlockTaskStore, type BlockTask } from './block-task-store';

const BlockContext = createContext<ReturnType<
  typeof createBlockTaskStore
> | null>(null);

const useBlockTaskStore = () => {
  const store = useContext(BlockContext);

  if (!store) {
    throw new Error('useBlockContext must be used within a BlockProvider');
  }

  return store;
};

export const useBlockTaskContext = () => {
  const store = useBlockTaskStore();

  const tasks = useSyncExternalStore(store.subscribe, store.getTasks);

  return {
    tasks,
    run: store.run,
    getTask: (key: string): BlockTask | undefined => tasks[key],
    clearTask: store.clearTask,
  };
};

export const useBlockTask = <T, Args extends unknown[] = []>(
  key: string,
  fn: (...args: Args) => Promise<T>,
) => {
  const store = useBlockTaskStore();

  const task = useSyncExternalStore(
    store.subscribe,
    () => store.getTasks()[key],
  );

  const execute = useLockFn(async (...args: Args) => {
    return await store.run(key, () => fn(...args));
  });

  return {
    execute,
    isPending: task?.status === 'pending',
    isSuccess: task?.status === 'success',
    isError: task?.status === 'error',
    data: task?.data,
    error: task?.error,
  };
};

export const BlockTaskProvider = ({ children }: PropsWithChildren) => {
  const [store] = useState(createBlockTaskStore);

  return (
    <BlockContext.Provider value={store}>{children}</BlockContext.Provider>
  );
};
