/**
 * Render a caller-specific discovery snapshot in Chromium. Sensitive content
 * must stay unmounted when a permission or command is missing. A desktop-only
 * action must also stay unavailable to an HTTP caller, even with a bad grant.
 */
import type { PropsWithChildren } from 'react';
import { expect, test, vi } from 'vitest';
import { render } from 'vitest-browser-react';
import {
  CapabilitiesProvider,
  RequireCapability,
  useCapabilities,
  type HeldPermissions,
  type RpcDescribeSnapshot,
} from '@/components/auth/capabilities';

function withPermissions(
  permissions: HeldPermissions,
  {
    principal = { kind: 'session', id: 'test' },
    transport = 'http',
    commands = [],
  }: Partial<RpcDescribeSnapshot> = {},
) {
  const snapshot: RpcDescribeSnapshot = {
    protocol: 2,
    server: { kind: 'desktop', version: '0.0.0-test' },
    transport,
    principal,
    role: null,
    permissions,
    commands,
  };
  return function PermittedCaller({ children }: PropsWithChildren) {
    return (
      <CapabilitiesProvider snapshot={snapshot}>
        {children}
      </CapabilitiesProvider>
    );
  };
}

function Tiers() {
  const capabilities = useCapabilities();

  return (
    <output>
      {(
        [
          'proxy:read',
          'proxy:write',
          'logs:read',
          'settings:write',
          'system:read',
        ] as const
      )
        .map(
          (permission) =>
            `${permission}:${capabilities.hasPermission(permission)}:${capabilities.isReadOnly(permission)}`,
        )
        .join(' ')}
    </output>
  );
}

test('write includes read on its resource and grants nothing on another', async () => {
  const view = await render(<Tiers />, {
    wrapper: withPermissions({ proxy: 'write' }),
  });

  await expect
    .element(view.getByRole('status'))
    .toHaveTextContent(
      'proxy:read:true:false proxy:write:true:false logs:read:false:true settings:write:false:true system:read:false:true',
    );
});
test('a view of secrets is not mounted without its domain read', async () => {
  const mounted = vi.fn();
  function SecretView() {
    mounted();
    return <p>secret</p>;
  }
  const ui = (
    <RequireCapability permission="profile:read" fallback={<p>restricted</p>}>
      <SecretView />
    </RequireCapability>
  );
  const denied = await render(ui, {
    wrapper: withPermissions({ proxy: 'write', logs: 'read' }),
  });
  await expect.element(denied.getByText('restricted')).toBeVisible();
  expect(mounted).not.toHaveBeenCalled();
  await denied.unmount();

  const allowed = await render(ui, {
    wrapper: withPermissions({ profile: 'read' }),
  });
  await expect.element(allowed.getByText('secret')).toBeVisible();
});

test('remote administration requires desktop identity, desktop transport and an allowed command', async () => {
  const command = {
    name: 'set_remote_access',
    effect: 'mutation',
    permission: { resource: 'remote', access: 'write' },
    allowed: true,
    sensitive: true,
  } as const;
  const desktop = { kind: 'desktop', window: 'main' } as const;
  const ui = (
    <RequireCapability command={command.name} fallback={<p>restricted</p>}>
      <button type="button">manage remote access</button>
    </RequireCapability>
  );
  const denied: Partial<RpcDescribeSnapshot>[] = [
    { principal: desktop, transport: 'http', commands: [command] },
    { transport: 'desktop', commands: [command] },
    {
      principal: desktop,
      transport: 'desktop',
      commands: [{ ...command, allowed: false }],
    },
    { principal: desktop, transport: 'desktop', commands: [] },
  ];
  for (const snapshot of denied) {
    const view = await render(ui, {
      wrapper: withPermissions({ remote: 'write' }, snapshot),
    });
    await expect.element(view.getByText('restricted')).toBeVisible();
    expect(view.getByRole('button').query()).toBeNull();
    await view.unmount();
  }
  const view = await render(ui, {
    wrapper: withPermissions(
      { remote: 'write' },
      { principal: desktop, transport: 'desktop', commands: [command] },
    ),
  });
  await expect
    .element(view.getByRole('button', { name: 'manage remote access' }))
    .toBeEnabled();
});
