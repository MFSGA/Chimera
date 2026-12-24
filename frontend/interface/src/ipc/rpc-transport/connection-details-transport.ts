import { createConnectionDetailsChannel } from '../connection-details-channel';
import { createClosedStreamProbe, type AuthProbe } from './auth-probe';
import { withClientId } from './client-id';
import type { RuntimeInfo } from './runtime';

type Channel<T> = ReturnType<typeof createConnectionDetailsChannel<T>>;

export interface ConnectionDetailsRpc<T> {
  subscribe(channel: Channel<T>): Promise<unknown>;
  unsubscribe(id: unknown): Promise<unknown>;
}

export interface ConnectionDetailsCallbacks<T> {
  onOpen: () => void;
  onMessage: (message: T) => void;
  onError: (error: unknown) => void;
}

export interface ConnectionDetailsTransport<T> {
  listen(callbacks: ConnectionDetailsCallbacks<T>): () => void;
}

export interface ConnectionDetailsTransportOptions {
  /** Probes credentials when the stream closes for good, to detect `401`. */
  probeAuth?: AuthProbe;
}

/** Selects the dedicated connection stream from the same runtime facts as RPC. */
export function createConnectionDetailsTransport<T>(
  runtime: RuntimeInfo,
  rpc: ConnectionDetailsRpc<T>,
  options: ConnectionDetailsTransportOptions = {},
): ConnectionDetailsTransport<T> {
  const probeClosedStream = createClosedStreamProbe(options.probeAuth);

  return {
    listen({ onOpen, onMessage, onError }) {
      if (runtime.platform.surface === 'browser') {
        const source = new EventSource(
          withClientId('/bridge/connection-details'),
        );
        let disposed = false;
        source.onopen = () => {
          if (!disposed) onOpen();
        };
        source.onmessage = (event) => {
          if (disposed) return;
          try {
            onMessage(JSON.parse(event.data) as T);
          } catch (error) {
            console.error('failed to decode connection details:', error);
            onError(error);
          }
        };
        source.onerror = (event) => {
          if (disposed) return;
          probeClosedStream(source);
          onError(event);
        };
        return () => {
          if (!disposed) {
            disposed = true;
            source.close();
          }
        };
      }

      if (runtime.bridge !== 'tauri') {
        onError(new Error('No connection details transport is available'));
        return () => {};
      }

      let disposed = false;
      let subscriptionId: unknown;
      const channel = createConnectionDetailsChannel<T>((message) => {
        if (!disposed) onMessage(message);
      });
      const unsubscribe = (id: unknown) => {
        rpc.unsubscribe(id).catch((error: unknown) => {
          console.error(
            'failed to unsubscribe from connection details:',
            error,
          );
        });
      };
      rpc
        .subscribe(channel)
        .then((id) => {
          if (disposed) {
            unsubscribe(id);
            return;
          }
          subscriptionId = id;
        })
        .catch((error: unknown) => {
          console.error('failed to subscribe to connection details:', error);
          if (!disposed) onError(error);
        });

      return () => {
        if (disposed) return;
        disposed = true;
        if (subscriptionId !== undefined) unsubscribe(subscriptionId);
      };
    },
  };
}
