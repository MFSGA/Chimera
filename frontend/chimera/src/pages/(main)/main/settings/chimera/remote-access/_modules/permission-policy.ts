import type { Access, Resource } from '@chimera/interface';

export type HeldPermissions = Partial<Record<Resource, Access>>;
export const ANONYMOUS_PERMISSIONS_LIMIT = {
  logs: 'read',
  profile: 'write',
  proxy: 'write',
  settings: 'write',
  system: 'read',
  traffic: 'write',
} as const;

export const ASSIGNABLE_ROLES = ['viewer', 'operator', 'admin'] as const;

export const GRANTABLE_RESOURCES = [
  'logs',
  'profile',
  'proxy',
  'settings',
  'system',
  'traffic',
] as const;

export const ROLE_PERMISSIONS = {
  admin: {
    logs: 'write',
    profile: 'write',
    proxy: 'write',
    settings: 'write',
    system: 'write',
    traffic: 'write',
  },
  anonymous: {},
  operator: {
    logs: 'read',
    profile: 'write',
    proxy: 'write',
    settings: 'write',
    system: 'read',
    traffic: 'write',
  },
  owner: {
    logs: 'write',
    profile: 'write',
    proxy: 'write',
    remote: 'write',
    settings: 'write',
    system: 'write',
    traffic: 'write',
  },
  viewer: {
    logs: 'read',
    profile: 'read',
    proxy: 'read',
    settings: 'read',
    system: 'read',
    traffic: 'read',
  },
} as const;
