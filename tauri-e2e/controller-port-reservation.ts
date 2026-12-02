import { createServer, type Server } from 'node:net';

/** A listener that deliberately occupies a port but never serves controller traffic. */
export function createControllerPortReservation(): Server {
  return createServer((socket) => {
    // Probes may reset a connection on Windows. A reset on this dummy listener
    // is expected; errors from the real controller or WebDriver still fail.
    socket.on('error', (error: NodeJS.ErrnoException) => {
      if (error.code !== 'ECONNRESET' && error.code !== 'EPIPE') throw error;
    });
    socket.resume();
    socket.end();
  });
}
