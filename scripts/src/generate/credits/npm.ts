import { join } from 'node:path';
import { WORKSPACE_ROOT } from '../../shared/repo-paths.ts';
import type { CreditEntry } from './document.ts';
import {
  chooseLicenses,
  parseLicense,
  standardLicenseText,
} from './license-policy.ts';
import type { NpmOverride } from './manual.ts';

/** `pnpm licenses list --json` output, grouped by license. */
export type PnpmLicenses = Record<
  string,
  { name: string; paths: string[]; license: string; homepage?: string }[]
>;

export interface NpmPackage {
  name: string;
  version: string;
  license: string;
  homepage?: string;
  /** The package's own license and notice files. */
  texts: string[];
}

export interface PackageFiles {
  readTextFile(path: string): Promise<string>;
  readDirNames(path: string): Promise<string[]>;
}

const LICENSE_FILE = /^(licen[cs]e|copying|notice)/i;

type PackageManifest = {
  name?: string;
  version: string;
  license?: string;
  repository?: string | { url?: string };
};

// pnpm 12.31 includes platform-specific optional dependencies in this graph.
// Only the reviewed 0.17.0 native manifests omit the SDK's MIT declaration.
const LIX_NATIVE = new Set([
  '@lix-js/sdk-darwin-arm64',
  '@lix-js/sdk-linux-arm64',
  '@lix-js/sdk-linux-x64',
  '@lix-js/sdk-win32-x64',
]);

function reviewedCaniuseData(pkg: NpmPackage) {
  return (
    pkg.name === 'caniuse-lite' &&
    pkg.version === '1.0.30001799' &&
    pkg.license === 'CC-BY-4.0' &&
    pkg.texts.some((text) => text.startsWith('Attribution 4.0 International'))
  );
}

async function applyReviewedMetadata(
  pkg: NpmPackage,
  manifest: PackageManifest,
  files: PackageFiles,
) {
  if (reviewedCaniuseData(pkg)) {
    if (
      manifest.name !== pkg.name ||
      manifest.license !== pkg.license ||
      manifest.repository !== 'browserslist/caniuse-lite'
    ) {
      throw new Error(
        `Unexpected caniuse-lite@${pkg.version} license metadata`,
      );
    }
    return;
  }
  if (
    !LIX_NATIVE.has(pkg.name) ||
    pkg.version !== '0.17.0' ||
    pkg.license !== 'Unknown' ||
    manifest.name !== pkg.name ||
    manifest.license !== undefined ||
    typeof manifest.repository !== 'object' ||
    manifest.repository?.url !== 'https://github.com/opral/lix'
  ) {
    return;
  }

  const license = await files.readTextFile(
    join(WORKSPACE_ROOT, 'credits/licenses/lix-sdk-0.17.0-LICENSE.txt'),
  );
  if (!license.includes('Copyright (c) 2026 Opral US Inc.')) {
    throw new Error('Missing Lix v0.17.0 copyright notice');
  }
  pkg.license = 'MIT';
  pkg.texts.push(license);
}

/**
 * Reads every installed copy once. pnpm groups versions per name, and its
 * peer-dependency variants share a version, so each directory's own
 * package.json decides the version.
 */
export async function readNpmPackages(
  pnpm: PnpmLicenses,
  files: PackageFiles,
): Promise<NpmPackage[]> {
  const packages = new Map<string, NpmPackage>();
  for (const { name, paths, license, homepage } of Object.values(pnpm).flat()) {
    for (const dir of paths) {
      const manifest = JSON.parse(
        await files.readTextFile(join(dir, 'package.json')),
      ) as PackageManifest;
      const { version } = manifest;
      const key = `${name}@${version}`;
      if (packages.has(key)) continue;

      const texts: string[] = [];
      for (const file of (await files.readDirNames(dir)).sort()) {
        if (LICENSE_FILE.test(file)) {
          texts.push(await files.readTextFile(join(dir, file)));
        }
      }
      const pkg = { name, version, license, homepage, texts };
      await applyReviewedMetadata(pkg, manifest, files);
      packages.set(key, pkg);
    }
  }
  return [...packages.values()];
}

/**
 * Applies overrides and the accepted-license policy. Packages that ship no
 * license file fall back to the SPDX reference text of the chosen licenses.
 */
export function npmEntries(
  packages: NpmPackage[],
  overrides: NpmOverride[],
  accepted: string[],
): { entries: CreditEntry[]; problems: string[] } {
  const entries: CreditEntry[] = [];
  const problems: string[] = [];
  const used = new Set<NpmOverride>();

  for (const pkg of packages) {
    const id = `npm: ${pkg.name}@${pkg.version}`;
    const override = overrides.find(
      (candidate) =>
        candidate.name === pkg.name && candidate.version === pkg.version,
    );
    if (override) used.add(override);
    const license = override?.license ?? pkg.license;

    const node = license === 'Unknown' ? null : parseLicense(license);
    if (!node) {
      problems.push(
        `${id} declares no valid license (${license}); add an [[npm-override]]`,
      );
      continue;
    }
    // Do not grant the data license to another package, version or override.
    const caniuse = !override && reviewedCaniuseData(pkg);
    const chosen = chooseLicenses(node, caniuse ? ['CC-BY-4.0'] : accepted);
    if (!chosen) {
      problems.push(`${id} license ${license} is not accepted`);
      continue;
    }

    let texts = pkg.texts;
    if (texts.length === 0) {
      const standard = chosen.map(standardLicenseText);
      if (standard.some((text) => text === undefined)) {
        problems.push(`${id} ships no license file for ${license}`);
        continue;
      }
      texts = standard as string[];
    }
    entries.push({
      source: 'npm',
      name: pkg.name,
      version: pkg.version,
      homepage: pkg.homepage,
      license,
      texts,
      notes: caniuse
        ? 'Browser support data from Can I use (https://caniuse.com/) by Alexis Deveria and contributors, compacted by caniuse-lite. CC BY 4.0 https://creativecommons.org/licenses/by/4.0/'
        : override?.notes,
    });
  }

  for (const override of overrides) {
    if (!used.has(override)) {
      problems.push(
        `[[npm-override]] ${override.name}@${override.version} matches no installed package`,
      );
    }
  }
  return { entries, problems };
}
