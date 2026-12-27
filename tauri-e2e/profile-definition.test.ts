import assert from 'node:assert/strict';
import test from 'node:test';
import type {
  MutationOutcome,
  ProfileItem_Serialize,
} from '../frontend/interface/src/ipc/bindings.js';
import { remoteProfileDefinitionOf } from '../frontend/interface/src/ipc/profile-definition.ts';
import {
  appliedValue,
  checkedProfileReceipt,
  waitForSingleScopedRevision,
} from './specs/profile-fixtures.ts';

// Exercise reads only. These observations model an older chain on the same
// selected profile and do not stand in for a real runtime or rejected save.
test('the editor baseline needs one matching applied transform and the same diagnostic revision', async (t) => {
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'browser');
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'browser', previous);
    else Reflect.deleteProperty(globalThis, 'browser');
  });
  const steps = [
    { scoped: ['other', 'script'] },
    { scoped: ['script'], applied: false },
    { scoped: ['script'], host: 'unrelated' },
    { scoped: ['script'], root: 'unrelated' },
    { scoped: ['script'], kind: 'composition_root' },
    { scoped: ['script'], pending: true },
    { scoped: ['script'], diagnostic: 50 },
    { scoped: ['script'], failure: {} },
    { scoped: ['script'] },
    { scoped: ['script'] },
    { scoped: ['script'], revision: 52, failure: {} },
    { scoped: ['script'], revision: 52 },
  ];
  let index = -1;
  const driver = {
    async waitUntil(
      read: () => Promise<unknown>,
      options: { timeout: number },
    ) {
      assert.equal(options.timeout, 30_000);
      while (++index < steps.length) {
        const result = await read();
        if (result) return result;
      }
      throw new Error('fixture deadline');
    },
    async execute(_script: unknown, command: string) {
      const step = steps[index];
      if (command === 'get_runtime_transform_diagnostics') {
        return {
          revision: step.diagnostic ?? step.revision ?? 51,
          failure: step.failure ?? null,
        };
      }
      assert.equal(command, 'inspect_applied_runtime');
      return {
        applied: step.applied ?? true,
        effective_pending: step.pending ?? false,
        revision: String(step.revision ?? 51),
        root_id: 1,
        nodes: [
          {
            id: 1,
            tag: {
              kind: step.kind ?? 'file_config_root',
              data: { profile_id: step.root ?? 'source' },
            },
          },
          ...step.scoped.map((id) => ({
            tag: {
              kind: 'scoped_transform',
              data: {
                host_profile_id: step.host ?? 'source',
                transform_profile_id: id,
              },
            },
          })),
        ],
      };
    },
  };
  Object.defineProperty(globalThis, 'browser', {
    value: driver,
    configurable: true,
  });
  const baseline = await waitForSingleScopedRevision('source', 'script');
  assert.deepEqual(baseline, {
    revision: 51,
  });
  assert.equal(index, steps.length - 4);
  assert.deepEqual(
    await waitForSingleScopedRevision('source', 'script', baseline.revision),
    { revision: 52 },
  );
  assert.equal(index, steps.length - 1);
});

// Pure unit contract: map the committed typed Profile item into a remote
// definition for editing, preserving source data and scoped transforms.
const baseItem = {
  uid: 'profile-id',
  name: 'Profile Name',
  desc: 'description',
} satisfies Pick<ProfileItem_Serialize, 'uid' | 'name' | 'desc'>;

test('local Profile items do not produce a remote definition', () => {
  const profile: ProfileItem_Serialize = {
    ...baseItem,
    type: 'config',
    config: {
      type: 'file',
      transforms: [],
      source: {
        type: 'local',
        binding: {
          type: 'managed',
          file: 'profile.yaml',
        },
      },
    },
  };

  assert.equal(remoteProfileDefinitionOf(profile), null);
});

test('remote Profile definition preserves source options, subscription data, and scoped transforms', () => {
  const profile: ProfileItem_Serialize = {
    ...baseItem,
    type: 'config',
    config: {
      type: 'file',
      transforms: ['transform-a'],
      source: {
        type: 'remote',
        file: 'profile.yaml',
        updated_at: 1_700_000_000,
        url: 'https://example.com/subscription.yaml',
        option: {
          user_agent: 'Chimera/Test',
          with_proxy: true,
          self_proxy: false,
          update_interval_minutes: 30,
        },
        subscription: {
          upload: 11,
          download: 22,
          total: 33,
          expire: 44,
        },
      },
    },
  };

  assert.deepEqual(remoteProfileDefinitionOf(profile), {
    type: 'config',
    config: {
      type: 'file',
      transforms: ['transform-a'],
      source: {
        type: 'remote',
        file: 'profile.yaml',
        updated_at: 1_700_000_000,
        url: 'https://example.com/subscription.yaml',
        option: {
          user_agent: 'Chimera/Test',
          with_proxy: true,
          self_proxy: false,
          update_interval_minutes: 30,
        },
        subscription: {
          upload: 11,
          download: 22,
          total: 33,
          expire: 44,
        },
      },
    },
  });
});

test('remote definition conversion preserves zero timestamps and leaves the item unchanged', () => {
  const profile: ProfileItem_Serialize = {
    ...baseItem,
    type: 'config',
    config: {
      type: 'file',
      transforms: [],
      source: {
        type: 'remote',
        file: 'profile.yaml',
        updated_at: 0,
        url: 'https://example.com/empty.yaml',
        option: {
          with_proxy: false,
          self_proxy: false,
          update_interval_minutes: 0,
        },
        subscription: { upload: 0, download: 0, total: 0, expire: 0 },
      },
    },
  };
  const snapshot = structuredClone(profile);

  const definition = remoteProfileDefinitionOf(profile);

  assert.ok(definition);
  assert.equal(
    definition.type === 'config' && definition.config.type === 'file'
      ? definition.config.source.updated_at
      : undefined,
    0,
  );
  assert.deepEqual(profile, snapshot);
});

// A pending receipt must reject before browser access and never expose IDs.
// Successful receipt validation alone does not prove desktop convergence.
test('pending Profile receipts reject with safe statuses and applied receipts preserve the value', async () => {
  const outcome = {
    status: 'committed',
    value: null,
    commits: [
      {
        operation_id: 'private-id',
        domain: 'profiles',
        source_version: 1,
        runtime: 'pending',
      },
    ],
    notifications_pending: true,
  } satisfies MutationOutcome<null>;
  await assert.rejects(
    () => appliedValue(outcome, 'test activation'),
    (error) => {
      assert.ok(error instanceof Error);
      assert.match(
        error.message,
        /Runtime statuses: pending; notifications pending: true/,
      );
      assert.doesNotMatch(error.message, /private-id/);
      return true;
    },
  );
  assert.equal(
    checkedProfileReceipt(
      {
        ...outcome,
        commits: outcome.commits.map((commit) => ({
          ...commit,
          runtime: 'applied',
        })),
      },
      'test activation',
    ).value,
    null,
  );
});
