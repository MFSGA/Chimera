/**
 * Opt-in browser smoke test of the built WebUI, using a loopback-only fake HTTP
 * boundary and real Edge/Chrome DevTools. No CLI installation or app state writes.
 * Run after `pnpm web:build`, or set CHIMERA_WEBUI_DIST to an isolated build.
 */
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, extname, join, relative, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const dist = resolve(
  process.env.CHIMERA_WEBUI_DIST || join(root, 'backend/tauri/tmp/dist'),
);
const binary =
  process.env.CHIMERA_BROWSER_BIN ||
  [
    ...(process.platform === 'darwin'
      ? [
          '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge',
          '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
        ]
      : []),
    ...(process.platform === 'win32'
      ? [
          join(
            process.env['PROGRAMFILES(X86)'] || 'C:/Program Files (x86)',
            'Microsoft/Edge/Application/msedge.exe',
          ),
          join(
            process.env.PROGRAMFILES || 'C:/Program Files',
            'Google/Chrome/Application/chrome.exe',
          ),
        ]
      : []),
    '/usr/bin/microsoft-edge',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    '/usr/bin/google-chrome',
  ].find(existsSync);
if (!binary || !existsSync(join(dist, 'index.html'))) {
  throw Error(
    'Build the WebUI (pnpm web:build) and set CHIMERA_BROWSER_BIN if Edge/Chrome is not at a standard path',
  );
}
const mime = {
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.html': 'text/html',
  '.svg': 'image/svg+xml',
  '.woff2': 'font/woff2',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.json': 'application/json',
};
const described = (
  name,
  resource,
  access,
  allowed = true,
  sensitive = false,
) => ({
  name,
  effect: access === 'write' ? 'mutation' : 'query',
  permission: { resource, access },
  allowed,
  sensitive,
});
const statuses = [
  'settings',
  'home',
  'main-home',
  'no-pages',
  'direct-denied',
  'write',
  'logout',
  'unauthorized',
  'revoked',
  'logs-summary',
  'profiles-viewer',
  'file-summary',
  'file-raw',
  'file-service',
  'file-logout',
  'file-revoked',
];

function fixture(name) {
  const calls = [];
  const unexpected = [];
  let activeSse = null;
  let revoked = false;
  let trafficGraph = true;
  const fileCase = name.startsWith('file-');
  const rawFile = name === 'file-raw';
  const fileCommands = [
    described('list_log_files', 'logs', 'read'),
    described('open_log_session', 'logs', 'read'),
    described('close_log_session', 'logs', 'read'),
    described('query_logs_summary', 'logs', 'read', !rawFile),
    described('query_logs', 'logs', 'read', rawFile, true),
  ];
  const commands =
    name === 'no-pages'
      ? []
      : fileCase
        ? fileCommands
        : name === 'logs-summary'
          ? [
              described('query_core_logs_summary', 'logs', 'read'),
              described('get_core_log_status_summary', 'logs', 'read'),
              described('query_core_logs', 'logs', 'read', false, true),
            ]
          : name === 'profiles-viewer'
            ? [
                described('get_profiles_listing', 'profile', 'read'),
                described('read_profile_file', 'profile', 'read', false, true),
              ]
            : [
                described('get_app_settings', 'settings', 'read'),
                described(
                  'patch_app_config',
                  'settings',
                  'write',
                  name === 'write',
                ),
                described('get_proxies', 'proxy', 'read', false),
              ];
  const snapshot = {
    protocol: 2,
    server: { kind: 'desktop', version: 'smoke' },
    transport: 'http',
    principal: { kind: 'session', id: 'smoke-session' },
    role: 'viewer',
    permissions:
      name === 'no-pages'
        ? {}
        : name === 'write'
          ? { settings: 'write' }
          : fileCase
            ? { logs: 'read' }
            : name === 'logs-summary'
              ? { logs: 'read' }
              : name === 'profiles-viewer'
                ? { profile: 'read' }
                : { settings: 'read' },
    commands,
  };
  const summaryStatus = {
    generation: 'test-generation',
    version: 1,
    first: { generation: 'test-generation', sequence: 1 },
    head: { generation: 'test-generation', sequence: 1 },
    bytes: 75,
    discarded: 0,
    has_error: false,
  };
  const server = createServer(async (req, res) => {
    const path = new URL(req.url, 'http://localhost').pathname;
    if (path === '/bridge/rpc') {
      let body = '';
      for await (const chunk of req) body += chunk;
      const { method, params } = JSON.parse(body);
      calls.push({ method, params });
      res.setHeader('content-type', 'application/json');
      res.setHeader('cache-control', 'no-store');
      if (name === 'unauthorized' || revoked) {
        res.statusCode = 401;
        return res.end(
          JSON.stringify({ kind: 'unauthorized', message: 'Sign in required' }),
        );
      }
      if (method === 'rpc_describe') return res.end(JSON.stringify(snapshot));
      if (method === 'get_app_settings')
        return res.end(
          JSON.stringify({
            theme_mode: 'system',
            language: 'en',
            core: 'mihomo',
            traffic_graph: trafficGraph,
          }),
        );
      if (method === 'patch_app_config' && name === 'write') {
        trafficGraph = params.patch.traffic_graph;
        return res.end(
          JSON.stringify({ status: 'committed', value: null, degradation: [] }),
        );
      }
      if (fileCase && method === 'list_log_files')
        return res.end(
          JSON.stringify([
            { id: 'file-1', name: 'Safe test.log', bytes: '1234' },
          ]),
        );
      if (fileCase && method === 'open_log_session')
        return res.end(
          JSON.stringify({ id: 'lease-' + params.source, lease_ms: 45000 }),
        );
      if (fileCase && method === 'close_log_session') return res.end('null');
      if (
        fileCase &&
        ((method === 'query_logs_summary' && !rawFile) ||
          (method === 'query_logs' && rawFile))
      ) {
        const row = {
          id: 'generation:12',
          timestamp: '1730000000000',
          level: 'warn',
          unparsed: false,
          truncated: false,
        };
        const rows = rawFile
          ? [
              {
                ...row,
                target: 'private-target',
                message: 'PRIVATE_LOG_SENTINEL',
                raw: 'PRIVATE_RAW_SENTINEL',
              },
            ]
          : [{ ...row, has_target: true }];
        return res.end(
          JSON.stringify({
            rows,
            cursor: { generation: 'generation', offset: '12' },
            head: { generation: 'generation', offset: '13' },
            start: '0',
            file: 'file-1',
            building: false,
            more: false,
            partial: false,
            malformed: '0',
            truncated: '0',
            indexed_bytes: '1234',
            file_bytes: '1234',
          }),
        );
      }
      if (method === 'get_core_log_status_summary')
        return res.end(JSON.stringify(summaryStatus));
      if (method === 'query_core_logs_summary')
        return res.end(
          JSON.stringify({
            rows: [
              {
                id: summaryStatus.first,
                received_at: 1234,
                level: 'warn',
                has_payload: true,
                truncated: false,
              },
            ],
            cursor: null,
            more: false,
            status: summaryStatus,
          }),
        );
      if (method === 'get_profiles_listing')
        return res.end(
          JSON.stringify({
            current: null,
            folders: [],
            global_transforms: [],
            proxy_group_layouts: {},
            items: [
              {
                uid: 'profile-1',
                name: 'Safe profile',
                custom_name: false,
                has_desc: false,
                type: 'config',
                config: {
                  type: 'file',
                  source: {
                    type: 'remote',
                    option: {
                      has_user_agent: false,
                      with_proxy: false,
                      self_proxy: false,
                      update_interval_minutes: 60,
                    },
                    subscription: null,
                  },
                  transforms: [],
                },
              },
            ],
          }),
        );
      unexpected.push(method);
      res.statusCode = 403;
      return res.end(
        JSON.stringify({ kind: 'forbidden', message: 'Method not granted' }),
      );
    }
    if (path === '/bridge/events') {
      res.writeHead(200, {
        'content-type': 'text/event-stream',
        'cache-control': 'no-store',
      });
      res.write(': browser smoke SSE\n\n');
      activeSse = res;
      req.on('close', () => {
        if (activeSse === res) activeSse = null;
      });
      return;
    }
    if (path === '/bridge/logout') {
      calls.push({ method: 'logout' });
      res.statusCode = 204;
      return res.end();
    }
    if (path === '/login') {
      res.setHeader('content-type', 'text/html');
      return res.end('<html><body>CHIMERA TEST LOGIN PAGE</body></html>');
    }
    if (path.startsWith('/bridge/')) {
      unexpected.push(path);
      res.statusCode = 404;
      return res.end();
    }
    const file =
      path === '/' || path === '/main' || path.startsWith('/main/')
        ? join(dist, 'index.html')
        : resolve(dist, '.' + path);
    if (relative(dist, file).startsWith('..')) {
      res.statusCode = 404;
      return res.end();
    }
    try {
      const bytes = await readFile(file);
      res.setHeader(
        'content-type',
        mime[extname(file)] || 'application/octet-stream',
      );
      res.end(bytes);
    } catch {
      res.statusCode = 404;
      res.end();
    }
  });
  const stop = () => {
    activeSse?.end();
    server.closeAllConnections();
    return new Promise((resolve) => server.close(resolve));
  };
  return {
    server,
    calls,
    unexpected,
    stop,
    revoke() {
      revoked = true;
    },
    notify() {
      assert.ok(activeSse, 'expected browser SSE stream');
      activeSse.write('data: {"name":"state-changed-event","payload":{}}\n\n');
    },
  };
}

async function exercise(name) {
  const fileCase = name.startsWith('file-');
  const rawFile = name === 'file-raw';
  const f = fixture(name);
  await new Promise((resolve) => f.server.listen(0, '127.0.0.1', resolve));
  const port = f.server.address().port;
  const profile = await mkdtemp(join(tmpdir(), 'chimera-edge-webui-'));
  const urlPath =
    name === 'home' || name === 'no-pages'
      ? '/'
      : name === 'main-home'
        ? '/main'
        : name === 'direct-denied'
          ? '/main/proxies'
          : fileCase || name === 'logs-summary'
            ? '/main/logs'
            : name === 'profiles-viewer'
              ? '/main/profiles'
              : '/main/settings';
  const browser = spawn(
    binary,
    [
      '--headless=new',
      '--disable-background-networking',
      '--no-first-run',
      '--no-default-browser-check',
      '--no-proxy-server',
      '--disable-gpu',
      '--no-sandbox',
      `--user-data-dir=${profile}`,
      '--remote-debugging-port=0',
      'about:blank',
    ],
    { stdio: ['ignore', 'ignore', 'pipe'] },
  );
  let errors = '';
  browser.stderr.on('data', (chunk) => (errors += chunk.toString()));
  let socket;
  try {
    let debugPort;
    for (let i = 0; i < 100; i++) {
      try {
        debugPort = Number(
          (await readFile(join(profile, 'DevToolsActivePort'), 'utf8')).split(
            '\n',
          )[0],
        );
        break;
      } catch {
        await delay(80);
      }
    }
    if (!debugPort)
      throw Error(
        'Browser remote debugging failed to start: ' + errors.slice(-400),
      );
    const targets = await (
      await fetch(`http://127.0.0.1:${debugPort}/json/list`)
    ).json();
    const page = targets.find((target) => target.type === 'page');
    assert.ok(page, 'browser page available');
    socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      socket.onopen = resolve;
      socket.onerror = reject;
    });
    let next = 0;
    const pending = new Map();
    const exceptions = [];
    socket.onmessage = (event) => {
      const response = JSON.parse(event.data);
      if (response.id && pending.has(response.id)) {
        const wait = pending.get(response.id);
        pending.delete(response.id);
        response.error
          ? wait.reject(Error(response.error.message))
          : wait.resolve(response.result);
      } else if (response.method === 'Runtime.exceptionThrown')
        exceptions.push(JSON.stringify(response.params.exceptionDetails));
    };
    const cdp = (method, params = {}) =>
      new Promise((resolve, reject) => {
        const id = ++next;
        pending.set(id, { resolve, reject });
        socket.send(JSON.stringify({ id, method, params }));
      });
    const evaluate = async (expression) =>
      (
        await cdp('Runtime.evaluate', {
          expression,
          returnByValue: true,
          awaitPromise: false,
        })
      ).result?.value;
    await cdp('Page.enable');
    await cdp('Runtime.enable');
    await cdp('Page.navigate', { url: `http://127.0.0.1:${port}${urlPath}` });
    let last = '';
    let clicked = false;
    let triggeredRevoke = false;
    let switchedFileSource = false;
    let passed = false;
    for (let i = 0; i < 100; i++) {
      await delay(100);
      last = (await evaluate('document.body?.innerText ?? ""')) || '';
      const rendered =
        last.includes('Chimera Settings') &&
        last.includes('Traffic graph') &&
        last.includes('mihomo');
      if (name === 'settings' && rendered) {
        passed = true;
        break;
      }
      if (
        (name === 'home' || name === 'main-home') &&
        rendered &&
        (await evaluate('location.pathname')) === '/main/settings'
      ) {
        passed = true;
        break;
      }
      if (
        name === 'no-pages' &&
        last.includes('No pages are available for this session.')
      ) {
        passed = true;
        break;
      }
      if (
        name === 'direct-denied' &&
        last.includes('This page is unavailable for this session.')
      ) {
        passed = true;
        break;
      }
      if (name === 'logs-summary' && last.includes('warn')) {
        passed = true;
        break;
      }
      if (
        fileCase &&
        f.calls.some(
          (call) =>
            call.method === (rawFile ? 'query_logs' : 'query_logs_summary'),
        )
      ) {
        if (
          name === 'file-summary' &&
          last.includes('Target available') &&
          !last.includes('PRIVATE_LOG_SENTINEL')
        ) {
          passed = true;
          break;
        }
        if (name === 'file-raw' && last.includes('PRIVATE_LOG_SENTINEL')) {
          passed = true;
          break;
        }
        if (
          name === 'file-service' &&
          !switchedFileSource &&
          last.includes('Target available')
        ) {
          await evaluate(
            '[...document.querySelectorAll("button")].find(b=>b.textContent.trim()==="Service")?.click()',
          );
          switchedFileSource = true;
        }
        if (
          name === 'file-service' &&
          switchedFileSource &&
          f.calls.some(
            (call) =>
              call.method === 'query_logs_summary' &&
              call.params?.source === 'service',
          )
        ) {
          passed = true;
          break;
        }
        if (
          name === 'file-logout' &&
          !clicked &&
          last.includes('Target available')
        ) {
          await evaluate(
            '[...document.querySelectorAll("button")].find(b=>b.textContent.includes("Sign out"))?.click()',
          );
          clicked = true;
        }
        if (
          name === 'file-revoked' &&
          !triggeredRevoke &&
          last.includes('Target available')
        ) {
          f.revoke();
          triggeredRevoke = true;
        }
      }
      if (
        (name === 'file-logout' || name === 'file-revoked') &&
        last.includes('CHIMERA TEST LOGIN PAGE')
      ) {
        passed = true;
        break;
      }
      if (name === 'profiles-viewer' && last.includes('Safe profile')) {
        passed = true;
        break;
      }
      if (name === 'write' && rendered && !clicked) {
        await evaluate(
          'document.querySelector(\'input[type="checkbox"]\')?.click()',
        );
        clicked = true;
      }
      if (
        name === 'write' &&
        f.calls.some((call) => call.method === 'patch_app_config')
      ) {
        passed = true;
        break;
      }
      if (name === 'logout' && rendered && !clicked) {
        await evaluate(
          '[...document.querySelectorAll("button")].find(b=>b.textContent.includes("Sign out"))?.click()',
        );
        clicked = true;
      }
      if (name === 'revoked' && rendered && !triggeredRevoke) {
        f.revoke();
        f.notify();
        triggeredRevoke = true;
      }
      if (
        (name === 'unauthorized' || name === 'logout' || name === 'revoked') &&
        last.includes('CHIMERA TEST LOGIN PAGE')
      ) {
        passed = true;
        break;
      }
    }
    assert.ok(
      passed,
      `${name}: browser never reached expected state; last text: ${last.slice(0, 600)}; errors: ${exceptions.join(' | ').slice(0, 300)}`,
    );
    assert.deepEqual(
      f.unexpected,
      [],
      `${name}: unexpected privileged RPC calls`,
    );
    assert.deepEqual(exceptions, [], `${name}: JavaScript runtime exceptions`);
    if (name === 'no-pages')
      assert.deepEqual(
        f.calls.map((call) => call.method),
        ['rpc_describe'],
      );
    if (name === 'direct-denied')
      assert.deepEqual(
        f.calls.map((call) => call.method),
        ['rpc_describe'],
      );
    if (name === 'write')
      assert.deepEqual(
        f.calls.find((call) => call.method === 'patch_app_config')?.params,
        { patch: { traffic_graph: false } },
      );
    if (name === 'logout')
      assert.equal(
        f.calls.filter((call) => call.method === 'logout').length,
        1,
      );
    if (name === 'logs-summary')
      assert.ok(
        !f.calls.some((call) =>
          ['query_core_logs', 'get_core_log', 'get_core_log_status'].includes(
            call.method,
          ),
        ),
      );
    if (name === 'file-summary') {
      assert.ok(
        !f.calls.some((call) => call.method === 'query_logs'),
        'public file logs must not query raw rows',
      );
      assert.ok(!last.includes('PRIVATE_LOG_SENTINEL'));
    }
    if (name === 'file-logout') {
      const close = f.calls.findIndex(
        (call) => call.method === 'close_log_session',
      );
      const logout = f.calls.findIndex((call) => call.method === 'logout');
      assert.ok(
        close >= 0 && logout > close,
        'owned log session must close before invalidating cookie',
      );
    }
    if (name === 'file-service') {
      assert.ok(
        f.calls.some(
          (call) =>
            call.method === 'close_log_session' && call.params.source === 'app',
        ),
      );
    }
    if (name === 'file-revoked') {
      assert.ok(
        f.calls.some((call) => call.method === 'close_log_session'),
        'client must attempt closing owned leases even when credential revocation prevents completion',
      );
    }
    if (name === 'profiles-viewer')
      assert.ok(
        !f.calls.some((call) =>
          ['read_profile_file', 'get_profiles', 'get_app_config'].includes(
            call.method,
          ),
        ),
      );
    if (name === 'revoked')
      assert.ok(
        f.calls.filter((call) => call.method === 'get_app_settings').length >=
          2,
      );
    console.log('PASS', name, f.calls.map((call) => call.method).join(', '));
  } finally {
    socket?.close();
    browser.kill('SIGTERM');
    await f.stop();
    await rm(profile, { recursive: true, force: true, maxRetries: 3 }).catch(
      () => {},
    );
  }
}
for (const testName of statuses) await exercise(testName);
