import assert from 'node:assert/strict';
import type {
  ConfigurationStatus,
  MutationOutcome,
  NewProfileRequest_Deserialize,
  ProfileDefinition_Deserialize,
  ProfileDocument_Deserialize,
  ProfileItem_Deserialize,
  RuntimeInspection,
  ScriptRuntime,
} from '../../frontend/interface/src/ipc/bindings.js';

export type CleanupAction = { label: string; run: () => Promise<unknown> };

export type CleanupRegistrar = (
  label: string,
  action: () => Promise<unknown>,
) => void;

function describeError(error: unknown): string {
  if (error instanceof AggregateError) {
    return `${error.message}: ${Array.from(error.errors, describeError).join('; ')}`;
  }
  if (error instanceof Error) {
    return error.cause === undefined
      ? error.message
      : `${error.message}: ${describeError(error.cause)}`;
  }
  return String(error);
}

export async function withCleanup<T>(
  name: string,
  action: (defer: CleanupRegistrar) => Promise<T>,
): Promise<T> {
  const cleanups: Array<{ label: string; action: () => Promise<unknown> }> = [];
  const defer: CleanupRegistrar = (label, cleanup) => {
    cleanups.push({ label, action: cleanup });
  };
  let value!: T;
  let primaryError: unknown;
  let hasPrimaryError = false;

  try {
    value = await action(defer);
  } catch (error) {
    primaryError = error;
    hasPrimaryError = true;
  }

  const cleanupErrors: Error[] = [];
  for (const cleanup of cleanups) {
    try {
      await cleanup.action();
    } catch (error) {
      cleanupErrors.push(
        new Error(`${name}: ${cleanup.label} failed`, { cause: error }),
      );
    }
  }

  if (hasPrimaryError && cleanupErrors.length === 0) throw primaryError;
  if (hasPrimaryError || cleanupErrors.length > 0) {
    const errors = [
      ...(hasPrimaryError ? [primaryError] : []),
      ...cleanupErrors,
    ];
    throw new AggregateError(
      errors,
      `${name} failed: ${errors.map(describeError).join('; ')}`,
    );
  }
  return value;
}

export async function runCleanupActions(
  name: string,
  actions: CleanupAction[],
): Promise<void> {
  const errors: Error[] = [];
  for (const action of actions) {
    try {
      await action.run();
    } catch (cause) {
      errors.push(new Error(`${name}: ${action.label} failed`, { cause }));
    }
  }
  if (errors.length > 0) {
    throw new AggregateError(
      errors,
      `${name} cleanup was incomplete: ${errors.map(describeError).join('; ')}`,
    );
  }
}

export async function invoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  return browser.execute(
    async (name, parameters) => {
      const internals = (
        window as typeof window & {
          __TAURI_INTERNALS__: {
            invoke: <R>(
              command: string,
              args?: Record<string, unknown>,
            ) => Promise<R>;
          };
        }
      ).__TAURI_INTERNALS__;
      return internals.invoke<T>(name, parameters);
    },
    command,
    args,
  );
}

export function localConfigProfileRequest(
  name: string,
): NewProfileRequest_Deserialize {
  return {
    metadata: { name, desc: null },
    definition: {
      type: 'config',
      config: {
        type: 'file',
        source: {
          type: 'local',
          binding: { type: 'managed', file: 'pending.yaml' },
        },
        transforms: [],
      },
    },
  };
}

export function overlayProfileRequest(
  name: string,
): NewProfileRequest_Deserialize {
  return {
    metadata: { name, desc: null },
    definition: {
      type: 'transform',
      transform: {
        type: 'overlay',
        source: {
          type: 'local',
          binding: { type: 'managed', file: 'pending.yaml' },
        },
      },
    },
  };
}

export function scriptProfileRequest(
  name: string,
  runtime: ScriptRuntime,
): NewProfileRequest_Deserialize {
  return {
    metadata: { name, desc: null },
    definition: {
      type: 'transform',
      transform: {
        type: 'script',
        source: {
          type: 'local',
          binding: {
            type: 'managed',
            file: runtime === 'javascript' ? 'pending.js' : 'pending.lua',
          },
        },
        runtime,
      },
    },
  };
}

export async function createProfile(
  request: NewProfileRequest_Deserialize,
  fileData: string | null,
): Promise<MutationOutcome<string>> {
  return invoke('create_profile', { request, fileData });
}

export function committedValue<T>(
  outcome: MutationOutcome<T>,
  operation: string,
): T {
  assert.equal(
    outcome.status,
    'committed',
    `${operation} degraded: ${
      outcome.status === 'committed_degraded'
        ? outcome.degradations
            .map((item) => `${item.code}: ${item.message}`)
            .join('; ')
        : 'unknown outcome'
    }`,
  );
  return outcome.value;
}

export function checkedProfileReceipt<T>(
  outcome: MutationOutcome<T>,
  operation: string,
) {
  const value = committedValue(outcome, operation);
  const receipt = outcome.commits.find(
    (commit) => commit.domain === 'profiles',
  );
  assert.ok(receipt, `${operation} did not commit a Profile change.`);
  assert.ok(
    ['applied', 'unchanged'].includes(receipt.runtime),
    `${operation} committed without a settled Profile runtime receipt. ` +
      `Runtime statuses: ${outcome.commits.map((commit) => commit.runtime).join(', ')}; ` +
      `notifications pending: ${outcome.notifications_pending}.`,
  );
  return { value, receipt };
}

export async function appliedValue<T>(
  outcome: MutationOutcome<T>,
  operation: string,
  expected?: string | null,
): Promise<T> {
  const { value, receipt } = checkedProfileReceipt(outcome, operation);

  // The source actor acknowledges the write before the reconciler settles.
  // A healthy but inactive runtime alone does not prove a selected build ran.
  const selected =
    expected === undefined ? (await readProfiles()).current : expected;
  assert.ok(
    expected === null || selected,
    `${operation} has no selected profile.`,
  );
  await browser.waitUntil(
    async () => {
      const status = await invoke<ConfigurationStatus>(
        'get_configuration_status',
      );
      if (status.runtime.health !== 'healthy' || status.active !== null) {
        return false;
      }
      if (((await readProfiles()).current ?? null) !== selected) return false;
      if (selected === null) return true;
      const build = await invoke<RuntimeInspection | null>('inspect_runtime');
      if (!build?.applied || build.effective_pending) return false;
      return build.nodes.some(
        ({ id, tag }) =>
          id === build.root_id &&
          (tag.kind === 'file_config_root' ||
            tag.kind === 'composition_root') &&
          tag.data.profile_id === selected,
      );
    },
    {
      timeout: 30_000,
      timeoutMsg: `${operation} committed version ${receipt.source_version} but runtime did not converge.`,
    },
  );
  return value;
}

// A selected root can be unchanged across a chain edit. Capture the rejection
// baseline only when the active runtime and the diagnostic describe the same
// build with exactly the requested transform on that profile.
export async function waitForSingleScopedRevision(
  source: string,
  script: string,
  after?: number,
) {
  let last: object | undefined;
  try {
    const result = await browser.waitUntil(
      async () => {
        try {
          const build = await invoke<RuntimeInspection | null>(
            'inspect_applied_runtime',
          );
          const diagnostics = await invoke<{
            revision: number;
            failure: unknown;
          } | null>('get_runtime_transform_diagnostics');
          const root = build?.nodes.find(({ id }) => id === build.root_id)?.tag;
          const selected =
            root?.kind === 'file_config_root' &&
            root.data.profile_id === source;
          const scoped = build?.nodes.flatMap(({ tag }) =>
            tag.kind === 'scoped_transform' &&
            tag.data.host_profile_id === source
              ? [tag.data.transform_profile_id]
              : [],
          );
          last = {
            selected,
            after,
            applied: build?.revision,
            observed: diagnostics?.revision,
            failure: diagnostics?.failure !== null,
            transforms: scoped?.length,
            matched: scoped?.[0] === script,
          };
          if (
            !build?.applied ||
            !selected ||
            build.effective_pending ||
            !diagnostics ||
            diagnostics.failure !== null ||
            (after !== undefined && !(diagnostics.revision > after)) ||
            build.revision !== String(diagnostics.revision) ||
            scoped?.length !== 1 ||
            scoped[0] !== script
          ) {
            return false;
          }
          return { revision: diagnostics.revision };
        } catch (error) {
          return { error };
        }
      },
      {
        timeout: 30_000,
        timeoutMsg: 'The applied transform did not match its diagnostics.',
      },
    );
    if ('error' in result) throw result.error;
    return result;
  } catch (cause) {
    throw new Error(
      `Scoped transform baseline unavailable. Last observation: ${JSON.stringify(last)}`,
      { cause },
    );
  }
}

export async function readProfiles(): Promise<ProfileDocument_Deserialize> {
  return invoke('get_profiles');
}

export async function findProfileUid(
  name: string,
): Promise<string | undefined> {
  return (await readProfiles()).items.find((item) => item.name === name)?.uid;
}

export async function replaceProfileDefinition(
  uid: string,
  definition: ProfileDefinition_Deserialize,
): Promise<MutationOutcome<null>> {
  return invoke('replace_profile_definition', { uid, definition });
}

export async function setScopedTransforms(
  uid: string,
  transforms: string[],
): Promise<MutationOutcome<null>> {
  const profiles = await readProfiles();
  const item = profiles.items.find((profile) => profile.uid === uid);
  if (!item || item.type !== 'config') {
    throw new Error(`Config profile ${uid} is unavailable.`);
  }

  return replaceProfileDefinition(uid, {
    type: 'config',
    config: { ...item.config, transforms },
  });
}

export async function setGlobalTransforms(
  ids: string[],
): Promise<MutationOutcome<null>> {
  return invoke('set_global_transforms', { ids });
}

export async function activateProfile(
  uid: string | null,
): Promise<MutationOutcome<null>> {
  return invoke('activate_profile', { uid });
}

export async function deleteProfile(
  uid: string,
): Promise<MutationOutcome<null>> {
  return invoke('delete_profile', { uid });
}

export function scopedTransformsOf(item: ProfileItem_Deserialize): string[] {
  return item.type === 'config' ? (item.config.transforms ?? []) : [];
}
