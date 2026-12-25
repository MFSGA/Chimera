import assert from 'node:assert/strict';
import { test } from 'vitest';
import {
  defaultLanAllow,
  listenPatch,
} from '../src/pages/(main)/main/settings/chimera/remote-access/_modules/listen-policy';
import {
  ANONYMOUS_PERMISSIONS_LIMIT,
  ASSIGNABLE_ROLES,
  GRANTABLE_RESOURCES,
  ROLE_PERMISSIONS,
} from '../src/pages/(main)/main/settings/chimera/remote-access/_modules/permission-policy';

const privateNetwork = {
  interface: 'en0',
  address: '192.168.1.5',
  network: '192.168.1.0/24',
};
const sharedNetwork = {
  interface: 'vpn',
  address: '100.100.1.2',
  network: '100.64.0.0/10',
};

test('LAN defaults prefer private networks, with the ref fallback', () => {
  assert.deepEqual(defaultLanAllow([sharedNetwork, privateNetwork]), [
    privateNetwork.network,
  ]);
  assert.deepEqual(defaultLanAllow([sharedNetwork]), [sharedNetwork.network]);
});

test('LAN and any exposure force authenticated HTTPS in the same update', () => {
  assert.deepEqual(listenPatch('local', [], []), { listen: 'local' });
  assert.deepEqual(listenPatch('any', [], []), {
    listen: 'any',
    tls: 'self_signed',
    auth: 'required',
  });
  assert.deepEqual(listenPatch('lan', [], [privateNetwork]), {
    listen: 'lan',
    tls: 'self_signed',
    auth: 'required',
    lan_allow: [privateNetwork.network],
  });
});

test('existing allowlist is retained and empty discovery does not submit LAN', () => {
  assert.deepEqual(
    listenPatch('lan', [sharedNetwork.network], [privateNetwork]).lan_allow,
    [sharedNetwork.network],
  );
  assert.throws(() => listenPatch('lan', [], []));
});

test('remote administration and owner role cannot be granted by the UI', () => {
  assert.deepEqual(ASSIGNABLE_ROLES, ['viewer', 'operator', 'admin']);
  assert.ok(
    !GRANTABLE_RESOURCES.some((r: string) => r === 'remote' || r === 'meta'),
  );
  for (const role of ASSIGNABLE_ROLES) {
    assert.ok(!('remote' in ROLE_PERMISSIONS[role]));
  }
  assert.deepEqual(ANONYMOUS_PERMISSIONS_LIMIT, ROLE_PERMISSIONS.operator);
});
