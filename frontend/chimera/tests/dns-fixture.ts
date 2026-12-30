import type { DnsDraft } from '../src/hooks/use-dns-settings';

export const SAVED: DnsDraft = {
  dns: {
    enable: true,
    listen: null,
    ipv6: false,
    'enhanced-mode': 'fake-ip',
    'fake-ip-range': '198.18.0.1/16',
    'fake-ip-range6': null,
    'fake-ip-filter-mode': 'blacklist',
    'fake-ip-filter': ['+.lan'],
    'use-hosts': false,
    'use-system-hosts': false,
    'respect-rules': false,
    'prefer-h3': false,
    'default-nameserver': ['tls://223.5.5.5'],
    nameserver: ['https://doh.pub/dns-query'],
    fallback: [],
    'proxy-server-nameserver': [],
    'direct-nameserver': [],
    'direct-nameserver-follow-policy': false,
    'nameserver-policy': {},
    'fallback-filter': {
      geoip: true,
      'geoip-code': 'CN',
      ipcidr: [],
      domain: [],
      geosite: [],
    },
    extra: {},
  },
  hosts: {},
};
