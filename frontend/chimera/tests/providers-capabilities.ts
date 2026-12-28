import type { RpcDescribeResponse } from '@chimera/interface';

const ruleProviderContentCommand: RpcDescribeResponse['commands'][number] = {
  name: 'clash_api_get_rule_provider_content',
  permission: { resource: 'proxy', access: 'read' },
  effect: 'query',
  sensitive: true,
  allowed: true,
};

export const ownerSnapshot: RpcDescribeResponse = {
  protocol: 2,
  server: { kind: 'desktop', version: '0.0.0-test' },
  transport: 'desktop',
  principal: { kind: 'desktop', window: 'main' },
  role: 'owner',
  permissions: { proxy: 'write', profile: 'write' },
  commands: [
    ruleProviderContentCommand,
    { ...ruleProviderContentCommand, name: 'get_proxies', sensitive: false },
    {
      ...ruleProviderContentCommand,
      name: 'clash_api_get_providers_proxies',
      sensitive: false,
    },
    {
      ...ruleProviderContentCommand,
      name: 'clash_api_get_rules',
      sensitive: false,
    },
    {
      ...ruleProviderContentCommand,
      name: 'clash_api_update_providers_rules',
      permission: { resource: 'profile', access: 'write' },
      effect: 'mutation',
      sensitive: false,
    },
  ],
};
