import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import {
  createDefaultRpcTransport,
  createRpcClient,
  events,
  RpcProvider,
  type RpcDescribeResponse,
  type RuleProviderContentPage,
  type RuleProviderContentQuery,
  type RuleProviderRuleEntry,
} from '@chimera/interface';
import { ScrollArea } from '@chimera/ui/scroll-area';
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
import { Route as ProvidersIndexRoute } from '@/pages/(main)/main/providers/index';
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
      <ActivityProvider>
        <div className="flex h-screen w-full min-w-0 flex-col">
          <Outlet />
        </div>
      </ActivityProvider>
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
  return root.addChildren([index, detail]);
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
        command === 'clash_api_update_providers_rules'
      ) {
        onRpcCall?.(command, args as Record<string, unknown>);
        return null;
      }
      if (command !== 'call_rpc') throw new Error('unexpected IPC: ' + command);
      const { method, params = {} } = args as {
        method: string;
        params?: Record<string, unknown>;
      };
      onRpcCall?.(method, params);

      if (method === 'rpc_describe') return capabilities;
      if (method === 'clash_api_get_providers_proxies') return {};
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
