import assert from 'node:assert/strict';
import type {
  ApplicationSettings_Serialize,
  CoreLogPageSummary,
  DescribedCommand,
  LogFileInfo,
  LogPage,
  LogPageSummary,
  LogSession,
  LogSource,
  ProfilesListing_Serialize,
  Resource,
  RpcDescribeResponse,
  RuleProviderContentPage_Serialize,
  RuleProviderItem,
} from '../../../frontend/interface/src/ipc/bindings';
import type { SharedUnitMutationOutcome } from '../../../frontend/interface/src/ipc/rpc-transport/client';

export type Session =
  | 'none'
  | 'unauthorized'
  | 'viewer'
  | 'writer'
  | 'rejected'
  | 'profiles'
  | 'providers-summary'
  | 'providers-content'
  | 'core-summary'
  | 'file-summary'
  | 'file-raw';

function describe(session: Session): RpcDescribeResponse {
  const snapshot: RpcDescribeResponse = {
    protocol: 2,
    server: { kind: 'desktop', version: 'smoke' },
    transport: 'http',
    principal: { kind: 'session', id: 'smoke-session' },
    role: null,
    permissions: {},
    commands: [],
  };
  function grant(
    resource: Resource,
    name: string,
    options: Partial<Omit<DescribedCommand, 'name' | 'permission'>> = {},
  ) {
    snapshot.commands.push({
      name,
      permission: {
        resource,
        access: name === 'patch_app_config' ? 'write' : 'read',
      },
      allowed: true,
      sensitive: false,
      effect: 'query',
      ...options,
    });
  }
  if (session === 'file-summary' || session === 'file-raw') {
    const raw = session === 'file-raw';
    snapshot.permissions.logs = raw ? 'write' : 'read';
    grant('logs', 'list_log_files');
    for (const name of [
      'open_log_session',
      'close_log_session',
      'query_logs_summary',
    ]) {
      grant('logs', name, { effect: 'mutation' });
    }
    grant('logs', 'query_logs', {
      effect: 'mutation',
      allowed: raw,
      sensitive: true,
    });
  } else if (session === 'core-summary') {
    snapshot.permissions.logs = 'read';
    grant('logs', 'get_core_log_status_summary');
    grant('logs', 'query_core_logs_summary');
    grant('logs', 'query_core_logs', { allowed: false, sensitive: true });
  } else if (
    session === 'providers-summary' ||
    session === 'providers-content'
  ) {
    snapshot.permissions.proxy =
      session === 'providers-content' ? 'write' : 'read';
    grant('proxy', 'clash_api_get_providers_rules');
    grant('proxy', 'clash_api_get_rule_provider_content', {
      sensitive: true,
      allowed: session === 'providers-content',
    });
  } else if (session === 'profiles') {
    snapshot.permissions.profile = 'read';
    grant('profile', 'get_profiles_listing');
    grant('profile', 'read_profile_file', { allowed: false, sensitive: true });
  } else if (session !== 'none' && session !== 'unauthorized') {
    const writer = session === 'writer' || session === 'rejected';
    snapshot.permissions.settings = writer ? 'write' : 'read';
    grant('settings', 'get_app_settings');
    grant('settings', 'patch_app_config', {
      allowed: writer,
      effect: 'mutation',
    });
    grant('proxy', 'get_proxies', { allowed: false });
  }
  return snapshot;
}

const ruleProvider: RuleProviderItem = {
  name: 'sample-rule-set',
  type: 'Rule',
  updatedAt: null,
  vehicleType: 'File',
  ruleCount: 2,
  behavior: 'Classical',
  format: 'YamlRule',
};

function ruleContents(
  params: Record<string, unknown>,
): RuleProviderContentPage_Serialize {
  const search = (params.query as { search: unknown }).search;
  assert(search === null || search === '198.51.100');
  assert.deepEqual(params, {
    query: { name: ruleProvider.name, offset: 0, limit: 200, search },
  });
  const entries = [
    {
      index: 1,
      ruleType: 'DOMAIN-SUFFIX',
      payload: 'sample.example.invalid',
      truncated: false,
    },
    {
      index: 2,
      ruleType: 'IP-CIDR',
      payload: '198.51.100.0/24',
      params: ['no-resolve'],
      truncated: false,
    },
  ];
  const matches = search ? entries.slice(1) : entries;
  return {
    status: 'ready',
    source: 'file',
    behavior: 'Classical',
    format: 'YamlRule',
    totalRules: 2,
    matchedRules: matches.length,
    offset: 0,
    limit: 200,
    entries: matches,
  };
}

const first = { generation: 'test-generation', sequence: 1 };
const corePage: CoreLogPageSummary = {
  status: {
    generation: first.generation,
    version: 1,
    first,
    head: first,
    bytes: 75,
    discarded: 0,
    has_error: false,
  },
  rows: [
    {
      id: first,
      received_at: 1234,
      level: 'warn',
      has_payload: true,
      truncated: false,
    },
  ],
  cursor: null,
  more: false,
};

const profiles: ProfilesListing_Serialize = {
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
        transforms: [],
        source: {
          type: 'remote',
          option: {
            has_user_agent: false,
            with_proxy: false,
            self_proxy: false,
            update_interval_minutes: 60,
          },
        },
      },
    },
  ],
};

function filePage(
  source: LogSource,
  raw: boolean,
  latest: boolean,
): LogPage | LogPageSummary {
  const generation = source + '-generation';
  const head = { generation, offset: '13' };
  const page = {
    cursor: latest ? { generation, offset: '12' } : head,
    head,
    start: '0',
    file: 'file-1',
    building: false,
    more: false,
    partial: false,
    malformed: '0',
    truncated: '0',
    indexed_bytes: '1234',
    file_bytes: '1234',
  };
  const row = {
    id: generation + ':12',
    timestamp: '1730000000000',
    level: source === 'app' ? 'warn' : 'info',
    unparsed: false,
    truncated: false,
  } as const;
  if (!latest) return { ...page, rows: [] };
  if (!raw) return { ...page, rows: [{ ...row, has_target: true }] };
  return {
    ...page,
    rows: [
      {
        ...row,
        target: 'private-target',
        message: 'PRIVATE_LOG_SENTINEL',
        raw: 'PRIVATE_RAW_SENTINEL',
      },
    ],
  };
}

type Call = { method: string; params: unknown; status: number };

export function createRpc(session: Session) {
  const snapshot = describe(session);
  const calls: Call[] = [];
  let trafficGraph = true;
  let revoked = session === 'unauthorized';
  const leases = new Map<LogSource, string>();

  function result(method: string, params: Record<string, unknown>) {
    switch (method) {
      case 'rpc_describe':
        return snapshot;
      case 'get_app_settings':
        return {
          theme_mode: 'system',
          language: 'en',
          core: 'mihomo',
          traffic_graph: trafficGraph,
        } satisfies Partial<ApplicationSettings_Serialize>;
      case 'patch_app_config': {
        const patch = params.patch;
        assert(patch && typeof patch === 'object' && 'traffic_graph' in patch);
        assert(typeof patch.traffic_graph === 'boolean');
        trafficGraph = patch.traffic_graph;
        return {
          status: 'committed',
          value: null,
          commits: [],
          notifications_pending: false,
        } satisfies SharedUnitMutationOutcome;
      }
      case 'clash_api_get_providers_rules':
        return { providers: { [ruleProvider.name]: ruleProvider } };
      case 'clash_api_get_rule_provider_content':
        return ruleContents(params);
      case 'get_profiles_listing':
        return profiles;
      case 'get_core_log_status_summary':
        return corePage.status;
      case 'query_core_logs_summary':
        return corePage;
      default:
        return fileResult(method, params);
    }
  }

  function fileResult(
    method: string,
    { source, request, session: id }: Record<string, unknown>,
  ) {
    assert(source === 'app' || source === 'service');
    if (method === 'list_log_files') {
      return [
        { id: 'file-1', name: 'Safe test.log', bytes: '1234' },
      ] satisfies LogFileInfo[];
    }
    if (method === 'close_log_session') {
      assert(
        leases.has(source) && leases.get(source) === id,
        'Closing an unowned lease',
      );
      leases.delete(source);
      return null;
    }
    assert(request && typeof request === 'object');
    if (method === 'open_log_session') {
      assert(!leases.has(source), 'Duplicate lease');
      assert('file' in request && request.file === null);
      assert(
        'request_id' in request &&
          typeof request.request_id === 'string' &&
          request.request_id.length > 0,
      );
      const lease = {
        id: 'lease-' + source,
        lease_ms: 45_000,
      } satisfies LogSession;
      leases.set(source, lease.id);
      return lease;
    }
    assert(method === 'query_logs' || method === 'query_logs_summary');
    assert(
      'session' in request &&
        leases.has(source) &&
        request.session === leases.get(source),
      'Reading an unowned lease',
    );
    assert(
      'direction' in request &&
        (request.direction === 'latest' || request.direction === 'after'),
    );
    return filePage(
      source,
      method === 'query_logs',
      request.direction === 'latest',
    );
  }

  function invoke(method: string, params: Record<string, unknown>) {
    assert(
      method === 'rpc_describe' ||
        snapshot.commands.some((c) => c.name === method && c.allowed),
      'Unexpected RPC ' + method,
    );
    const rejected = method === 'patch_app_config' && session === 'rejected';
    const status = revoked ? 401 : rejected ? 403 : 200;
    calls.push({ method, params, status });
    if (revoked) {
      return {
        status,
        body: { kind: 'unauthorized', message: 'Sign in required' },
      };
    }
    if (rejected) {
      return { status, body: { kind: 'forbidden', message: 'Write denied' } };
    }
    return { status, body: result(method, params) };
  }

  return {
    calls,
    invoke,
    byMethod: (name: string) => calls.filter((call) => call.method === name),
    revoke() {
      revoked = true;
    },
    logout() {
      assert(
        !revoked && !leases.size,
        'Logout requires a live session with no open leases',
      );
      calls.push({ method: 'logout', params: null, status: 204 });
      revoked = true;
    },
  };
}
