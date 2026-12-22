import assert from 'node:assert/strict';
import { once } from 'node:events';
import { connect, type Socket } from 'node:net';
import { test } from 'node:test';
import { createControllerPortReservation } from './controller-port-reservation.ts';

test('reserved controller listener closes probes and tolerates connection resets', async () => {
  const server = createControllerPortReservation();
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const address = server.address();
  assert.ok(address && typeof address !== 'string');
  try {
    const accepted = once(server, 'connection');
    const client = connect(address.port, '127.0.0.1');
    client.on('error', () => {});
    const closed = once(client, 'close');
    const [peer] = (await accepted) as [Socket];
    assert.ok(peer.listenerCount('error') > 0);
    peer.emit(
      'error',
      Object.assign(new Error('reset'), { code: 'ECONNRESET' }),
    );
    await closed;
  } finally {
    await new Promise<void>((resolve, reject) =>
      server.close((error) => (error ? reject(error) : resolve())),
    );
  }
});
