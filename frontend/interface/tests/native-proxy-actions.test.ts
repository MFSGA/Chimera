import assert from 'node:assert/strict';
import { test } from 'vitest';
import type {
  Proxies_Serialize,
  Proxy_Serialize,
} from '../src/ipc/bindings.js';
import { withNativeDelaySample } from '../src/ipc/use-native-proxy-actions.js';

function graph(): Proxies_Serialize {
  const defaults = {
    id: null,
    now: null,
    all: null,
    testUrl: null,
    expectedStatus: null,
    fixed: null,
    hidden: null,
    icon: null,
    emptyFallback: null,
    provider: null,
  };
  const sharedNode = {
    ...defaults,
    name: 'Shared',
    type: 'Vless',
    udp: true,
    history: [{ time: 'old', delay: 12 }],
    extra: {
      GroupA: {
        alive: true,
        history: [{ time: 'older', delay: 17 }],
      },
    },
  } satisfies Proxy_Serialize;
  const otherNode = {
    ...defaults,
    name: 'DIRECT',
    type: 'Direct',
    udp: false,
    history: [],
  } satisfies Proxy_Serialize;
  return {
    global: null,
    groups: [
      { name: 'A', all: ['Shared'], hidden: false },
      { name: 'B', all: ['Shared'], hidden: false },
    ],
    nodes: { Shared: sharedNode, DIRECT: otherNode },
  } as unknown as Proxies_Serialize;
}

test('native latency result updates one indexed node without copying shared group membership', () => {
  const previous = graph();
  const updated = withNativeDelaySample(previous, 'Shared', 48, '')!;
  assert.notStrictEqual(updated, previous);
  assert.notStrictEqual(updated.nodes, previous.nodes);
  assert.notStrictEqual(updated.nodes.Shared, previous.nodes.Shared);
  assert.strictEqual(updated.nodes.DIRECT, previous.nodes.DIRECT);
  assert.strictEqual(updated.groups, previous.groups);
  assert.strictEqual(updated.global, previous.global);
  assert.deepEqual(
    updated.groups.map((group) => group.all[0]),
    ['Shared', 'Shared'],
  );
  assert.deepEqual(
    updated.nodes.Shared.history.map((item) => item.delay),
    [12, 48],
  );
  assert.deepEqual(
    previous.nodes.Shared.history.map((item) => item.delay),
    [12],
  );
  assert.equal(updated.nodes.Shared.extra?.['']?.history.at(-1)?.delay, 48);
  assert.equal(previous.nodes.Shared.extra?.[''], undefined);
});

test('native latency result updates opaque group source and marks zero latency unavailable', () => {
  const previous = graph();
  const delayKey = 'GroupA';
  const updated = withNativeDelaySample(previous, 'Shared', 0, delayKey)!;
  assert.equal(updated.nodes.Shared.extra?.[delayKey]?.alive, false);
  assert.deepEqual(
    updated.nodes.Shared.extra?.[delayKey]?.history.map((item) => item.delay),
    [17, 0],
  );
  assert.equal(
    previous.nodes.Shared.extra?.[delayKey]?.history.length,
    1,
    'the cached previous graph must remain immutable',
  );
  assert.equal(updated.nodes.Shared.history.at(-1)?.delay, 0);
});

test('missing native node or missing snapshot preserves identity', () => {
  const previous = graph();
  assert.strictEqual(
    withNativeDelaySample(previous, 'not-in-snapshot', 42, ''),
    previous,
  );
  assert.equal(withNativeDelaySample(undefined, 'Shared', 42, ''), undefined);
});
