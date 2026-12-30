import assert from 'node:assert/strict';
import { expect, test } from 'vitest';
import { parse } from 'yaml';
import { m } from '@/paraglide/messages';
import type { DnsDraft } from '../src/hooks/use-dns-settings';
import { dnsDraftFromYaml, dnsDraftToYaml } from '../src/utils/dns-yaml';
import { SAVED } from './dns-fixture';

test('a YAML edit fills the draft, keys without a field included', () => {
  const next = dnsDraftFromYaml(
    'dns:\n  enable: false\n  cache-algorithm: arc\nhosts:\n  router.lan: 192.168.1.1\n',
    SAVED,
  );

  expect(next).toEqual({
    dns: { ...SAVED.dns, enable: false, extra: { 'cache-algorithm': 'arc' } },
    hosts: { 'router.lan': '192.168.1.1' },
  });
});

test('the draft survives a round trip through YAML', () => {
  const draft: DnsDraft = {
    dns: { ...SAVED.dns, extra: { 'cache-algorithm': 'arc' } },
    hosts: { 'router.lan': '192.168.1.1' },
  };

  expect(dnsDraftFromYaml(dnsDraftToYaml(draft), SAVED)).toEqual(draft);
});

test('a YAML value of the wrong shape is refused', () => {
  expect(() =>
    dnsDraftFromYaml('dns:\n  nameserver: 1.1.1.1\n', SAVED),
  ).toThrow(
    m.settings_clash_dns_yaml_wrong_shape({ key: 'nameserver', shape: 'list' }),
  );
});

test('a YAML document that is not a mapping is refused', () => {
  expect(() => dnsDraftFromYaml('dns: 1\n', SAVED)).toThrow(
    m.settings_clash_dns_yaml_not_mapping({ key: 'dns' }),
  );
});

test('typed DNS values win when an extra key collides during YAML export', () => {
  const draft = {
    dns: {
      nameserver: ['https://1.1.1.1/dns-query'],
      extra: {
        nameserver: ['https://profile.example/dns-query'],
        'custom-setting': true,
      },
    },
    hosts: {},
  } as unknown as DnsDraft;

  const document = parse(dnsDraftToYaml(draft));
  assert.deepEqual(document.dns.nameserver, ['https://1.1.1.1/dns-query']);
  assert.equal(document.dns['custom-setting'], true);
});
