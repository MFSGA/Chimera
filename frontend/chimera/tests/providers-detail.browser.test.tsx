import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import {
  createDefaultRpcTransport,
  createRpcClient,
  events,
  RpcProvider,
  type Proxies_Serialize,
  type ProxyProviderSummary_Serialize,
  type RpcDescribeResponse,
  type RuleProviderContentPage,
  type RuleProviderContentQuery,
  type RuleProviderRuleEntry,
} from '@chimera/interface';
import { AppContentScrollArea, ScrollArea } from '@chimera/ui/scroll-area';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { MutationProvider } from '@interface/provider/mutation-provider';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from '@tanstack/react-router';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import { page, userEvent } from 'vitest/browser';
import { ProvidersPage } from '@/browser/proxy-pages';
import { ActivityProvider } from '@/components/activity/activity-provider';
import { CapabilitiesProvider } from '@/components/auth/capabilities';
import { BlockTaskProvider } from '@/components/providers/block-task-provider';
import { DelayHistoryTooltip } from '@/components/proxies/delay-history';
import ProxyNodeButton from '@/pages/(main)/main/_modules/proxy-node-button';
import { ProviderActivity } from '@/pages/(main)/main/providers/_modules/provider-batch';
import { Route as ProvidersIndexRoute } from '@/pages/(main)/main/providers/index';
import { InfoCard as ProxyInfoCard } from '@/pages/(main)/main/providers/proxies/_modules/info-card';
import { ProviderNodes } from '@/pages/(main)/main/providers/proxies/_modules/provider-nodes';
import { SubscriptionCard } from '@/pages/(main)/main/providers/proxies/_modules/subscription-card';
import { Route as ProxyProviderDetailRoute } from '@/pages/(main)/main/providers/proxies/$key';
import { InfoCard as RuleInfoCard } from '@/pages/(main)/main/providers/rules/_modules/info-card';
import {
  ProviderRules,
  ProviderRulesList,
  ProviderRulesSearch,
  type ProviderRulesProps,
} from '@/pages/(main)/main/providers/rules/_modules/provider-rules-section';
import { ReferencesCard } from '@/pages/(main)/main/providers/rules/_modules/references-card';
import {
  RuleProviderDetail,
  Route as RuleProviderDetailRoute,
} from '@/pages/(main)/main/providers/rules/$key';
import * as m from '@/paraglide/messages';
import { ownerSnapshot } from './providers-capabilities';

function RuleSet({
  layout,
  ...props
}: Omit<ProviderRulesProps, 'children'> & {
  layout?: 'pane' | 'inline';
}) {
  return (
    <ProviderRules {...props}>
      <ProviderRulesSearch className="p-2" />

      <ProviderRulesList layout={layout} />
    </ProviderRules>
  );
}

const node = (name: string, provider: string | null, all: string[] | null) => ({
  name,
  type: all ? 'Selector' : 'Vless',
  udp: true,
  history: [],
  id: null,
  now: null,
  all,
  testUrl: null,
  expectedStatus: null,
  fixed: null,
  hidden: null,
  icon: null,
  emptyFallback: null,
  provider,
});

const proxies: Proxies_Serialize = {
  global: null,
  groups: [],
  nodes: {
    DIRECT: node('DIRECT', null, null),
    REJECT: node('REJECT', null, null),
    Auto: node('Auto', null, ['in-a', 'in-b', 'elsewhere']),
    'in-a': {
      ...node('in-a', 'sub', null),
      history: [{ time: '2025-01-01T00:00:00Z', delay: 125 }],
      extra: {
        '': {
          alive: true,
          history: [{ time: '2025-01-02T00:00:00Z', delay: 36 }],
        },
      },
    },
    'in-b': node('in-b', 'sub', null),
    elsewhere: node('elsewhere', 'other', null),
  },
};

const proxyProvider: ProxyProviderSummary_Serialize = {
  name: 'sub',
  type: 'Proxy',
  vehicleType: 'HTTP',
  updatedAt: null,
  proxyCount: 2,
  subscriptionInfo: {
    Total: 10240,
    Download: 2048,
    Upload: 1024,
    Expire: Date.UTC(2030, 0, 2, 12) / 1000,
  },
};

const rules = {
  rules: [
    { type: 'RuleSet', payload: 'advertising', proxy: 'REJECT-GROUP' },
    { type: 'RuleSet', payload: 'apple', proxy: 'PROXY-GROUP' },
    { type: 'Domain', payload: 'advertising', proxy: 'DIRECT-GROUP' },
  ],
};

const classicalEntries: RuleProviderRuleEntry[] = [
  {
    index: 1,
    ruleType: 'DOMAIN-SUFFIX',
    payload: 'ads.example.com',
    params: [],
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

const manyDomainEntries: RuleProviderRuleEntry[] = Array.from(
  { length: 90 },
  (_, index) => ({
    index: index + 1,
    payload: `+.rule-${String(index + 1).padStart(3, '0')}.example.net`,
    truncated: false,
  }),
);

function serveRuleProviderPage(
  query: RuleProviderContentQuery,
): RuleProviderContentPage {
  const offset = query.offset ?? 0;
  const limit = query.limit ?? 200;
  const needle = query.search?.trim().toLowerCase() ?? '';

  if (query.name === 'classical-set') {
    const filtered = needle
      ? classicalEntries.filter(
          (item) =>
            item.payload.toLowerCase().includes(needle) ||
            (item.ruleType?.toLowerCase().includes(needle) ?? false) ||
            (item.params?.some((p) => p.toLowerCase().includes(needle)) ??
              false),
        )
      : classicalEntries;

    return {
      status: 'ready',
      source: 'file',
      behavior: 'Classical',
      format: 'YamlRule',
      totalRules: classicalEntries.length,
      matchedRules: filtered.length,
      offset,
      limit,
      entries: filtered.slice(offset, offset + limit),
    };
  }

  if (query.name === 'paged-mrs') {
    const filtered = needle
      ? manyDomainEntries.filter((item) =>
          item.payload.toLowerCase().includes(needle),
        )
      : manyDomainEntries;

    return {
      status: 'ready',
      source: 'file',
      behavior: 'Domain',
      format: 'MrsRule',
      totalRules: filtered === manyDomainEntries ? 90 : filtered.length,
      matchedRules: filtered.length,
      offset,
      limit,
      entries: filtered.slice(offset, offset + limit),
    };
  }

  if (query.name === 'unsupported-mrs-v2') {
    return {
      status: 'unsupported_format',
      source: 'file',
      behavior: 'Domain',
      format: 'MrsRule',
      totalRules: 0,
      matchedRules: 0,
      offset: 0,
      limit,
      entries: [],
    };
  }

  if (query.name === 'unfetched-provider') {
    return {
      status: 'missing_file',
      source: 'file',
      behavior: 'Domain',
      format: 'YamlRule',
      totalRules: 0,
      matchedRules: 0,
      offset: 0,
      limit,
      entries: [],
    };
  }

  if (query.name === 'empty-inline') {
    return {
      status: 'ready',
      source: 'inline',
      behavior: 'Domain',
      format: 'YamlRule',
      totalRules: 0,
      matchedRules: 0,
      offset: 0,
      limit,
      entries: [],
    };
  }

  return {
    status: 'not_found',
    source: 'file',
    behavior: '',
    format: '',
    totalRules: 0,
    matchedRules: 0,
    offset: 0,
    limit,
    entries: [],
  };
}

// Exercise the desktop list and detail with only the desktop RPC context.
// Discovery comes from the native bridge, never a preinstalled owner grant.
function desktopRoutes() {
  const root = createRootRoute({
    component: () => (
      <AppContentScrollArea className="h-screen">
        <ActivityProvider>
          <div className="flex h-screen w-full min-w-0 flex-col">
            <Outlet />
          </div>
        </ActivityProvider>
      </AppContentScrollArea>
    ),
  });
  const index = createRoute({
    getParentRoute: () => root,
    path: '/main/providers',
    component: ProvidersIndexRoute.options.component,
  });
  const detail = createRoute({
    getParentRoute: () => root,
    path: '/main/providers/rules/$key',
    component: RuleProviderDetailRoute.options.component,
  });
  const proxyDetail = createRoute({
    getParentRoute: () => root,
    path: '/main/providers/proxies/$key',
    component: ProxyProviderDetailRoute.options.component,
  });
  return root.addChildren([index, detail, proxyDetail]);
}

async function open(
  content: React.ReactNode,
  onRpcCall?: (method: string, params: Record<string, unknown>) => void,
  capabilities: RpcDescribeResponse = ownerSnapshot,
  readContent: (
    query: RuleProviderContentQuery,
  ) =>
    | RuleProviderContentPage
    | Promise<RuleProviderContentPage> = serveRuleProviderPage,
  nodeApi: {
    getProxies?: () => Proxies_Serialize;
    getProvider?: () => ProxyProviderSummary_Serialize;
    profile?: () =>
      string | null | undefined | Promise<string | null | undefined>;
    healthcheck?: () => Promise<null>;
    getDelay?: () => { delay: number } | Promise<{ delay: number }>;
  } = {},
) {
  vi.stubGlobal('isTauri', true);
  const transport = createDefaultRpcTransport({
    bridge: 'tauri',
    platform: { surface: 'desktop' },
  });
  const rpc = createRpcClient(transport);
  mockIPC(
    (command, args) => {
      if (
        command === 'plugin:clipboard-manager|write_text' ||
        command === 'update_proxy_provider' ||
        command === 'clash_api_update_providers_rules'
      ) {
        onRpcCall?.(command, args as Record<string, unknown>);
        return null;
      }
      if (command === 'get_profiles') {
        onRpcCall?.(command, args as Record<string, unknown>);
        return Promise.resolve(
          nodeApi.profile ? nodeApi.profile() : 'active',
        ).then((current) => ({
          ...(current === undefined ? {} : { current }),
          items: [],
          valid: [],
        }));
      }
      if (command === 'plugin:dialog|message') {
        onRpcCall?.(command, args as Record<string, unknown>);
        return null;
      }
      if (command === 'clash_api_get_proxy_delay') {
        onRpcCall?.(command, args as Record<string, unknown>);
        return nodeApi.getDelay?.() ?? { delay: 42 };
      }
      if (command !== 'call_rpc') {
        onRpcCall?.(command, args as Record<string, unknown>);
        throw new Error('unexpected IPC: ' + command);
      }
      const { method, params = {} } = args as {
        method: string;
        params?: Record<string, unknown>;
      };
      onRpcCall?.(method, params);

      if (method === 'rpc_describe') return capabilities;
      if (method === 'clash_api_healthcheck_proxy_provider') {
        return nodeApi.healthcheck?.() ?? null;
      }
      if (method === 'get_proxies') return nodeApi.getProxies?.() ?? proxies;
      if (method === 'clash_api_get_providers_proxies') {
        return { sub: nodeApi.getProvider?.() ?? proxyProvider };
      }
      if (method === 'clash_api_get_providers_rules') {
        return {
          providers: Object.fromEntries(
            ['classical-set', 'paged-mrs'].map((name) => [
              name,
              {
                name,
                type: 'Rule',
                vehicleType: 'File',
                updatedAt: null,
                ruleCount:
                  name === 'classical-set' ? 2 : manyDomainEntries.length,
                behavior: null,
                format: null,
              },
            ]),
          ),
        };
      }
      if (method === 'clash_api_get_rules') return rules;
      if (method === 'clash_api_get_rule_provider_content') {
        const query = params.query as RuleProviderContentQuery;
        return readContent(query);
      }

      throw new Error('unexpected rpc: ' + method);
    },
    { shouldMockEvents: true },
  );

  const queries = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });

  const desktop = content === null;
  const router = createRouter({
    routeTree: desktop
      ? desktopRoutes()
      : createRootRoute({ component: () => content }),
    history: createMemoryHistory({
      initialEntries: [desktop ? '/main/providers' : '/'],
    }),
  });

  const screen = await render(
    <QueryClientProvider client={queries}>
      <RpcProvider rpc={rpc}>
        <BlockTaskProvider>
          <TooltipProvider>
            {desktop ? (
              <RouterProvider router={router} />
            ) : (
              <CapabilitiesProvider snapshot={capabilities}>
                <RouterProvider router={router} />
              </CapabilitiesProvider>
            )}
          </TooltipProvider>
        </BlockTaskProvider>
      </RpcProvider>
    </QueryClientProvider>,
  );

  return {
    screen,
    waitForMutations: () => expect.poll(() => queries.isMutating()).toBe(0),
    cleanup: async () => {
      await screen.unmount();
      transport.events.dispose();
      queries.clear();
      await Promise.resolve();
      clearMocks();
      vi.unstubAllGlobals();
    },
  };
}

// Use the same root mode markers as desktop-entry before mounting. This only
// exercises the two static palettes, not changing a user's theme preference.
function applyStaticTheme(mode: 'light' | 'dark') {
  const root = document.documentElement;
  const before = root.className;
  root.classList.add('chimera-main');
  root.classList.toggle('dark', mode === 'dark');
  return () => {
    root.className = before;
  };
}

for (const mode of ['light', 'dark'] as const) {
  test(
    'the ' +
      mode +
      ' provider list and proxy use the raised surface, with a separate footer',
    async ({ onTestFinished }) => {
      onTestFinished(applyStaticTheme(mode));
      const { screen, cleanup } = await open(null);
      onTestFinished(cleanup);
      const proxy = screen.getByRole('link', { name: /\bsub\b/ });
      const rule = screen.getByRole('link', { name: /classical-set/ });
      const checkCard = (element: Element) => {
        const style = getComputedStyle(element);
        expect(style.backgroundColor).toBe(
          mode === 'light' ? 'rgb(231, 232, 241)' : 'rgb(29, 32, 38)',
        );
        expect(style.borderTopLeftRadius).toBe('28px');
        expect(style.boxShadow).toBe('none');
      };
      for (const link of [proxy, rule]) {
        await expect.element(link).toBeVisible();
        checkCard(link.element().closest('[data-slot="providers-card"]')!);
      }
      const action = screen.getByRole('button', {
        name: m.providers_update_provider() + ' sub',
        exact: true,
      });
      await expect.element(action).toBeVisible();
      expect(
        action.element().getBoundingClientRect().top -
          proxy.element().getBoundingClientRect().bottom,
      ).toBeGreaterThanOrEqual(8);
      await proxy.click();
      await expect.element(screen.getByText('in-a')).toBeVisible();
      checkCard(
        screen.container.querySelector(
          '[data-slot="providers-proxy-info-card"]',
        )!,
      );
      checkCard(
        screen.container.querySelector(
          '[data-slot="providers-subscription-card"]',
        )!,
      );
    },
  );

  test(
    'rule provider facts keep the ' + mode + ' inspection colors and shape',
    async ({ onTestFinished }) => {
      onTestFinished(applyStaticTheme(mode));
      const { screen, cleanup } = await open(
        <RuleInfoCard
          data={{
            name: 'classical-set',
            type: 'Rule',
            vehicleType: 'HTTP',
            updatedAt: null,
            ruleCount: 1234,
            behavior: 'Classical',
            format: 'YamlRule',
          }}
        />,
      );
      onTestFinished(cleanup);
      await expect.element(screen.getByText('1,234')).toBeVisible();
      const count = screen.container.querySelector(
        '[data-slot="providers-info-rule-count"]',
      )!;
      const groups = [
        ['HTTP/Rule', 'rgb(219, 225, 255)', 'rgb(0, 61, 169)'],
        ['Classical', 'rgb(238, 220, 255)', 'rgb(93, 40, 156)'],
        ['YamlRule', 'rgb(148, 248, 171)', 'rgb(0, 82, 38)'],
      ];
      for (const [label, light, dark] of groups) {
        const value = screen.getByText(label);
        await expect.element(value).toBeVisible();
        const row = value.element().closest('dl > div')!;
        const icon = row.querySelector('span')!;
        const style = getComputedStyle(row);
        expect(style.backgroundColor).toBe(
          mode === 'light' ? 'rgb(237, 237, 246)' : 'rgb(29, 32, 38)',
        );
        expect(style.borderTopLeftRadius).toBe('16px');
        expect(getComputedStyle(icon).backgroundColor).toBe(
          mode === 'light' ? light : dark,
        );
        expect(getComputedStyle(icon).borderTopLeftRadius).toBe('12px');
      }
      expect(getComputedStyle(count).borderTopLeftRadius).toBe('20px');
      const card = getComputedStyle(
        count.closest('[data-slot="providers-info-card"]')!,
      );
      expect(card.borderTopLeftRadius).toBe('28px');
      expect(card.backgroundColor).toBe(
        mode === 'light' ? 'rgb(255, 255, 255)' : 'rgb(23, 26, 31)',
      );
    },
  );
}

test('a rule provider lists the rule sets that read it and their policy', async ({
  onTestFinished,
}) => {
  const { screen, cleanup } = await open(
    <ReferencesCard provider="advertising" />,
  );
  onTestFinished(cleanup);

  await expect.element(screen.getByText('REJECT-GROUP')).toBeInTheDocument();

  // Another provider's rule set and another rule type on the same payload.
  expect(screen.container.textContent).not.toContain('PROXY-GROUP');
  expect(screen.container.textContent).not.toContain('DIRECT-GROUP');
});

test('a rule provider no rule reads has no references', async ({
  onTestFinished,
}) => {
  const { screen, cleanup } = await open(<ReferencesCard provider="unused" />);
  onTestFinished(cleanup);

  await expect
    .element(screen.getByText(m.providers_rules_references_empty()))
    .toBeInTheDocument();
  expect(
    screen.container.querySelector('[data-slot="providers-rule-reference"]'),
  ).toBeNull();
});

test('a classical rule provider lists payloads, rule types, modifiers, copies rules, and filters by search', async ({
  onTestFinished,
}) => {
  const copied: string[] = [];
  const { screen, cleanup } = await open(
    <div className="flex h-[480px] flex-col">
      <RuleSet provider="classical-set" />
    </div>,
    (method, params) => {
      if (
        method === 'plugin:clipboard-manager|write_text' &&
        typeof params.text === 'string'
      ) {
        copied.push(params.text);
      }
    },
  );
  onTestFinished(cleanup);

  await expect.element(screen.getByText('ads.example.com')).toBeInTheDocument();
  await expect.element(screen.getByText('#1')).toBeInTheDocument();
  await expect.element(screen.getByText('DOMAIN-SUFFIX')).toBeInTheDocument();
  await expect.element(screen.getByText('198.51.100.0/24')).toBeInTheDocument();
  await expect.element(screen.getByText('IP-CIDR')).toBeInTheDocument();
  await expect.element(screen.getByText('no-resolve')).toBeInTheDocument();

  await screen
    .getByRole('button', {
      name: `${m.common_copy()} IP-CIDR,198.51.100.0/24,no-resolve`,
    })
    .click();
  expect(copied).toEqual(['IP-CIDR,198.51.100.0/24,no-resolve']);

  const searchInput = screen.getByPlaceholder(
    m.providers_rules_contents_search_placeholder(),
  );
  await searchInput.fill('198.51.100');

  await expect.element(screen.getByText('198.51.100.0/24')).toBeInTheDocument();
  await expect
    .element(
      screen.getByText(
        m.providers_rules_contents_filtered_count({ matched: 1, total: 2 }),
      ),
    )
    .toBeInTheDocument();
  await vi.waitFor(() => {
    expect(screen.container.textContent).not.toContain('ads.example.com');
  });

  const onlyMatch = screen.getByRole('listitem');
  await expect.element(onlyMatch.getByText('#2')).toBeVisible();
  await expect.element(onlyMatch).toHaveAttribute('aria-posinset', '1');
  await expect.element(onlyMatch).toHaveAttribute('aria-setsize', '1');
  await searchInput.fill('nothing-matches-this-query');
  await expect
    .element(screen.getByText(m.providers_rules_contents_search_empty()))
    .toBeInTheDocument();

  await screen
    .getByRole('status')
    .getByRole('button', { name: m.common_clear() })
    .click();
  await expect.element(screen.getByText('ads.example.com')).toBeInTheDocument();
});

test('a large rule provider virtualizes rows and loads subsequent pages on scroll in pane layout', async ({
  onTestFinished,
}) => {
  const requestedOffsets: number[] = [];
  const { screen, cleanup } = await open(
    <div className="flex h-[480px] flex-col">
      <RuleSet provider="paged-mrs" pageSize={30} layout="pane" />
    </div>,
    (method, params) => {
      if (method === 'clash_api_get_rule_provider_content') {
        const query = params.query as RuleProviderContentQuery;
        requestedOffsets.push(query.offset ?? 0);
      }
    },
  );
  onTestFinished(cleanup);

  await expect
    .element(screen.getByText('+.rule-001.example.net'))
    .toBeInTheDocument();
  expect(requestedOffsets).toEqual([0]);
  expect(
    screen.container.querySelectorAll('[data-slot="providers-rule-entry"]')
      .length,
  ).toBeLessThan(25);

  await screen.getByText('+.rule-001.example.net').click();
  await userEvent.keyboard('{End}');
  await expect.poll(() => requestedOffsets.slice()).toContain(30);
  await expect
    .element(screen.getByText('+.rule-031.example.net'))
    .toBeInTheDocument();

  expect(
    screen.container.querySelectorAll('[data-slot="providers-rule-entry"]')
      .length,
  ).toBeLessThan(25);
});

test('inline layout shares the outer scroll surface without nested scroll areas', async ({
  onTestFinished,
}) => {
  const requestedOffsets: number[] = [];
  const { screen, cleanup } = await open(
    <ScrollArea
      data-slot="test-outer-scroll-area"
      className="h-[480px]"
      type="hover"
    >
      <div className="h-40">Header cards</div>

      <RuleSet provider="paged-mrs" pageSize={30} layout="inline" />
    </ScrollArea>,
    (method, params) => {
      if (method === 'clash_api_get_rule_provider_content') {
        const query = params.query as RuleProviderContentQuery;
        requestedOffsets.push(query.offset ?? 0);
      }
    },
  );
  onTestFinished(cleanup);

  await expect
    .element(screen.getByText('+.rule-001.example.net'))
    .toBeInTheDocument();
  expect(
    screen.container.querySelector('[data-slot="providers-rules-scroll-area"]'),
  ).toBeNull();
  expect(
    screen.container.querySelectorAll('[data-slot="providers-rule-entry"]')
      .length,
  ).toBeLessThan(25);

  await screen.getByText('+.rule-001.example.net').click();
  await userEvent.keyboard('{End}');
  await expect.poll(() => requestedOffsets.slice()).toContain(30);
  await expect
    .element(screen.getByText('+.rule-031.example.net'))
    .toBeInTheDocument();

  expect(
    screen.container.querySelectorAll('[data-slot="providers-rule-entry"]')
      .length,
  ).toBeLessThan(25);
});

test('a rule provider surfaces explicit states for unsupported format, missing file, empty set, and restricted viewer', async ({
  onTestFinished,
}) => {
  const unsupported = await open(<RuleSet provider="unsupported-mrs-v2" />);
  onTestFinished(unsupported.cleanup);

  await expect
    .element(
      unsupported.screen.getByText(
        m.providers_rules_contents_unsupported_format({ format: 'MrsRule' }),
      ),
    )
    .toBeInTheDocument();
  await unsupported.cleanup();

  const onUpdate = vi.fn();
  const missing = await open(
    <RuleSet provider="unfetched-provider" onUpdateProvider={onUpdate} />,
  );
  onTestFinished(missing.cleanup);

  await expect
    .element(
      missing.screen.getByText(m.providers_rules_contents_missing_file()),
    )
    .toBeInTheDocument();
  await missing.screen
    .getByRole('button', { name: m.providers_update_provider() })
    .click();
  expect(onUpdate).toHaveBeenCalledTimes(1);
  await missing.cleanup();

  const empty = await open(<RuleSet provider="empty-inline" />);
  onTestFinished(empty.cleanup);

  await expect
    .element(empty.screen.getByText(m.providers_rules_contents_empty()))
    .toBeInTheDocument();
  await empty.cleanup();

  let calledWhenRestricted = false;
  const restrictedSnapshot: RpcDescribeResponse = {
    ...ownerSnapshot,
    principal: { kind: 'session', id: 'viewer-1' },
    role: 'viewer',
    permissions: { proxy: 'read' },
    transport: 'http',
    commands: [{ ...ownerSnapshot.commands[0], allowed: false }],
  };
  const restricted = await open(
    <RuleSet provider="classical-set" />,
    (method) => {
      if (method === 'clash_api_get_rule_provider_content') {
        calledWhenRestricted = true;
      }
    },
    restrictedSnapshot,
  );
  onTestFinished(restricted.cleanup);

  await expect
    .element(restricted.screen.getByText(m.auth_restricted_title()))
    .toBeInTheDocument();
  expect(calledWhenRestricted).toBe(false);
});

for (const allowed of [true, false]) {
  test(`WebUI requests rule contents only after expanding a permitted provider (allowed=${allowed})`, async ({
    onTestFinished,
  }) => {
    const requested: string[] = [];
    const viewer: RpcDescribeResponse = {
      ...ownerSnapshot,
      transport: 'http',
      principal: { kind: 'session', id: 'test-session' },
      role: null,
      permissions: { proxy: allowed ? 'write' : 'read' },
      commands: [
        {
          ...ownerSnapshot.commands[0],
          name: 'clash_api_get_providers_rules',
          sensitive: false,
        },
        { ...ownerSnapshot.commands[0], allowed },
      ],
    };
    const { screen, cleanup } = await open(
      <ProvidersPage />,
      (method, params) => {
        if (method === 'clash_api_get_rule_provider_content') {
          requested.push((params.query as RuleProviderContentQuery).name);
        }
      },
      viewer,
    );
    onTestFinished(cleanup);
    await expect.element(screen.getByText('classical-set')).toBeVisible();
    expect(requested).toEqual([]);
    const toggle = (name: string) =>
      screen.getByRole('button', {
        name: `${m.providers_rules_contents_title()} · ${name}`,
      });
    if (!allowed) {
      await expect.element(toggle('classical-set')).not.toBeInTheDocument();
      await expect.element(toggle('paged-mrs')).not.toBeInTheDocument();
      expect(requested).toEqual([]);
      return;
    }
    await toggle('classical-set').click();
    await expect.element(screen.getByText('ads.example.com')).toBeVisible();
    expect(requested).toEqual(['classical-set']);
    await toggle('paged-mrs').click();
    await expect
      .element(screen.getByText('+.rule-001.example.net'))
      .toBeVisible();
    await expect
      .element(screen.getByText('ads.example.com'))
      .not.toBeInTheDocument();
    expect(requested).toEqual(['classical-set', 'paged-mrs']);
    await toggle('paged-mrs').click();
    await expect
      .element(screen.getByText('+.rule-001.example.net'))
      .not.toBeInTheDocument();
    await expect
      .element(
        screen.getByRole('button', { name: m.providers_update_provider() }),
      )
      .not.toBeInTheDocument();
  });
}

test('a successful toolbar update replaces visible content and keeps the current filter across layouts', async ({
  onTestFinished,
}) => {
  const viewport = [window.innerWidth, window.innerHeight] as const;
  onTestFinished(async () => {
    await page.viewport(...viewport);
  });
  await page.viewport(1180, 760);
  const updates: unknown[] = [];
  const data = {
    name: 'classical-set',
    type: 'Rule',
    vehicleType: 'HTTP',
    updatedAt: new Date().toISOString(),
    ruleCount: 2,
    behavior: 'Classical',
    format: 'YamlRule',
  };
  const { screen, cleanup } = await open(
    <ActivityProvider>
      <div className="flex h-screen w-full min-w-0 flex-col">
        <RuleProviderDetail provider={data.name} data={data} />
      </div>
    </ActivityProvider>,
    (method, params) => {
      if (method === 'clash_api_update_providers_rules') {
        updates.push(params.name);
      }
    },
    ownerSnapshot,
    (query) => {
      const result = serveRuleProviderPage(query);
      if (!updates.length) return result;
      return {
        ...result,
        entries: result.entries.map((entry) => ({
          ...entry,
          payload: entry.payload.replace('ads.example.com', 'news.example.com'),
        })),
      };
    },
  );
  onTestFinished(cleanup);
  await document.fonts.ready;
  const search = () =>
    screen.getByRole('searchbox', {
      name: m.providers_rules_contents_search_placeholder(),
    });
  await expect.element(screen.getByText('ads.example.com')).toBeVisible();
  await expect
    .element(
      screen.getByRole('complementary', { name: m.providers_info_title() }),
    )
    .toBeVisible();
  await search().fill('DOMAIN-SUFFIX');
  await expect
    .element(screen.getByText('198.51.100.0/24'))
    .not.toBeInTheDocument();
  await screen
    .getByRole('button', { name: m.providers_update_provider() })
    .click();
  await expect.element(screen.getByText('news.example.com')).toBeVisible();
  await expect
    .element(screen.getByText('ads.example.com'))
    .not.toBeInTheDocument();
  expect(updates).toEqual([data.name]);
  await page.viewport(520, 840);
  await expect
    .element(
      screen.getByRole('complementary', { name: m.providers_info_title() }),
    )
    .not.toBeInTheDocument();
  await expect.element(search()).toHaveValue('DOMAIN-SUFFIX');
  await expect.element(screen.getByText('news.example.com')).toBeVisible();
  await expect
    .element(screen.getByText('198.51.100.0/24'))
    .not.toBeInTheDocument();
  const compact = screen.getByRole('button', {
    name: m.providers_update_provider(),
  });
  await expect.element(compact).toBeVisible();
  const iconButton = compact.element().getBoundingClientRect();
  expect(iconButton.width).toBe(40);
  expect(iconButton.height).toBe(40);
});

test('same-name rule providers refresh in place on profile and Clash configuration changes', async ({
  onTestFinished,
}) => {
  let domain = 'old.example.invalid';
  const { screen, cleanup } = await open(
    <MutationProvider>
      <RuleSet provider="classical-set" />
    </MutationProvider>,
    undefined,
    ownerSnapshot,
    (query) => {
      const page = serveRuleProviderPage(query);
      return {
        ...page,
        entries: page.entries.map((item) =>
          item.index === 1 ? { ...item, payload: domain } : item,
        ),
      };
    },
  );
  onTestFinished(cleanup);
  await expect.element(screen.getByText('old.example.invalid')).toBeVisible();

  domain = 'new-profile.example.invalid';
  await events.stateChangedEvent.emit({ kind: 'profiles', files: [] });
  await expect
    .element(screen.getByText('new-profile.example.invalid'))
    .toBeVisible();
  await expect
    .element(screen.getByText('old.example.invalid'))
    .not.toBeInTheDocument();

  domain = 'new-config.example.invalid';
  await events.stateChangedEvent.emit({ kind: 'clash_config' });
  await expect
    .element(screen.getByText('new-config.example.invalid'))
    .toBeVisible();
  await expect
    .element(screen.getByText('new-profile.example.invalid'))
    .not.toBeInTheDocument();
});

for (const allowed of [true, false]) {
  test(`desktop list opens a rule detail after discovery (allowed=${allowed})`, async ({
    onTestFinished,
  }) => {
    const calls: string[] = [];
    const snapshot: RpcDescribeResponse = {
      ...ownerSnapshot,
      commands: ownerSnapshot.commands.map((command) => ({
        ...command,
        allowed,
      })),
    };
    const { screen, cleanup } = await open(
      null,
      (method) => calls.push(method),
      snapshot,
    );
    onTestFinished(cleanup);
    const link = screen.getByRole('link', { name: /classical-set/ });
    await expect.element(link).toBeVisible();
    expect(calls).not.toContain('clash_api_get_rule_provider_content');
    await link.click();
    if (allowed) {
      await expect.element(screen.getByText('ads.example.com')).toBeVisible();
      expect(
        calls.filter(
          (method) =>
            method === 'rpc_describe' ||
            method === 'clash_api_get_rule_provider_content',
        ),
      ).toEqual(['rpc_describe', 'clash_api_get_rule_provider_content']);
    } else {
      await expect
        .element(screen.getByText(m.auth_restricted_title()))
        .toBeVisible();
      await expect
        .element(
          screen.getByRole('button', { name: m.providers_update_provider() }),
        )
        .not.toBeInTheDocument();
      expect(calls).toContain('rpc_describe');
      expect(calls).not.toContain('clash_api_get_rule_provider_content');
    }
  });
}

test('desktop discovery failure keeps rule contents private until a successful retry', async ({
  onTestFinished,
}) => {
  let attempts = 0;
  const calls: string[] = [];
  const { screen, cleanup } = await open(null, (method) => {
    calls.push(method);
    if (method === 'rpc_describe' && ++attempts === 1) {
      throw new Error('discovery unavailable');
    }
  });
  onTestFinished(cleanup);
  await screen.getByRole('link', { name: /classical-set/ }).click();
  await expect
    .element(
      screen
        .getByRole('alert')
        .getByText(m.webui_connection_error(), { exact: true }),
    )
    .toBeVisible();
  expect(calls).not.toContain('clash_api_get_rule_provider_content');
  await screen.getByRole('button', { name: m.webui_retry() }).click();
  await expect.element(screen.getByText('ads.example.com')).toBeVisible();
  expect(attempts).toBe(2);
  expect(
    calls.filter((m) => m === 'clash_api_get_rule_provider_content'),
  ).toHaveLength(1);
});

test('updating while the first read is pending cannot put stale contents back on screen', async ({
  onTestFinished,
}) => {
  const pending = Promise.withResolvers<RuleProviderContentPage>();
  const oldPage = serveRuleProviderPage({ name: 'classical-set' });
  let updated = false;
  const reads: string[] = [];
  const { screen, cleanup } = await open(
    null,
    (method) => {
      if (method === 'clash_api_update_providers_rules') updated = true;
    },
    ownerSnapshot,
    (query) => {
      reads.push(updated ? 'new' : 'old');
      if (!updated) return pending.promise;
      const result = serveRuleProviderPage(query);
      return {
        ...result,
        entries: result.entries.map((e) => ({
          ...e,
          payload: e.payload.replace(
            'ads.example.com',
            'fresh.example.invalid',
          ),
        })),
      };
    },
  );
  onTestFinished(async () => {
    pending.resolve(oldPage);
    await cleanup();
  });
  await screen.getByRole('link', { name: /classical-set/ }).click();
  await expect.poll(() => reads.slice()).toEqual(['old']);
  await screen
    .getByRole('button', { name: m.providers_update_provider() })
    .click();
  await expect.poll(() => updated).toBe(true);
  await expect.element(screen.getByText('fresh.example.invalid')).toBeVisible();
  pending.resolve(oldPage);
  await pending.promise;
  await expect
    .element(
      screen.getByRole('button', { name: m.providers_update_provider() }),
    )
    .toBeEnabled();
  expect(reads).toEqual(['old', 'new']);
  await expect
    .element(screen.getByText('ads.example.com'))
    .not.toBeInTheDocument();
  await expect.element(screen.getByText('fresh.example.invalid')).toBeVisible();
});

test('a proxy provider lists only its own nodes', async ({
  onTestFinished,
}) => {
  const { screen, cleanup } = await open(<ProviderNodes provider="sub" />);
  onTestFinished(cleanup);

  await expect.element(screen.getByText('in-a')).toBeInTheDocument();
  await expect.element(screen.getByText('in-b')).toBeInTheDocument();

  // Another provider's node, a built-in and a group are not its nodes.
  expect(screen.container.textContent).not.toContain('elsewhere');
  expect(screen.container.textContent).not.toContain('DIRECT');
  expect(screen.container.textContent).not.toContain('Auto');
});

test('a proxy provider no group uses says so instead of listing nodes', async ({
  onTestFinished,
}) => {
  const { screen, cleanup } = await open(<ProviderNodes provider="unused" />);
  onTestFinished(cleanup);

  await expect
    .element(screen.getByText(m.providers_proxies_nodes_empty()))
    .toBeInTheDocument();
  expect(
    screen.container.querySelector('[data-slot="providers-node"]'),
  ).toBeNull();
});

test('the provider list keeps both rule links usable in one narrow column and expands when wide', async ({
  onTestFinished,
}) => {
  const viewport = [window.innerWidth, window.innerHeight] as const;
  onTestFinished(async () => {
    await page.viewport(...viewport);
  });
  await page.viewport(412, 840);
  const { screen, cleanup } = await open(null);
  onTestFinished(cleanup);
  const first = screen.getByRole('link', { name: /classical-set/ });
  const next = screen.getByRole('link', { name: /paged-mrs/ });
  await expect.element(first).toBeVisible();
  await expect.element(next).toBeVisible();
  await document.fonts.ready;
  const boxes = () =>
    [first, next].map((link) => link.element().getBoundingClientRect());
  const [narrowFirst, narrowNext] = boxes();
  expect(narrowNext.top).toBeGreaterThanOrEqual(narrowFirst.bottom);
  expect(narrowFirst.left).toBeGreaterThanOrEqual(0);
  expect(narrowNext.right).toBeLessThanOrEqual(window.innerWidth);
  await page.viewport(1180, 840);
  await expect
    .poll(() => {
      const [a, b] = boxes();
      return a.top === b.top && a.right <= b.left;
    })
    .toBe(true);
  await first.click();
  await expect.element(screen.getByText('ads.example.com')).toBeVisible();
});

test('keyboard focus moves from a card link to its own action and back without refreshing', async ({
  onTestFinished,
}) => {
  const writes: string[] = [];
  const { screen, cleanup } = await open(null, (method) => {
    if (
      method === 'update_proxy_provider' ||
      method === 'clash_api_update_providers_rules'
    ) {
      writes.push(method);
    }
  });
  onTestFinished(cleanup);
  const link = screen.getByRole('link', { name: /\bsub\b/ });
  const action = screen.getByRole('button', {
    name: m.providers_update_provider() + ' sub',
    exact: true,
  });
  await expect.element(link).toBeVisible();
  await userEvent.keyboard('{Tab}{Tab}');
  await expect.element(link).toHaveFocus();
  await userEvent.keyboard('{Tab}');
  await expect.element(action).toHaveFocus();
  await userEvent.keyboard('{Shift>}{Tab}{/Shift}');
  await expect.element(link).toHaveFocus();
  await userEvent.keyboard('{Enter}');
  await expect.element(screen.getByText('in-a')).toBeVisible();
  expect(writes).toEqual([]);
});

test('named card updates are separate from opening details and refresh the formatted count', async ({
  onTestFinished,
}) => {
  const requests: unknown[] = [];
  let item = proxyProvider;
  const { screen, cleanup } = await open(
    null,
    (method, params) => {
      if (
        method !== 'update_proxy_provider' &&
        method !== 'clash_api_update_providers_rules'
      ) {
        return;
      }
      requests.push([method, params.name]);
      if (method === 'update_proxy_provider') {
        item = { ...proxyProvider, proxyCount: 1234 };
      }
    },
    ownerSnapshot,
    undefined,
    { getProvider: () => item },
  );
  onTestFinished(cleanup);
  const proxy = screen.getByRole('link', { name: /\bsub\b/ });
  const rule = screen.getByRole('link', { name: /classical-set/ });
  const update = (name: string) =>
    screen.getByRole('button', {
      name: m.providers_update_provider() + ' ' + name,
      exact: true,
    });
  await expect.element(proxy).toBeVisible();
  await expect.element(rule).toBeVisible();
  await expect.element(proxy.getByText('2 Proxies')).toBeVisible();
  await expect.element(proxy.getByText('30.00%')).toBeVisible();
  await expect.element(update('sub')).toBeEnabled();
  await update('sub').click();
  await expect.element(proxy.getByText('1,234 Proxies')).toBeVisible();
  expect(requests).toEqual([['update_proxy_provider', 'sub']]);
  await update('classical-set').click();
  await expect
    .poll(() => requests.slice())
    .toEqual([
      ['update_proxy_provider', 'sub'],
      ['clash_api_update_providers_rules', 'classical-set'],
    ]);
  await expect.element(update('classical-set')).toBeEnabled();
  await expect.element(rule).toBeVisible();
  await rule.click();
  await expect.element(screen.getByText('ads.example.com')).toBeVisible();
  expect(requests).toHaveLength(2);
});

test('desktop provider nodes show default history, use provider delay and never change selection', async ({
  onTestFinished,
}) => {
  const viewport = [window.innerWidth, window.innerHeight] as const;
  onTestFinished(async () => {
    await page.viewport(...viewport);
  });
  await page.viewport(1180, 760);
  const calls: { method: string; params: Record<string, unknown> }[] = [];
  const { screen, cleanup } = await open(null, (method, params) => {
    calls.push({ method, params });
  });
  onTestFinished(cleanup);
  await screen.getByRole('link', { name: /\bsub\b/ }).click();
  await expect.element(screen.getByText('in-a')).toBeVisible();
  await expect.element(screen.getByText('in-b')).toBeVisible();
  await expect.element(screen.getByText('36 ms')).toBeVisible();
  await expect.element(screen.getByText('125 ms')).not.toBeInTheDocument();
  await expect.element(screen.getByText('30.00%')).toBeVisible();
  await expect
    .element(screen.getByText('1 KiB', { exact: true }))
    .toBeVisible();
  await expect
    .element(screen.getByText('2 KiB', { exact: true }))
    .toBeVisible();
  await expect
    .element(screen.getByText('3 KiB', { exact: true }))
    .toBeVisible();
  await expect
    .element(screen.getByText('10 KiB', { exact: true }))
    .toBeVisible();
  await expect.element(screen.getByText(/2030-01-0[23]/)).toBeVisible();
  await document.fonts.ready;
  const expiry = screen.getByText(/2030-01-0[23]/).element();
  expect(expiry.scrollWidth).toBeLessThanOrEqual(expiry.clientWidth + 1);
  const actions = () =>
    calls.filter(({ method }) =>
      [
        'clash_api_get_proxy_delay',
        'test_native_proxy_node_delay',
        'select_proxy',
        'clear_proxy_fixed',
        'clash_api_healthcheck_proxy_provider',
      ].includes(method),
    );
  await screen.getByText('in-a').click();
  expect(actions()).toEqual([]);
  await screen
    .getByRole('button', {
      name: m.proxies_group_delay_test_title() + ' (in-a)',
      exact: true,
    })
    .click();
  await expect.element(screen.getByText('42 ms')).toBeVisible();
  await expect.element(screen.getByText('36 ms')).not.toBeInTheDocument();
  expect(actions()).toEqual([
    {
      method: 'clash_api_get_proxy_delay',
      params: { name: 'in-a', url: null, provider: 'sub', expected: null },
    },
  ]);
});

test('node tests wait for the initial profile before accepting a click', async ({
  onTestFinished,
}) => {
  const pending = Promise.withResolvers<string>();
  const calls: string[] = [];
  const { screen, cleanup } = await open(
    <ProviderNodes provider="sub" />,
    (method) => calls.push(method),
    ownerSnapshot,
    undefined,
    { profile: () => pending.promise },
  );
  onTestFinished(async () => {
    pending.resolve('active');
    await cleanup();
  });
  const trigger = screen.getByRole('button', {
    name: m.proxies_group_delay_test_title() + ' (in-a)',
    exact: true,
  });
  await expect.element(screen.getByText('36 ms')).toBeVisible();
  await expect.element(trigger).toBeDisabled();
  expect(calls).not.toContain('clash_api_get_proxy_delay');
  pending.resolve('active');
  await expect.element(trigger).toBeEnabled();
  await trigger.click();
  await expect.element(screen.getByText('42 ms')).toBeVisible();
  expect(
    calls.filter((method) => method === 'clash_api_get_proxy_delay'),
  ).toHaveLength(1);
});

for (const current of [null, undefined]) {
  test(
    'a loaded profile document with current ' +
      String(current) +
      ' permits an explicit test',
    async ({ onTestFinished }) => {
      const { screen, cleanup } = await open(
        <ProviderNodes provider="sub" />,
        undefined,
        ownerSnapshot,
        undefined,
        { profile: () => current },
      );
      onTestFinished(cleanup);
      const trigger = screen.getByRole('button', {
        name: m.proxies_group_delay_test_title() + ' (in-a)',
        exact: true,
      });
      await expect.element(trigger).toBeEnabled();
      await trigger.click();
      await expect.element(screen.getByText('42 ms')).toBeVisible();
    },
  );
}

test('retrying a failed profile read restores checks without starting them', async ({
  onTestFinished,
}) => {
  // MutationProvider refreshes subscribed keys as soon as its listener is ready.
  // Keep the source unavailable for all startup reads, then recover before Retry.
  let available = false;
  let reads = 0;
  const calls: string[] = [];
  const { screen, cleanup } = await open(
    <MutationProvider>
      <ProviderActivity>
        <ProxyInfoCard data={proxyProvider} />
        <ProviderNodes provider="sub" />
      </ProviderActivity>
    </MutationProvider>,
    (method) => calls.push(method),
    ownerSnapshot,
    undefined,
    {
      profile: async () => {
        reads++;
        if (!available) throw new Error('profile read failed');
        return 'active';
      },
    },
  );
  onTestFinished(cleanup);
  const delay = screen.getByRole('button', {
    name: m.proxies_group_delay_test_title() + ' (in-a)',
    exact: true,
  });
  const healthcheck = screen.getByRole('button', {
    name: m.providers_healthcheck_provider(),
  });
  const message = screen.getByText(
    m.dashboard_widget_subscription_quota_load_failed(),
  );
  await expect.element(message).toBeVisible();
  await expect.element(screen.getByText('36 ms')).toBeVisible();
  await expect.element(delay).toBeDisabled();
  await expect.element(healthcheck).toBeDisabled();
  const attemptsBeforeRetry = reads;
  expect(attemptsBeforeRetry).toBeGreaterThan(0);
  available = true;
  await screen.getByRole('button', { name: m.webui_retry() }).click();
  await expect.element(message).not.toBeInTheDocument();
  await expect.element(delay).toBeEnabled();
  await expect.element(healthcheck).toBeEnabled();
  expect(reads).toBe(attemptsBeforeRetry + 1);
  expect(calls).not.toContain('clash_api_get_proxy_delay');
  expect(calls).not.toContain('clash_api_healthcheck_proxy_provider');
});

test('a read-only provider session cannot start a node test', async ({
  onTestFinished,
}) => {
  const calls: string[] = [];
  const { screen, cleanup } = await open(
    <ProviderNodes provider="sub" />,
    (method) => calls.push(method),
    {
      ...ownerSnapshot,
      permissions: { proxy: 'read' },
      role: null,
      commands: ownerSnapshot.commands.filter((c) => c.name === 'get_proxies'),
    },
  );
  onTestFinished(cleanup);
  await expect.element(screen.getByText('in-a')).toBeVisible();
  await expect
    .element(
      screen.getByRole('button', {
        name: m.proxies_group_delay_test_title() + ' (in-a)',
        exact: true,
      }),
    )
    .toBeDisabled();
  expect(calls).toEqual(['get_proxies']);
});

test('provider quota stays bounded when counters are invalid or exceed the allowance', async ({
  onTestFinished,
}) => {
  const { screen, cleanup } = await open(
    <SubscriptionCard
      data={{
        ...proxyProvider,
        subscriptionInfo: {
          Total: 1024,
          Download: 2048,
          Upload: -100,
          Expire: 0,
        },
      }}
    />,
  );
  onTestFinished(cleanup);
  await expect.element(screen.getByText('100.00%')).toBeVisible();
  await expect.element(screen.getByText('0 B', { exact: true })).toBeVisible();
  await expect
    .element(
      screen.getByText(m.dashboard_widget_subscription_quota_expiry_unknown()),
    )
    .toBeVisible();
});

test('a rejected node test preserves its last result and the next click recovers', async ({
  onTestFinished,
}) => {
  let attempts = 0;
  const { screen, cleanup } = await open(
    <ProviderNodes provider="sub" />,
    undefined,
    ownerSnapshot,
    undefined,
    {
      getDelay() {
        if (++attempts === 1) throw new Error('not available');
        return { delay: 81 };
      },
    },
  );
  onTestFinished(cleanup);
  const trigger = screen.getByRole('button', {
    name: m.proxies_group_delay_test_title() + ' (in-a)',
    exact: true,
  });
  await expect.element(screen.getByText('36 ms')).toBeVisible();
  await trigger.click();
  const alert = page.getByRole('alert');
  await expect
    .element(alert.getByText(m.error_clash_read_delay_test_failed()))
    .toBeVisible();
  await expect.element(screen.getByText('36 ms')).toBeVisible();
  await alert.getByRole('button').click();
  await expect.element(alert).not.toBeInTheDocument();
  await trigger.click();
  await expect.element(screen.getByText('81 ms')).toBeVisible();
  expect(attempts).toBe(2);
});

test('a late node sample cannot replace the new profile’s same-name node', async ({
  onTestFinished,
}) => {
  const pending = Promise.withResolvers<{ delay: number }>();
  let current = proxies;
  const { screen, cleanup, waitForMutations } = await open(
    <MutationProvider>
      <ProviderNodes provider="sub" />
    </MutationProvider>,
    undefined,
    ownerSnapshot,
    undefined,
    {
      getProxies: () => current,
      profile: () => (current === proxies ? 'active' : 'next'),
      getDelay: () => pending.promise,
    },
  );
  onTestFinished(async () => {
    pending.resolve({ delay: 42 });
    await cleanup();
  });
  const test = screen.getByRole('button', {
    name: m.proxies_group_delay_test_title() + ' (in-a)',
    exact: true,
  });
  await expect.element(screen.getByText('36 ms')).toBeVisible();
  await test.click();
  await expect.element(test).toHaveAttribute('data-loading', 'true');
  current = {
    ...proxies,
    nodes: {
      ...proxies.nodes,
      'in-a': {
        ...proxies.nodes['in-a'],
        id: 'profile-b',
        extra: null,
        history: [{ time: '2030-01-01T00:00:00Z', delay: 81 }],
      },
    },
  };
  await events.stateChangedEvent.emit({ kind: 'profiles', files: [] });
  await expect.element(screen.getByText('81 ms')).toBeVisible();
  await expect.element(test).toHaveAttribute('data-loading', 'false');
  pending.resolve({ delay: 42 });
  await waitForMutations();
  await expect.element(screen.getByText('81 ms')).toBeVisible();
  await expect.element(screen.getByText('42 ms')).not.toBeInTheDocument();
});

test('group cards still select on their body and keep the latency control separate', async ({
  onTestFinished,
}) => {
  const onSelect = vi.fn(async () => {});
  const onDelay = vi.fn(async () => {});
  const item = proxies.nodes['in-a'];
  const { screen, cleanup } = await open(
    <DelayHistoryTooltip>
      <div>
        <ProxyNodeButton
          proxy={item}
          history={item.history}
          selectable
          delay={36}
          onSelect={onSelect}
          onDelayTest={onDelay}
        />
      </div>
    </DelayHistoryTooltip>,
  );
  onTestFinished(cleanup);
  await screen.getByText('36 ms').click();
  expect(onDelay).toHaveBeenCalledExactlyOnceWith(item);
  expect(onSelect).not.toHaveBeenCalled();
  await screen.getByText('in-a').click();
  expect(onSelect).toHaveBeenCalledExactlyOnceWith(item);
  expect(onDelay).toHaveBeenCalledTimes(1);
});

test('an explicit provider health check reports rejection and refreshes nodes and summary after recovery', async ({
  onTestFinished,
}) => {
  const checks: unknown[] = [];
  const messages: unknown[] = [];
  let current = proxies;
  let item = proxyProvider;
  const { screen, cleanup } = await open(
    null,
    (method, params) => {
      if (method === 'plugin:dialog|message') messages.push(params.message);
      if (method !== 'clash_api_healthcheck_proxy_provider') return;
      checks.push(params.name);
      if (checks.length === 1) throw new Error('simulated provider failure');
      item = { ...proxyProvider, proxyCount: 1 };
      current = {
        ...proxies,
        nodes: {
          'in-a': {
            ...proxies.nodes['in-a'],
            extra: null,
            history: [{ time: '2030-01-01T00:00:00Z', delay: 73 }],
          },
        },
      };
    },
    ownerSnapshot,
    undefined,
    { getProxies: () => current, getProvider: () => item },
  );
  onTestFinished(cleanup);
  await screen.getByRole('link', { name: /\bsub\b/ }).click();
  const trigger = screen.getByRole('button', {
    name: m.providers_healthcheck_provider(),
  });
  const error = m.providers_healthcheck_failed_message({ name: 'sub' });
  await expect.element(screen.getByText('in-b')).toBeVisible();
  await expect.element(screen.getByText('36 ms')).toBeVisible();
  expect(checks).toEqual([]);
  await trigger.click();
  await expect.element(screen.getByText(error)).toBeVisible();
  expect(messages).toEqual([error]);
  expect(checks).toEqual(['sub']);
  await expect.element(screen.getByText('36 ms')).toBeVisible();
  await trigger.click();
  await expect.element(screen.getByText('73 ms')).toBeVisible();
  await expect.element(screen.getByText('in-b')).not.toBeInTheDocument();
  await expect
    .element(
      screen.getByText(m.providers_proxies_proxy_count_label({ count: 1 })),
    )
    .toBeVisible();
  await expect.element(screen.getByText(error)).not.toBeInTheDocument();
  expect(checks).toEqual(['sub', 'sub']);
  expect(messages).toEqual([error]);
});

for (const phase of ['failed', 'pending'] as const) {
  test(
    'a ' + phase + ' health check stays with its original profile',
    async ({ onTestFinished }) => {
      const first = Promise.withResolvers<null>();
      const messages: unknown[] = [];
      let profile = 'original';
      let checks = 0;
      const { screen, cleanup, waitForMutations } = await open(
        <MutationProvider>
          <ProviderActivity>
            <ProxyInfoCard data={proxyProvider} />
            <ProviderNodes provider="sub" />
          </ProviderActivity>
        </MutationProvider>,
        (method, params) => {
          if (method === 'plugin:dialog|message') messages.push(params.message);
        },
        ownerSnapshot,
        undefined,
        {
          profile: () => profile,
          getProxies: () =>
            profile === 'original'
              ? proxies
              : { ...proxies, nodes: { 'in-a': proxies.nodes['in-a'] } },
          healthcheck: async () => (++checks === 1 ? first.promise : null),
        },
      );
      onTestFinished(async () => {
        first.resolve(null);
        await cleanup();
      });
      const trigger = screen.getByRole('button', {
        name: m.providers_healthcheck_provider(),
      });
      const update = screen.getByRole('button', {
        name: m.providers_update_provider(),
      });
      const error = m.providers_healthcheck_failed_message({ name: 'sub' });
      await expect.element(screen.getByText('in-b')).toBeVisible();
      await trigger.click();
      await expect.element(update).toBeDisabled();
      await expect.poll(() => checks).toBe(1);
      if (phase === 'failed') {
        first.reject(new Error('original provider rejected the health check'));
        await expect.element(screen.getByText(error)).toBeVisible();
        expect(messages).toEqual([error]);
      }
      profile = 'next';
      await events.stateChangedEvent.emit({ kind: 'profiles', files: [] });
      await expect.element(screen.getByText('in-b')).not.toBeInTheDocument();
      await expect.element(screen.getByText('in-a')).toBeVisible();
      await expect.element(update).toBeEnabled();
      await expect.element(screen.getByText(error)).not.toBeInTheDocument();
      await trigger.click();
      await expect.poll(() => checks).toBe(2);
      await expect.element(update).toBeEnabled();
      if (phase === 'pending') first.reject(new Error('late failure'));
      await waitForMutations();
      await expect.element(screen.getByText(error)).not.toBeInTheDocument();
      expect(messages).toEqual(phase === 'failed' ? [error] : []);
    },
  );
}
