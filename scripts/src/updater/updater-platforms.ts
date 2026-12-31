import { selectDeclaration, type UpdateChannel } from './core-compat.ts';
import {
  matchStableUpdaterAsset,
  type UpdaterPlatform,
} from './updater-manifest.ts';

export function targetsForArchive(name: string) {
  const match = matchStableUpdaterAsset(name, name.includes('fixed-webview'));
  return match?.kind === 'url' ? match.targets : [];
}
export type ReleaseAsset = {
  digest?: string | null;
  name: string;
  browser_download_url: string;
};

// Publication check only. Tauri verifies the file and trusted comment with
// the updater public key. New nightly builds must include the app version.
export function assertSignedVersion(
  name: string,
  signature: string,
  announcedVersion: string,
) {
  if (!signature) throw new Error(`Empty signature for ${name}`);
  let lines: string[];
  try {
    lines = atob(signature).split(/\r?\n/);
  } catch (cause) {
    throw new Error(`Invalid signature for ${name}`, { cause });
  }
  const [comment, fileSignature, trustedComment, globalSignature] = lines;
  if (
    !comment.startsWith('untrusted comment: ') ||
    !fileSignature ||
    !trustedComment?.startsWith('trusted comment: ') ||
    !globalSignature
  ) {
    throw new Error(`Invalid signature for ${name}`);
  }
  const versions = trustedComment
    .replace(/^trusted comment: /, '')
    .split('\t')
    .filter((field) => field.startsWith('version:'));
  const signedVersion = versions[0]?.slice('version:'.length);
  if (versions.length !== 1 || !signedVersion) {
    throw new Error(`Expected one signed version for ${name}`);
  }
  if (
    signedVersion.replace(/^v+/, '') !== announcedVersion.replace(/^v+/, '')
  ) {
    throw new Error(
      `Signed version mismatch for ${name}: ${signedVersion} != ${announcedVersion}`,
    );
  }
}

export async function collectUpdaterPlatforms(
  assets: readonly ReleaseAsset[],
  loadSignature: (url: string) => Promise<string>,
  announcedVersion: string,
  fixedWebview = false,
  channel?: UpdateChannel,
): Promise<Record<string, UpdaterPlatform>> {
  const byName = new Map(assets.map((asset) => [asset.name, asset]));
  const platforms: Record<string, UpdaterPlatform> = {};
  for (const asset of assets) {
    // Chimera publishes Tauri v2 installers and separate fixed-WebView feeds.
    const match = matchStableUpdaterAsset(asset.name, fixedWebview);
    if (match?.kind !== 'url') continue;
    const signatureAsset = byName.get(`${asset.name}.sig`);
    if (!signatureAsset)
      throw new Error(`missing updater signature ${asset.name}.sig`);
    const signature = (
      await loadSignature(signatureAsset.browser_download_url)
    ).trim();
    assertSignedVersion(asset.name, signature, announcedVersion);
    const declarations = byName.get(asset.name + '.core-compat.json');
    if (channel && !declarations)
      throw new Error('Missing core policy for ' + asset.name);
    const policies: unknown =
      channel && declarations
        ? JSON.parse(await loadSignature(declarations.browser_download_url))
        : undefined;
    for (const target of match.targets) {
      if (platforms[target]) {
        throw new Error(`multiple updater assets for ${target}`);
      }
      platforms[target] = { signature, url: asset.browser_download_url };
      if (channel)
        platforms[target].core_compat = selectDeclaration(
          policies,
          announcedVersion,
          channel,
          target,
          asset.digest,
        );
    }
  }
  return platforms;
}
