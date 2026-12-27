import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { test } from 'node:test';
import { standardLicenseText } from './license-policy.ts';
import {
  npmEntries,
  readNpmPackages,
  type NpmPackage,
  type PackageFiles,
} from './npm.ts';

const ACCEPTED = ['MIT', 'Apache-2.0', 'Unlicense'];

function pkg(overrides: Partial<NpmPackage> = {}): NpmPackage {
  return {
    name: 'lib',
    version: '1.0.0',
    license: 'MIT',
    texts: ['MIT text'],
    ...overrides,
  };
}

test('installed packages are read once per version', async () => {
  const dirs: Record<string, Record<string, string>> = {
    [join('store', 'a@1')]: {
      'package.json': '{"version":"1.0.0"}',
      LICENSE: 'a license',
      'NOTICE.md': 'a notice',
      'README.md': 'readme',
    },
    [join('store', 'a@1_peer')]: {
      'package.json': '{"version":"1.0.0"}',
      LICENSE: 'a license',
    },
    [join('store', 'a@2')]: { 'package.json': '{"version":"2.0.0"}' },
  };
  const files: PackageFiles = {
    readTextFile: (file) =>
      Promise.resolve(dirs[join(file, '..')][file.split(/[\\/]/).at(-1)!]),
    readDirNames: (dir) => Promise.resolve(Object.keys(dirs[dir])),
  };

  const packages = await readNpmPackages(
    {
      MIT: [
        {
          name: 'a',
          license: 'MIT',
          homepage: 'https://a.test',
          paths: Object.keys(dirs),
        },
      ],
    },
    files,
  );
  assert.deepStrictEqual(packages, [
    {
      name: 'a',
      version: '1.0.0',
      license: 'MIT',
      homepage: 'https://a.test',
      texts: ['a license', 'a notice'],
    },
    {
      name: 'a',
      version: '2.0.0',
      license: 'MIT',
      homepage: 'https://a.test',
      texts: [],
    },
  ]);
});

// Exercise the pnpm JSON / installed metadata boundary without downloading
// native binaries. Only the Lix license is read from the real credits folder.
async function installed(
  name: string,
  license: string,
  manifest: Record<string, unknown>,
  text?: string,
) {
  return readNpmPackages(
    { [license]: [{ name, license, paths: ['fixture'] }] },
    {
      async readTextFile(file) {
        if (file === join('fixture', 'package.json')) {
          return JSON.stringify({ name, ...manifest });
        }
        if (file === join('fixture', 'LICENSE')) return text!;
        assert.ok(file.endsWith('lix-sdk-0.17.0-LICENSE.txt'));
        return readFile(file, 'utf8');
      },
      async readDirNames() {
        return text === undefined ? [] : ['LICENSE'];
      },
    },
  );
}

const lix = {
  version: '0.17.0',
  repository: { type: 'git', url: 'https://github.com/opral/lix' },
};

test('the four locked Lix native packages include the published copyright and MIT terms', async () => {
  for (const target of [
    'darwin-arm64',
    'linux-arm64',
    'linux-x64',
    'win32-x64',
  ]) {
    const name = `@lix-js/sdk-${target}`;
    const packages = await installed(name, 'Unknown', lix, 'native notice');
    const { entries, problems } = npmEntries(packages, [], ACCEPTED);
    assert.deepEqual(problems, []);
    assert.equal(entries.length, 1);
    assert.equal(entries[0].name, name);
    assert.equal(entries[0].license, 'MIT');
    assert.equal(entries[0].texts[0], 'native notice');
    const text = entries[0].texts[1].replaceAll('\r\n', '\n');
    assert.match(text, /Copyright \(c\) 2026 Opral US Inc\./);
    assert.equal(
      createHash('sha256').update(text).digest('hex'),
      'f883d5b9107ebdba688953f1011ba2d5d575d7b54d2a6575c2106a0c2131af0d',
    );
    assert.equal(npmEntries(packages, [], []).entries.length, 0);
  }
});

test('other Lix versions, platforms, publishers and declared licenses get no inference', async () => {
  const name = '@lix-js/sdk-linux-x64';
  for (const metadata of [
    { version: '0.17.1' },
    { name: 'another-package' },
    { repository: { url: 'https://example.org/other' } },
    { license: 'GPL-2.0-only' },
  ]) {
    const packages = await installed(name, 'Unknown', { ...lix, ...metadata });
    assert.match(
      npmEntries(packages, [], ACCEPTED).problems[0],
      /no valid license/,
    );
  }
  const other = await installed('@lix-js/sdk-other', 'Unknown', lix);
  assert.match(npmEntries(other, [], ACCEPTED).problems[0], /no valid license/);
  const declared = await installed(name, 'GPL-2.0-only', lix);
  assert.match(npmEntries(declared, [], ACCEPTED).problems[0], /not accepted/);
});

test('only the reviewed caniuse-lite data retains its own terms and attribution', async () => {
  const name = 'caniuse-lite';
  const license = 'CC-BY-4.0';
  const version = '1.0.30001799';
  const metadata = {
    version,
    license,
    repository: 'browserslist/caniuse-lite',
  };
  const text = 'Attribution 4.0 International\nfixture terms';
  const packages = await installed(name, license, metadata, text);
  const accepted = [...ACCEPTED];
  const { entries, problems } = npmEntries(packages, [], accepted);
  assert.deepEqual(problems, []);
  assert.equal(entries[0].license, license);
  assert.deepEqual(entries[0].texts, [text]);
  assert.match(entries[0].notes!, /caniuse\.com/);
  assert.match(entries[0].notes!, /creativecommons\.org\/licenses\/by\/4\.0/);
  assert.deepEqual(accepted, ACCEPTED);

  for (const change of [
    { name: 'unrelated' },
    { version: '1.0.30001827' },
    { texts: [] },
    { texts: ['unrelated notice'] },
    { license: 'CC-BY-SA-4.0' },
  ]) {
    const result = npmEntries([{ ...packages[0], ...change }], [], accepted);
    assert.deepEqual(result.entries, []);
    assert.match(result.problems[0], /not accepted/);
  }
  assert.match(
    npmEntries(packages, [{ name, version, license }], accepted).problems[0],
    /not accepted/,
  );
  for (const change of [
    { name: 'other' },
    { license: 'MIT' },
    { repository: 'fork' },
  ]) {
    await assert.rejects(
      installed(name, license, { ...metadata, ...change }, text),
      /metadata/,
    );
  }
});

test('overrides correct undeclared licenses', () => {
  const { entries, problems } = npmEntries(
    [pkg({ license: 'Unknown', texts: ['Unlicense text'] })],
    [
      {
        name: 'lib',
        version: '1.0.0',
        license: 'Unlicense',
        notes: 'checked',
      },
    ],
    ACCEPTED,
  );
  assert.deepStrictEqual(problems, []);
  assert.deepStrictEqual(entries[0].license, 'Unlicense');
  assert.deepStrictEqual(entries[0].notes, 'checked');
});

test('packages without license files use the chosen reference text', () => {
  const { entries } = npmEntries(
    [pkg({ license: '(MPL-2.0 OR Apache-2.0)', texts: [] })],
    [],
    ACCEPTED,
  );
  assert.deepStrictEqual(entries[0].texts, [standardLicenseText('Apache-2.0')]);
});

test('unlicensed, unaccepted and stale entries are reported', () => {
  const { entries, problems } = npmEntries(
    [
      pkg({ name: 'unknown', license: 'Unknown' }),
      pkg({ name: 'gpl', license: 'GPL-2.0-only' }),
      pkg({ name: 'custom', license: 'MIT AND LicenseRef-X', texts: [] }),
    ],
    [{ name: 'gone', version: '1.0.0', license: 'MIT' }],
    [...ACCEPTED, 'LicenseRef-X'],
  );
  assert.deepStrictEqual(entries, []);
  assert.deepStrictEqual(problems, [
    'npm: unknown@1.0.0 declares no valid license (Unknown); add an [[npm-override]]',
    'npm: gpl@1.0.0 license GPL-2.0-only is not accepted',
    'npm: custom@1.0.0 ships no license file for MIT AND LicenseRef-X',
    '[[npm-override]] gone@1.0.0 matches no installed package',
  ]);
});
