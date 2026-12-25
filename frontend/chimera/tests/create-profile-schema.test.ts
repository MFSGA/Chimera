import assert from 'node:assert/strict';
import { test } from 'vitest';
import { overwriteGetLocale } from '../src/paraglide/runtime';

overwriteGetLocale(() => 'en');
const {
  formSchema,
  getDefaultValues,
  definitionOf,
  fallbackName,
  templateOf,
  ACCEPT_EXTENSIONS,
} =
  await import('../src/pages/(main)/main/profiles/_modules/create-profile-schema');
const { ProfileType } =
  await import('../src/pages/(main)/main/profiles/_modules/consts');

test('local template creation keeps the required name contract', () => {
  const values = getDefaultValues('file', 'local');
  assert.equal(formSchema.safeParse(values).success, true);
  assert.equal(formSchema.safeParse({ ...values, name: '  ' }).success, false);
  const file = {
    ...values,
    name: '',
    fileName: 'C:\\profiles\\my-config.yaml',
    fileContent: 'proxies: []',
  };
  assert.equal(formSchema.safeParse(file).success, true);
  assert.equal(fallbackName(file), 'my-config');
});

test('remote config and transform validate HTTP(S) before probing', () => {
  const values = getDefaultValues('file', 'remote');
  assert.equal(formSchema.safeParse(values).success, false);
  assert.equal(
    formSchema.safeParse({ ...values, url: 'ftp://example.org/a' }).success,
    false,
  );
  assert.equal(
    formSchema.safeParse({ ...values, url: 'https://example.org/a' }).success,
    true,
  );
  assert.equal(
    formSchema.safeParse({
      ...values,
      url: 'https://example.org/a',
      kind: ProfileType.Lua,
    }).success,
    true,
  );
});

test('composition requires two distinct members', () => {
  const values = getDefaultValues('composition', 'local');
  assert.equal(
    formSchema.safeParse({ ...values, members: ['a'] }).success,
    false,
  );
  assert.equal(
    formSchema.safeParse({ ...values, members: ['a', 'a'] }).success,
    false,
  );
  assert.equal(
    formSchema.safeParse({ ...values, members: ['a', 'b'] }).success,
    true,
  );
});

test('external binding validates path and maps native source without changing it', () => {
  const values = getDefaultValues('file', 'external');
  assert.equal(formSchema.safeParse(values).success, false);
  assert.equal(
    formSchema.safeParse({ ...values, externalPath: '/tmp/test.yaml' }).success,
    true,
  );
  const source = {
    type: 'local',
    binding: {
      type: 'external',
      file: 'pending.yaml',
      target: '/tmp/test.yaml',
      mode: 'mirror',
    },
  } as const;
  assert.deepEqual(definitionOf('file', source), {
    type: 'config',
    config: { type: 'file', source, transforms: [] },
  });
  assert.deepEqual(definitionOf(ProfileType.Lua, source), {
    type: 'transform',
    transform: { type: 'script', source, runtime: 'lua' },
  });
  assert.deepEqual(definitionOf(ProfileType.Merge, source), {
    type: 'transform',
    transform: { type: 'overlay', source },
  });
  assert.deepEqual(ACCEPT_EXTENSIONS[ProfileType.JavaScript], ['.js']);
  assert.ok(templateOf(ProfileType.Lua)?.includes('return config'));
});

test('reference import kinds map to the existing native transform DTO', async () => {
  const {
    IMPORT_KINDS,
    transformOf,
    definitionOf: importDefinitionOf,
  } = await import('../src/components/profile-import/import-kind');
  const source = {
    type: 'local',
    binding: { type: 'managed', file: 'pending.yaml' },
  } as const;
  assert.deepEqual(IMPORT_KINDS, ['config', 'overlay', 'javascript', 'lua']);
  assert.deepEqual(IMPORT_KINDS.map(transformOf), [
    null,
    { type: 'overlay' },
    { type: 'script', runtime: 'javascript' },
    { type: 'script', runtime: 'lua' },
  ]);
  assert.deepEqual(
    importDefinitionOf('javascript', source),
    definitionOf(ProfileType.JavaScript, source),
  );
  assert.deepEqual(
    importDefinitionOf('overlay', source),
    definitionOf(ProfileType.Merge, source),
  );
});
