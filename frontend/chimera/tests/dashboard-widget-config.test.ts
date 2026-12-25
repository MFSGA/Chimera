import assert from 'node:assert/strict';
import { test } from 'vitest';
import {
  DEFAULT_WIDGET_CONFIGS,
  EMPTY_WIDGET_CONFIG_STORAGE,
  getWidgetConfig,
  normalizeWidgetConfigStorage,
  WidgetId,
  withWidgetConfig,
} from '../src/components/widgets/widget-config.ts';

test('normalizes persisted widget settings and rejects invalid values', () => {
  const normalized = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      'traffic-down-0': {
        type: WidgetId.TrafficDown,
        showChart: false,
        showTotal: false,
        unit: 'bits',
        ignored: 'value',
      },
      'traffic-up-0': {
        type: WidgetId.TrafficUp,
        showChart: true,
        showTotal: true,
        unit: 'bits',
      },
      'connections-0': {
        type: WidgetId.Connections,
        showChart: true,
        samples: 100,
      },
      'memory-0': {
        type: WidgetId.Memory,
        showChart: false,
        samples: 1.5,
      },
      'proxy-shortcuts-0': {
        type: WidgetId.ProxyShortcuts,
        layout: 'unknown',
        buttons: 'system',
        order: 'tun-first',
      },
      'core-shortcuts-0': {
        type: WidgetId.CoreShortcuts,
        showVersion: false,
      },
      'unknown-0': { type: 'unknown-widget' },
    },
  });

  assert.deepEqual(normalized.byInstance['traffic-down-0'], {
    type: WidgetId.TrafficDown,
    showChart: false,
    showTotal: false,
    unit: 'bits',
  });
  assert.deepEqual(normalized.byInstance['traffic-up-0'], {
    ...DEFAULT_WIDGET_CONFIGS[WidgetId.TrafficUp],
    unit: 'bits',
  });
  assert.equal(
    normalized.byInstance['connections-0']?.type,
    WidgetId.Connections,
  );
  assert.equal(
    normalized.byInstance['connections-0']?.type === WidgetId.Connections &&
      normalized.byInstance['connections-0'].samples,
    32,
  );
  assert.equal(
    normalized.byInstance['memory-0']?.type === WidgetId.Memory &&
      normalized.byInstance['memory-0'].samples,
    32,
  );
  assert.deepEqual(normalized.byInstance['proxy-shortcuts-0'], {
    type: WidgetId.ProxyShortcuts,
    layout: 'flex',
    buttons: ['system'],
    order: 'tun-first',
  });
  assert.deepEqual(normalized.byInstance['core-shortcuts-0'], {
    type: WidgetId.CoreShortcuts,
    showVersion: false,
    showChannel: true,
  });
  assert.equal('unknown-0' in normalized.byInstance, false);
});

test('patching a single Widget preserves newer settings from other instances', () => {
  const initial = withWidgetConfig(EMPTY_WIDGET_CONFIG_STORAGE, 'down', {
    ...DEFAULT_WIDGET_CONFIGS[WidgetId.TrafficDown],
    unit: 'bits',
  });
  const concurrentlySaved = withWidgetConfig(initial, 'memory', {
    ...DEFAULT_WIDGET_CONFIGS[WidgetId.Memory],
    samples: 12,
  });
  // Simulate retry after a stale whole-map write was rejected by the KV
  // revision guard: apply only the intended instance to the new snapshot.
  const retried = withWidgetConfig(concurrentlySaved, 'down', {
    ...DEFAULT_WIDGET_CONFIGS[WidgetId.TrafficDown],
    showChart: false,
  });
  assert.equal(
    getWidgetConfig(retried, 'down', WidgetId.TrafficDown).showChart,
    false,
  );
  assert.equal(getWidgetConfig(retried, 'memory', WidgetId.Memory).samples, 12);
  assert.equal(
    getWidgetConfig(initial, 'down', WidgetId.TrafficDown).unit,
    'bits',
  );
});

test('rapid edits on different instances use latest shared draft without replacing siblings', () => {
  const changedA = withWidgetConfig(EMPTY_WIDGET_CONFIG_STORAGE, 'instance-a', {
    ...DEFAULT_WIDGET_CONFIGS[WidgetId.TrafficUp],
    showTotal: false,
  });
  const changedB = withWidgetConfig(changedA, 'instance-b', {
    ...DEFAULT_WIDGET_CONFIGS[WidgetId.NetworkInfo],
    hideAddresses: true,
  });
  assert.deepEqual(Object.keys(changedB.byInstance).sort(), [
    'instance-a',
    'instance-b',
  ]);
  assert.equal(
    getWidgetConfig(changedB, 'instance-a', WidgetId.TrafficUp).showTotal,
    false,
  );
  assert.equal(
    getWidgetConfig(changedB, 'instance-b', WidgetId.NetworkInfo).hideAddresses,
    true,
  );
  assert.deepEqual(EMPTY_WIDGET_CONFIG_STORAGE.byInstance, {});
});

test('Proxy Shortcuts migrates legacy buttons and validates multiselect arrays', () => {
  const persisted = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      legacyBoth: { type: WidgetId.ProxyShortcuts, buttons: 'both' },
      legacySystem: { type: WidgetId.ProxyShortcuts, buttons: 'system' },
      legacyTun: { type: WidgetId.ProxyShortcuts, buttons: 'tun' },
      transparentOnly: {
        type: WidgetId.ProxyShortcuts,
        buttons: 'transparent',
      },
      custom: {
        type: WidgetId.ProxyShortcuts,
        buttons: ['transparent', 'system', 'transparent'],
      },
      invalid: {
        type: WidgetId.ProxyShortcuts,
        buttons: ['system', 'invalid'],
      },
      empty: { type: WidgetId.ProxyShortcuts, buttons: [] },
    },
  });
  const buttonsFor = (id: string) =>
    getWidgetConfig(persisted, id, WidgetId.ProxyShortcuts).buttons;
  assert.deepEqual(buttonsFor('legacyBoth'), ['system', 'tun', 'transparent']);
  assert.deepEqual(buttonsFor('legacySystem'), ['system']);
  assert.deepEqual(buttonsFor('legacyTun'), ['tun']);
  assert.deepEqual(buttonsFor('transparentOnly'), ['transparent']);
  assert.deepEqual(buttonsFor('custom'), ['transparent', 'system']);
  assert.deepEqual(
    buttonsFor('invalid'),
    DEFAULT_WIDGET_CONFIGS[WidgetId.ProxyShortcuts].buttons,
  );
  assert.deepEqual(
    buttonsFor('empty'),
    DEFAULT_WIDGET_CONFIGS[WidgetId.ProxyShortcuts].buttons,
  );
});

test('Core Shortcuts retains the channel toggle and rejects invalid saved values', () => {
  const stored = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      hidden: {
        type: WidgetId.CoreShortcuts,
        showVersion: true,
        showChannel: false,
      },
      invalid: {
        type: WidgetId.CoreShortcuts,
        showVersion: 'false',
        showChannel: 'yes',
      },
    },
  });
  assert.deepEqual(getWidgetConfig(stored, 'hidden', WidgetId.CoreShortcuts), {
    type: WidgetId.CoreShortcuts,
    showVersion: true,
    showChannel: false,
  });
  assert.deepEqual(
    getWidgetConfig(stored, 'invalid', WidgetId.CoreShortcuts),
    DEFAULT_WIDGET_CONFIGS[WidgetId.CoreShortcuts],
  );
});

test('traffic report widgets persist range, profile filters, directions, and rankings', () => {
  const stored = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      recent: {
        type: WidgetId.RecentTraffic,
        range: 'last7_days',
        profileUid: 'profile-1',
        showDirections: false,
      },
      origin: {
        type: WidgetId.OriginTraffic,
        range: 'all',
        profileUid: null,
        topN: 50,
        showDirections: false,
        hideNames: true,
      },
      invalid: {
        type: WidgetId.TargetTraffic,
        range: 'tomorrow',
        profileUid: '',
        topN: 1.5,
        showDirections: 'no',
        hideNames: 'no',
      },
      minimum: { type: WidgetId.ExitTraffic, topN: 0 },
    },
  });
  assert.deepEqual(getWidgetConfig(stored, 'recent', WidgetId.RecentTraffic), {
    type: WidgetId.RecentTraffic,
    range: 'last7_days',
    profileUid: 'profile-1',
    showDirections: false,
  });
  assert.deepEqual(getWidgetConfig(stored, 'origin', WidgetId.OriginTraffic), {
    type: WidgetId.OriginTraffic,
    range: 'all',
    profileUid: null,
    showDirections: false,
    topN: 20,
    hideNames: true,
  });
  assert.deepEqual(
    getWidgetConfig(stored, 'invalid', WidgetId.TargetTraffic),
    DEFAULT_WIDGET_CONFIGS[WidgetId.TargetTraffic],
  );
  assert.deepEqual(getWidgetConfig(stored, 'minimum', WidgetId.ExitTraffic), {
    ...DEFAULT_WIDGET_CONFIGS[WidgetId.ExitTraffic],
    topN: 1,
  });
});

test('Active Connections retains its ref sorting controls and bounds visible rows', () => {
  const storage = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      selected: {
        type: WidgetId.ActiveConnections,
        sort: 'upload',
        topN: 200,
        showProcess: false,
        hideTargets: true,
      },
      invalid: {
        type: WidgetId.ActiveConnections,
        sort: 'unknown',
        topN: 2.5,
        showProcess: 'no',
        hideTargets: null,
      },
      minimum: {
        type: WidgetId.ActiveConnections,
        sort: 'total',
        topN: 0,
      },
    },
  });
  assert.deepEqual(
    getWidgetConfig(storage, 'selected', WidgetId.ActiveConnections),
    {
      type: WidgetId.ActiveConnections,
      sort: 'upload',
      topN: 20,
      showProcess: false,
      hideTargets: true,
    },
  );
  assert.deepEqual(
    getWidgetConfig(storage, 'invalid', WidgetId.ActiveConnections),
    DEFAULT_WIDGET_CONFIGS[WidgetId.ActiveConnections],
  );
  assert.deepEqual(
    getWidgetConfig(storage, 'minimum', WidgetId.ActiveConnections),
    {
      ...DEFAULT_WIDGET_CONFIGS[WidgetId.ActiveConnections],
      sort: 'total',
      topN: 1,
    },
  );
});

test('Network Info address visibility persists and rejects non-booleans', () => {
  const saved = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      hidden: { type: WidgetId.NetworkInfo, hideAddresses: true },
      invalid: { type: WidgetId.NetworkInfo, hideAddresses: 'yes' },
    },
  });
  assert.deepEqual(getWidgetConfig(saved, 'hidden', WidgetId.NetworkInfo), {
    type: WidgetId.NetworkInfo,
    hideAddresses: true,
  });
  assert.deepEqual(
    getWidgetConfig(saved, 'invalid', WidgetId.NetworkInfo),
    DEFAULT_WIDGET_CONFIGS[WidgetId.NetworkInfo],
  );
});

test('Provider Updates keeps pinned resources and constrains invalid saved options', () => {
  const saved = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      selected: {
        type: WidgetId.ProviderUpdates,
        kinds: 'rule',
        maxItems: 50,
        resources: [
          { kind: 'proxy', name: 'Alpha' },
          { kind: 'proxy', name: 'Alpha' },
          { kind: 'rule', name: 'Rule One' },
          { kind: 'random', name: 'invalid' },
          { kind: 'proxy', name: '' },
        ],
      },
      broken: {
        type: WidgetId.ProviderUpdates,
        kinds: 'untrusted',
        maxItems: 0,
        resources: 'broken',
      },
      low: {
        type: WidgetId.ProviderUpdates,
        maxItems: 1.5,
      },
    },
  });
  assert.deepEqual(
    getWidgetConfig(saved, 'selected', WidgetId.ProviderUpdates),
    {
      type: WidgetId.ProviderUpdates,
      kinds: 'rule',
      maxItems: 20,
      resources: [
        { kind: 'proxy', name: 'Alpha' },
        { kind: 'rule', name: 'Rule One' },
      ],
    },
  );
  assert.deepEqual(getWidgetConfig(saved, 'broken', WidgetId.ProviderUpdates), {
    type: WidgetId.ProviderUpdates,
    kinds: 'both',
    maxItems: 1,
    resources: [],
  });
  assert.deepEqual(
    getWidgetConfig(saved, 'low', WidgetId.ProviderUpdates),
    DEFAULT_WIDGET_CONFIGS[WidgetId.ProviderUpdates],
  );
});

test('normalizes Subscription Quota controls without accepting invalid thresholds', () => {
  const storage = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      custom: {
        type: WidgetId.SubscriptionQuota,
        target: { kind: 'fixed', profileUid: 'remote-a' },
        showExpiry: false,
        showProgress: false,
        waveStyle: 'outline',
        animateWave: false,
        expiryWarningDays: 500,
        quotaWarningPercent: 0,
      },
      malformed: {
        type: WidgetId.SubscriptionQuota,
        target: { kind: 'fixed', profileUid: '' },
        waveStyle: 'invalid',
        expiryWarningDays: 2.5,
        quotaWarningPercent: NaN,
      },
    },
  });
  assert.deepEqual(
    getWidgetConfig(storage, 'custom', WidgetId.SubscriptionQuota),
    {
      type: WidgetId.SubscriptionQuota,
      target: { kind: 'fixed', profileUid: 'remote-a' },
      showExpiry: false,
      showProgress: false,
      waveStyle: 'outline',
      animateWave: false,
      expiryWarningDays: 365,
      quotaWarningPercent: 1,
    },
  );
  assert.deepEqual(
    getWidgetConfig(storage, 'malformed', WidgetId.SubscriptionQuota),
    DEFAULT_WIDGET_CONFIGS[WidgetId.SubscriptionQuota],
  );
});

test('preserves only valid Subscription Schedule targets and history settings', () => {
  const stored = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      fixed: {
        type: WidgetId.SubscriptionSchedule,
        target: { kind: 'fixed', profileUid: 'remote-a' },
        showRecentRuns: false,
      },
      empty: {
        type: WidgetId.SubscriptionSchedule,
        target: { kind: 'fixed', profileUid: '' },
      },
      malformed: {
        type: WidgetId.SubscriptionSchedule,
        target: { kind: 'unknown', profileUid: 'remote-a' },
      },
      follow: {
        type: WidgetId.SubscriptionSchedule,
        target: { kind: 'current', profileUid: 'ignored' },
      },
    },
  });
  assert.deepEqual(
    getWidgetConfig(stored, 'fixed', WidgetId.SubscriptionSchedule),
    {
      type: WidgetId.SubscriptionSchedule,
      target: { kind: 'fixed', profileUid: 'remote-a' },
      showRecentRuns: false,
    },
  );
  for (const id of ['empty', 'malformed']) {
    assert.deepEqual(
      getWidgetConfig(stored, id, WidgetId.SubscriptionSchedule).target,
      { kind: 'current' },
    );
  }
  assert.deepEqual(
    getWidgetConfig(stored, 'follow', WidgetId.SubscriptionSchedule).target,
    { kind: 'current' },
  );
});

test('normalizes Proxy Mode layout without changing Proxy Shortcuts semantics', () => {
  const stored = normalizeWidgetConfigStorage({
    version: 1,
    byInstance: {
      'proxy-mode-0': { type: WidgetId.ProxyMode, layout: 'focus' },
      'proxy-mode-1': { type: WidgetId.ProxyMode, layout: 'equal' },
      'proxy-shortcuts-0': {
        type: WidgetId.ProxyShortcuts,
        layout: 'equal',
        buttons: 'both',
        order: 'system-first',
      },
    },
  });

  assert.equal(
    getWidgetConfig(stored, 'proxy-mode-0', WidgetId.ProxyMode).layout,
    'focus',
  );
  assert.equal(
    getWidgetConfig(stored, 'proxy-mode-1', WidgetId.ProxyMode).layout,
    'flex',
  );
  assert.equal(
    getWidgetConfig(stored, 'proxy-shortcuts-0', WidgetId.ProxyShortcuts)
      .layout,
    'equal',
  );
});

test('rejects unknown versions and defaults malformed storage and mismatches', () => {
  for (const version of [2, '2']) {
    assert.throws(
      () => normalizeWidgetConfigStorage({ version, byInstance: {} }),
      new RegExp(`Unsupported dashboard widget config version: ${version}`),
    );
  }
  assert.equal(
    getWidgetConfig(
      { version: 1, byInstance: {} },
      'traffic-down-0',
      WidgetId.TrafficDown,
    ),
    DEFAULT_WIDGET_CONFIGS[WidgetId.TrafficDown],
  );
  assert.equal(
    getWidgetConfig(
      {
        version: 1,
        byInstance: {
          'traffic-down-0': DEFAULT_WIDGET_CONFIGS[WidgetId.TrafficUp],
        },
      },
      'traffic-down-0',
      WidgetId.TrafficDown,
    ),
    DEFAULT_WIDGET_CONFIGS[WidgetId.TrafficDown],
  );
});

test('keeps prototype-like instance IDs as ordinary own entries', () => {
  const raw = JSON.parse(
    '{"version":1,"byInstance":{"__proto__":{"type":"traffic-down","unit":"bits"}}}',
  );
  const normalized = normalizeWidgetConfigStorage(raw);

  assert.equal(Object.getPrototypeOf(normalized.byInstance), Object.prototype);
  assert.equal(Object.hasOwn(normalized.byInstance, '__proto__'), true);
  assert.deepEqual(normalized.byInstance['__proto__'], {
    ...DEFAULT_WIDGET_CONFIGS[WidgetId.TrafficDown],
    unit: 'bits',
  });
});
