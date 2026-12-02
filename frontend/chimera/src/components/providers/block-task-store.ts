import { formatError } from '../../utils';

type BlockTaskStatus = 'idle' | 'pending' | 'success' | 'error';

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export interface BlockTask<T = any> {
  id: string;
  status: BlockTaskStatus;
  data?: T;
  error?: Error;
  startTime: number;
  endTime?: number;
}

interface BlockTaskStore {
  getTasks: () => Record<string, BlockTask>;
  subscribe: (listener: () => void) => () => void;
  run: <T>(key: string, fn: () => Promise<T>) => Promise<T>;
  clearTask: (key: string) => void;
}

// Hooks subscribe through useSyncExternalStore with a per-key snapshot, so a
// task update re-renders only the hooks reading that task instead of every
// consumer of the provider (e.g. every proxy node during a delay test).
export const createBlockTaskStore = (): BlockTaskStore => {
  let tasks: Record<string, BlockTask> = {};
  const listeners = new Set<() => void>();

  const setTask = (key: string, task: BlockTask | undefined) => {
    const next = { ...tasks };

    if (task) {
      next[key] = task;
    } else {
      delete next[key];
    }

    tasks = next;
    listeners.forEach((listener) => listener());
  };

  return {
    getTasks: () => tasks,
    subscribe: (listener) => {
      listeners.add(listener);

      return () => {
        listeners.delete(listener);
      };
    },
    run: async <T>(key: string, fn: () => Promise<T>): Promise<T> => {
      if (tasks[key]?.status === 'pending') {
        throw new Error('Task is already pending: ' + key);
      }
      const task: BlockTask<T> = {
        id: key,
        status: 'pending',
        startTime: Date.now(),
      };

      setTask(key, task);

      try {
        const data = await fn();

        setTask(key, {
          ...task,
          status: 'success',
          data,
          endTime: Date.now(),
        });

        return data;
      } catch (error) {
        setTask(key, {
          ...task,
          status: 'error',
          error:
            error instanceof Error
              ? error
              : new Error(formatError(error), { cause: error }),
          endTime: Date.now(),
        });

        throw error;
      }
    },
    clearTask: (key) => {
      if (tasks[key]?.status !== 'pending') setTask(key, undefined);
    },
  };
};
