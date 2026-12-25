import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { readFile, realpath, writeFile } from 'node:fs/promises';
import {
  createServer,
  type IncomingMessage,
  type ServerResponse,
} from 'node:http';
import { extname, resolve } from 'node:path';
import {
  test as base,
  expect,
  type Page,
  type TestInfo,
} from 'playwright/test';
import { createRpc, type Session } from './webui-rpc';

const dist = resolve(
  process.env.CHIMERA_WEBUI_DIST || 'backend/tauri/tmp/dist',
);
const mime: Record<string, string> = {
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.woff2': 'font/woff2',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.json': 'application/json',
  '.wasm': 'application/wasm',
};

async function readBuild() {
  const root = await realpath(dist);
  async function load(path: string) {
    const file = await realpath(resolve(root, path));
    assert.equal(
      file,
      resolve(root, path),
      'Expected a file inside the WebUI build',
    );
    return readFile(file);
  }
  const index = await load('index.html');
  return {
    hash: createHash('sha256').update(index).digest('hex'),
    async serve(path: string, res: ServerResponse) {
      if (path === '/' || /^\/main(\/|$)/.test(path)) {
        res.setHeader('content-type', 'text/html');
        res.end(index);
        return;
      }
      assert(/^\/assets\/[\w-][\w.-]*$/.test(path), 'Unexpected GET ' + path);
      res.setHeader(
        'content-type',
        mime[extname(path)] ?? 'application/octet-stream',
      );
      res.end(await load(path.slice(1)));
    },
  };
}

function createBridge(
  build: Awaited<ReturnType<typeof readBuild>>,
  errors: string[],
) {
  const streams = new Set<ServerResponse>();
  let origin: string;
  let clientId: string | undefined;
  let rpc: ReturnType<typeof createRpc>;

  // A log lease belongs to one browser tab across requests and reloads.
  function checkClient(value: string | string[] | null | undefined) {
    assert(typeof value === 'string' && value.length > 0, 'Missing client ID');
    clientId ??= value;
    assert(value === clientId, 'Client ID changed within one tab');
  }

  async function handle(req: IncomingMessage, res: ServerResponse) {
    assert.equal('http://' + req.headers.host, origin);
    const url = new URL(req.url!, origin);
    const path = url.pathname;
    res.setHeader('cache-control', 'no-store');
    if (req.method === 'POST' && path === '/bridge/rpc') {
      checkClient(req.headers['x-chimera-client-id']);
      let body = '';
      for await (const chunk of req) body += chunk;
      const { method, params } = JSON.parse(body);
      const reply = rpc.invoke(method, params);
      res.writeHead(reply.status, { 'content-type': 'application/json' });
      res.end(JSON.stringify(reply.body));
    } else if (req.method === 'POST' && path === '/bridge/logout') {
      rpc.logout();
      res.writeHead(204).end();
    } else if (req.method === 'GET' && path === '/bridge/events') {
      checkClient(url.searchParams.get('client_id'));
      res.writeHead(200, { 'content-type': 'text/event-stream' });
      streams.add(res);
      res.on('close', () => streams.delete(res));
      res.write(': connected\n\n');
    } else if (req.method === 'GET' && path === '/login') {
      res.writeHead(200, { 'content-type': 'text/html' });
      res.end('<h1>Test login page</h1>');
    } else {
      assert.equal(req.method, 'GET');
      await build.serve(path, res);
    }
  }

  const server = createServer((req, res) => {
    handle(req, res).catch((error) => {
      errors.push(String(error));
      if (!res.headersSent) res.writeHead(500);
      res.end();
    });
  });
  return {
    async listen() {
      server.listen(0, '127.0.0.1');
      await once(server, 'listening');
      const address = server.address();
      assert(address && typeof address !== 'string');
      origin = 'http://127.0.0.1:' + address.port;
      return origin;
    },
    start(session: Session) {
      assert(!rpc, 'Only one session per test');
      rpc = createRpc(session);
      return {
        calls: rpc.calls,
        byMethod: rpc.byMethod,
        revoke: rpc.revoke,
        streamCount: () => streams.size,
        notify() {
          assert.equal(streams.size, 1);
          for (const stream of streams) {
            stream.write(
              'data: {"name":"state-changed-event","payload":{}}\n\n',
            );
          }
        },
      };
    },
    diagnostics() {
      return {
        indexSHA256: build.hash,
        streams: streams.size,
        requests: rpc?.calls.map(({ method, status }) => ({ method, status })),
        errors,
      };
    },
    async stop() {
      if (!server.listening) return;
      const closed = once(server, 'close');
      server.close();
      for (const stream of streams) stream.end();
      server.closeAllConnections();
      await closed;
    },
  };
}

export type Bridge = ReturnType<ReturnType<typeof createBridge>['start']>;
export type Open = (session: Session, path: string) => Promise<Bridge>;

async function recordFailure(
  info: TestInfo,
  page: Page,
  version: string,
  bridge: ReturnType<typeof createBridge>,
) {
  const evidence = {
    test: info.title,
    platform: process.platform,
    chromium: version,
    route: new URL(page.url()).pathname,
    viewport: page.viewportSize(),
    ...bridge.diagnostics(),
  };
  // The list reporter doesn't persist in-memory JSON attachments.
  await writeFile(
    info.outputPath('bridge.json'),
    JSON.stringify(evidence, null, 2),
  );
  if (info.status === info.expectedStatus) {
    // Unexpected requests may surface only during teardown, after Playwright's
    // test-body failure screenshot hook. Capture before closing the stream.
    await page.screenshot({
      path: info.outputPath('bridge-failed.png'),
      timeout: 3000,
    });
  }
}

export const test = base.extend<{ open: Open }>({
  open: async ({ page, context, browser }, use, info) => {
    const errors: string[] = [];
    const bridge = createBridge(await readBuild(), errors);
    page.on('pageerror', (error) => errors.push(error.message));
    try {
      const origin = await bridge.listen();
      await context.route(
        (url) => url.origin !== origin,
        (route) => {
          errors.push('Unexpected off-origin request');
          return route.abort();
        },
      );
      await context.routeWebSocket('**/*', (socket) => {
        errors.push('Unexpected WebSocket');
        return socket.close();
      });
      await use(async (session, path) => {
        const state = bridge.start(session);
        await page.goto(origin + path);
        return state;
      });
      if (errors.length || info.status !== info.expectedStatus) {
        await recordFailure(info, page, browser.version(), bridge).catch(
          (error) =>
            errors.push('Evidence collection failed: ' + String(error)),
        );
      }
      expect(errors, 'No unexpected browser faults or HTTP requests').toEqual(
        [],
      );
    } finally {
      await bridge.stop();
    }
  },
});
