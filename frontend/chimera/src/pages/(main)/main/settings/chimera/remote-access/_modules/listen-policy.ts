import type {
  HttpAccessConfig,
  HttpListen,
  LocalNetwork,
} from '@chimera/interface';

/** Whether a network in CIDR notation lies in a private range (RFC 1918). */
function isPrivateNetwork(network: string) {
  const [first, second] = network.split(/[./]/).map(Number);

  return (
    first === 10 ||
    (first === 172 && second >= 16 && second <= 31) ||
    (first === 192 && second === 168)
  );
}

/**
 * The networks a newly chosen LAN scope allows: the private ones this computer is attached to, or
 * every one when none is private.
 */
export function defaultLanAllow(networks: LocalNetwork[]) {
  const all = networks.map(({ network }) => network);
  const local = all.filter(isPrivateNetwork);

  return local.length > 0 ? local : all;
}

/** Network exposure always requires TLS and authentication, exactly as the reference UI. */
export function listenPatch(
  next: HttpListen,
  lanAllow: string[],
  networks: LocalNetwork[],
): HttpAccessConfig {
  if (next === 'local') return { listen: next };
  const allowed =
    next === 'lan' && lanAllow.length === 0
      ? defaultLanAllow(networks)
      : lanAllow;
  if (next === 'lan' && allowed.length === 0) {
    throw new Error('No LAN network to allow');
  }
  return {
    listen: next,
    tls: 'self_signed',
    auth: 'required',
    ...(next === 'lan' ? { lan_allow: allowed } : {}),
  };
}
