// See docs/testing/contracts/subscription-tasks.md. Only the desktop IPC boundary
// and route links are simulated. Exercise the real mutations and task providers.
import '@/assets/styles/tailwind.css';
import '@/assets/styles/main.css';
import {
  createDefaultRpcTransport,
  createRpcClient,
  RpcProvider,
  useProfile,
} from '@chimera/interface';
import { TooltipProvider } from '@chimera/ui/tooltip';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { useState, type PropsWithChildren } from 'react';
import { expect, test, vi, type TestContext } from 'vitest';
import { render } from 'vitest-browser-react';
import {
  BlockTaskProvider,
  useBlockTaskContext,
} from '@/components/providers/block-task-provider';
import { Route } from '@/pages/(main)/main/providers';
import { ProviderActivity } from '@/pages/(main)/main/providers/_modules/provider-batch';
import { InfoCard as ProxyInfo } from '@/pages/(main)/main/providers/proxies/_modules/info-card';
import { RuleProviderDetail } from '@/pages/(main)/main/providers/rules/$key';
import * as m from '@/paraglide/messages';
import { ownerSnapshot } from './providers-capabilities';

vi.mock('@tanstack/react-router', async (original) => ({
  ...(await original<typeof import('@tanstack/react-router')>()),
  Link: ({ children }: PropsWithChildren) => <div>{children}</div>,
}));
const message = vi.hoisted(() => vi.fn(async () => undefined));
vi.mock('@/utils/notification', () => ({ message }));

function Status({ group }: { group: string }) {
  const task = useBlockTaskContext().getTask('update-' + group + '-provider');
  return <output data-testid="group-task">{task?.status ?? 'idle'}</output>;
}

type Group = 'proxies' | 'rules';
async function mount(
  group: Group,
  onTestFinished: TestContext['onTestFinished'],
) {
  message.mockClear();
  let current = 'active';
  const failures = new Set(['West']);
  const slow = Promise.withResolvers<null>();
  const updated: string[] = [];
  const unexpected: string[] = [];
  const method =
    group === 'proxies'
      ? 'update_proxy_provider'
      : 'clash_api_update_providers_rules';
  const providers = Object.fromEntries(
    ['East', 'West', 'Slow'].map((name) => [
      name,
      {
        name,
        vehicleType: 'HTTP',
        updatedAt: null,
        type: 'HTTP',
        proxyCount: 4,
        ruleCount: 5,
        subscriptionInfo: null,
        behavior: null,
        format: null,
      },
    ]),
  );
  const client = new QueryClient({
    defaultOptions: {
      queries: { retry: false },
      mutations: { retry: false },
    },
  });
  const transport = createDefaultRpcTransport({
    bridge: 'tauri',
    platform: { surface: 'desktop' },
  });
  const rpc = createRpcClient(transport);
  onTestFinished(() => {
    slow.resolve(null);
    transport.events.dispose();
    client.clear();
    clearMocks();
    vi.restoreAllMocks();
    expect(unexpected).toEqual([]);
    expect(message).not.toHaveBeenCalled();
  });

  mockIPC(async (command, args) => {
    const params = args as Record<string, unknown>;
    if (command === 'call_rpc' && params.method === 'rpc_describe') {
      return ownerSnapshot;
    }
    if (command === 'get_profiles') return { current, items: [], valid: [] };
    if (
      command === 'call_rpc' &&
      params.method === 'clash_api_get_providers_proxies'
    ) {
      return providers;
    }
    if (
      command === 'call_rpc' &&
      params.method === 'clash_api_get_providers_rules'
    ) {
      return { providers };
    }
    if (command === 'call_rpc' && params.method === 'clash_api_get_rules') {
      return { rules: [] };
    }
    if (
      command === 'call_rpc' &&
      params.method === 'clash_api_get_rule_provider_content'
    ) {
      return {
        status: 'ready',
        source: 'file',
        behavior: 'classical',
        format: 'yaml',
        offset: 0,
        limit: 200,
        totalRules: 0,
        matchedRules: 0,
        entries: [],
      };
    }
    if (command === method) {
      const name = String(params.name);
      updated.push(name);
      if (failures.has(name)) {
        throw 'HTTP 503 at https://example.invalid/private';
      }
      if (name === 'Slow') return slow.promise;
      return null;
    }
    unexpected.push(command + ':' + String(params.method));
    throw new Error('unexpected IPC');
  });
  const Page = Route.options.component!;
  const router = createRouter({
    routeTree: createRootRoute({
      component: () => (
        <TooltipProvider>
          <RuleProviderDetail data={providers.West} provider="West" />
        </TooltipProvider>
      ),
    }),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  });
  function Pages() {
    const { query } = useProfile();
    const [detail, setDetail] = useState(false);
    return (
      <>
        <button
          onClick={() => {
            current = 'other';
            void query.refetch();
          }}
        >
          Profile {query.data?.current}
        </button>
        <button onClick={() => setDetail(!detail)}>
          {detail ? 'Back' : 'Open West'}
        </button>
        {!detail ? (
          <Page />
        ) : group === 'proxies' ? (
          <ProxyInfo data={providers.West} />
        ) : (
          <RouterProvider router={router} />
        )}
      </>
    );
  }
  const view = await render(
    <QueryClientProvider client={client}>
      <RpcProvider rpc={rpc}>
        <BlockTaskProvider>
          <ProviderActivity>
            <Pages />
          </ProviderActivity>
          <Status group={group} />
        </BlockTaskProvider>
      </RpcProvider>
    </QueryClientProvider>,
  );
  onTestFinished(() => view.unmount());
  const title =
    group === 'proxies'
      ? m.providers_proxies_title()
      : m.providers_rules_title();
  const all = view.getByRole('button', {
    name: m.providers_update_provider() + ' ' + title,
    exact: true,
  });
  await expect.element(all).toHaveTextContent(m.providers_update_provider());
  const status = view.getByTestId('group-task');
  await expect
    .element(view.getByRole('button', { name: 'Profile active' }))
    .toBeVisible();
  await expect
    .poll(() => view.getByText('West', { exact: true }).elements().length)
    .toBe(2);
  const retry = (name: string) =>
    view.getByRole('button', {
      name: m.activity_retry() + ' ' + name,
      exact: true,
    });
  return { all, view, status, retry, slow, failures, updated };
}

for (const group of ['proxies', 'rules'] as const) {
  test(
    group + ' waits for the slow sibling and retries only the failed provider',
    async ({ onTestFinished }) => {
      const { all, view, status, retry, slow, failures, updated } = await mount(
        group,
        onTestFinished,
      );
      await all.click();
      await expect
        .poll(() => updated.slice())
        .toEqual(['East', 'West', 'Slow']);
      await expect
        .element(view.getByText(m.activity_failed(), { exact: true }))
        .toBeVisible();
      await expect
        .element(view.getByText(m.activity_failed() + ' 1'))
        .toBeVisible();
      await expect
        .element(view.getByText('HTTP 503', { exact: true }))
        .toBeVisible();
      await expect
        .element(view.getByText(/example\.invalid/))
        .not.toBeInTheDocument();
      await expect.element(status).toHaveTextContent('pending');
      await expect.element(all).toBeDisabled();
      await expect
        .element(view.getByText(m.activity_partial()))
        .not.toBeInTheDocument();
      slow.resolve(null);
      await expect.element(status).toHaveTextContent('error');
      await expect
        .element(view.getByText(m.activity_completed({ done: 2, total: 3 })))
        .toBeVisible();
      await expect.element(view.getByText(m.activity_partial())).toBeVisible();
      failures.clear();
      await retry('West').click();
      await expect.element(status).toHaveTextContent('success');
      await expect
        .element(view.getByText(m.activity_completed({ done: 3, total: 3 })))
        .toBeVisible();
      await expect
        .element(view.getByText(m.activity_partial()))
        .not.toBeInTheDocument();
      await expect.element(retry('West')).not.toBeInTheDocument();
      expect(updated).toEqual(['East', 'West', 'Slow', 'West']);
    },
  );

  test(
    group + ' reconciles a failed batch member after a detail page refresh',
    async ({ onTestFinished }) => {
      const { all, view, status, retry, slow, failures, updated } = await mount(
        group,
        onTestFinished,
      );
      slow.resolve(null);
      await all.click();
      await expect.element(retry('West')).toBeEnabled();
      failures.clear();
      await view.getByRole('button', { name: 'Open West' }).click();
      const refresh = view.getByRole('button', {
        name: m.providers_update_provider(),
      });
      await refresh.click();
      await expect
        .poll(() => updated.slice())
        .toEqual(['East', 'West', 'Slow', 'West']);
      await expect.element(refresh).toBeEnabled();
      await view.getByRole('button', { name: 'Back' }).click();
      await expect.element(all).toBeVisible();
      await expect.element(status).toHaveTextContent('success');
      await expect.element(retry('West')).not.toBeInTheDocument();
      await expect
        .element(view.getByText(m.activity_completed({ done: 3, total: 3 })))
        .toBeVisible();
    },
  );
}

test('multiple failures survive another refusal and resolve separately', async ({
  onTestFinished,
}) => {
  const { all, view, status, retry, slow, failures, updated } = await mount(
    'rules',
    onTestFinished,
  );
  failures.add('East');
  failures.add('Slow');
  slow.resolve(null);
  await all.click();
  await expect.element(retry('West')).toBeEnabled();
  await retry('West').click();
  await expect.poll(() => updated.length).toBe(4);
  await expect.element(retry('West')).toBeEnabled();
  await expect.element(status).toHaveTextContent('error');
  await expect
    .element(view.getByText(m.activity_failed() + ' 3'))
    .toBeVisible();
  failures.clear();
  for (const name of ['West', 'East']) {
    await retry(name).click();
    await expect.element(retry(name)).not.toBeInTheDocument();
    await expect.element(retry('Slow')).toBeEnabled();
    await expect.element(status).toHaveTextContent('error');
    await expect.element(view.getByText(m.activity_partial())).toBeVisible();
  }
  await retry('Slow').click();
  await expect.element(status).toHaveTextContent('success');
  await expect
    .element(view.getByText(m.activity_completed({ done: 3, total: 3 })))
    .toBeVisible();
  expect(updated).toEqual([
    'East',
    'West',
    'Slow',
    'West',
    'West',
    'East',
    'Slow',
  ]);
});

test('switching profiles while a provider is running drops the old list results', async ({
  onTestFinished,
}) => {
  const { all, view, status, retry, slow, failures, updated } = await mount(
    'proxies',
    onTestFinished,
  );
  await all.click();
  await expect.element(retry('West')).toBeDisabled();
  await view.getByRole('button', { name: 'Profile active' }).click();
  await expect
    .element(view.getByRole('button', { name: 'Profile other' }))
    .toBeVisible();
  await expect.element(retry('West')).not.toBeInTheDocument();
  slow.resolve(null);
  await expect.element(status).toHaveTextContent('error');
  await expect.element(all).toBeEnabled();
  await expect
    .element(view.getByText(m.activity_partial()))
    .not.toBeInTheDocument();
  await expect.element(retry('West')).not.toBeInTheDocument();
  failures.clear();
  await all.click();
  await expect
    .element(view.getByText(m.activity_completed({ done: 3, total: 3 })))
    .toBeVisible();
  expect(updated).toEqual(['East', 'West', 'Slow', 'East', 'West', 'Slow']);
});
