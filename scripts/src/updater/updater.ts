import fs from 'fs/promises';
import path from 'path';
import { context, getOctokit } from '@actions/github';
import semver from 'semver';
import yargs from 'yargs';
import { hideBin } from 'yargs/helpers';
import {
  fetchReleaseAssetSignature,
  resolveReleaseByTag,
} from '../../github-release.ts';
import { colorize, consola } from '../shared/logger.ts';
import { selectDeclaration } from './core-compat.ts';
import {
  assertUpdaterManifest,
  matchStableUpdaterAsset,
  releaseAssetDownloadUrl,
  requiredStableUpdaterTargets,
} from './updater-manifest.ts';

const UPDATE_TAG_NAME = 'updater';

const UPDATE_JSON_FILE = 'update.json';
const UPDATE_JSON_PROXY = 'update-proxy.json';
const UPDATE_FIXED_WEBVIEW_FILE = 'update-fixed-webview.json';
const UPDATE_FIXED_WEBVIEW_PROXY = 'update-fixed-webview-proxy.json';
const UPDATE_RELEASE_BODY = process.env.RELEASE_BODY || '';

const argv = yargs(hideBin(process.argv))
  .option('tag', {
    type: 'string',
  })
  .option('fixed-webview', {
    type: 'boolean',
    default: false,
  })
  .option('cache-path', {
    type: 'string',
    requiresArg: false,
  })
  .help()
  .parseSync();

/// generate update.json
/// upload to update tag's release asset
async function resolveUpdater() {
  const token = process.env.GITHUB_TOKEN;
  if (token === undefined) {
    throw new Error('GITHUB_TOKEN is required');
  }

  const options = { owner: context.repo.owner, repo: context.repo.repo };
  const github = getOctokit(token);

  let tag = argv.tag;
  if (!tag) {
    const { data: tags } = await github.rest.repos.listTags({
      ...options,
      per_page: 10,
      page: 1,
    });

    // get the latest publish tag
    tag = tags.find((item) => item.name.startsWith('v'))?.name;
    if (!tag) throw new Error('could not found the latest tag');
  }
  consola.debug(colorize`latest tag: {gray.bold ${tag}}`);

  const latestRelease = await resolveReleaseByTag(
    tag,
    async () =>
      (
        await github.rest.repos.getReleaseByTag({
          ...options,
          tag,
        })
      ).data,
    async () =>
      github.paginate(github.rest.repos.listReleases, {
        ...options,
        per_page: 100,
      }),
  );

  let updateLog: string | null = null;
  try {
    updateLog = 'updateLog'; //todo await resolveUpdateLog(tag.name)
  } catch (err) {
    consola.error(err);
  }

  const updateData = {
    version: tag,
    notes: UPDATE_RELEASE_BODY || updateLog || latestRelease.body,
    pub_date: new Date().toISOString(),
    platforms: {
      win64: { signature: '', url: '' }, // compatible with older formats
      darwin: { signature: '', url: '' },
      'darwin-aarch64': { signature: '', url: '' },
      'darwin-intel': { signature: '', url: '' },
      'darwin-x86_64': { signature: '', url: '' },
      'windows-x86_64': { signature: '', url: '' },
      'windows-aarch64': { signature: '', url: '' },
      linux: { signature: '', url: '' },
      'linux-x86_64': { signature: '', url: '' },
    },
  };

  const promises = latestRelease.assets.map(async (asset) => {
    const { name } = asset;
    const match = matchStableUpdaterAsset(name, argv.fixedWebview);
    if (!match) {
      return;
    }

    if (match.kind === 'url') {
      const downloadUrl = releaseAssetDownloadUrl(
        options.owner,
        options.repo,
        tag,
        name,
      );
      const sidecar = latestRelease.assets.find(
        (a) => a.name === name + '.core-compat.json',
      );
      if (!sidecar) throw new Error('Missing core policy for ' + name);
      const policies: unknown = JSON.parse(
        await fetchReleaseAssetSignature(sidecar.url, token),
      );
      const channel = semver.prerelease(tag) ? 'beta' : 'stable';
      for (const target of match.targets) {
        Object.assign(updateData.platforms[target], {
          core_compat: selectDeclaration(
            policies,
            tag,
            channel,
            target,
            asset.digest,
          ),
          core_compat_beta: selectDeclaration(
            policies,
            tag,
            'beta',
            target,
            asset.digest,
          ),
        });
        updateData.platforms[target].url = downloadUrl;
      }
      return;
    }

    // Draft release download URLs are private until publication.
    const signature = await fetchReleaseAssetSignature(asset.url, token);
    for (const target of match.targets) {
      updateData.platforms[target].signature = signature;
    }
  });

  await Promise.all(promises);

  // delete platforms that are not present in this release
  Object.entries(updateData.platforms).forEach(([key, value]) => {
    if (!value.url) {
      consola.error(`failed to parse release for "${key}"`);
      delete updateData.platforms[key as keyof typeof updateData.platforms];
    }
  });
  const requiredTargets = requiredStableUpdaterTargets(argv.fixedWebview);
  assertUpdaterManifest(updateData, requiredTargets);
  consola.info(updateData);

  // 生成一个代理github的更新文件
  // 使用 https://hub.fastgit.xyz/ 做github资源的加速
  const updateDataNew = JSON.parse(
    JSON.stringify(updateData),
  ) as typeof updateData;

  Object.entries(updateDataNew.platforms).forEach(([key, value]) => {
    if (value.url) {
      updateDataNew.platforms[key as keyof typeof updateData.platforms].url =
        value.url;
      // getGithubUrl(value.url);
    } else {
      consola.error(`updateDataNew.platforms.${key} is null`);
    }
  });
  assertUpdaterManifest(updateDataNew, requiredTargets);

  // update the update.json
  const { data: updateRelease } = await github.rest.repos.getReleaseByTag({
    ...options,
    tag: UPDATE_TAG_NAME,
  });

  // delete the old assets
  for (const asset of updateRelease.assets) {
    if (
      argv.fixedWebview
        ? asset.name === UPDATE_FIXED_WEBVIEW_FILE
        : asset.name === UPDATE_JSON_FILE
    ) {
      await github.rest.repos.deleteReleaseAsset({
        ...options,
        asset_id: asset.id,
      });
    }

    if (
      argv.fixedWebview
        ? asset.name === UPDATE_FIXED_WEBVIEW_PROXY
        : asset.name === UPDATE_JSON_PROXY
    ) {
      await github.rest.repos
        .deleteReleaseAsset({ ...options, asset_id: asset.id })
        .catch((err) => {
          consola.error(err);
        }); // do not break the pipeline
    }
  }

  // upload new assets
  await github.rest.repos.uploadReleaseAsset({
    ...options,
    release_id: updateRelease.id,
    name: argv.fixedWebview ? UPDATE_FIXED_WEBVIEW_FILE : UPDATE_JSON_FILE,
    data: JSON.stringify(updateData, null, 2),
  });

  // cache the files if cache path is provided
  await saveToCache(
    argv.fixedWebview ? UPDATE_FIXED_WEBVIEW_FILE : UPDATE_JSON_FILE,
    JSON.stringify(updateData, null, 2),
  );

  await github.rest.repos.uploadReleaseAsset({
    ...options,
    release_id: updateRelease.id,
    name: argv.fixedWebview ? UPDATE_FIXED_WEBVIEW_PROXY : UPDATE_JSON_PROXY,
    data: JSON.stringify(updateDataNew, null, 2),
  });

  // cache the proxy file if cache path is provided
  await saveToCache(
    argv.fixedWebview ? UPDATE_FIXED_WEBVIEW_PROXY : UPDATE_JSON_PROXY,
    JSON.stringify(updateDataNew, null, 2),
  );
}

async function saveToCache(fileName: string, content: string) {
  if (!argv.cachePath) return;

  try {
    await fs.mkdir(argv.cachePath, { recursive: true });
    const filePath = path.join(argv.cachePath, fileName);
    await fs.writeFile(filePath, content, 'utf-8');
    consola.success(colorize`cached file saved to: {gray.bold ${filePath}}`);
  } catch (err) {
    consola.error(`Failed to save cache file: ${err}`);
  }
}

resolveUpdater().catch((err) => {
  consola.error(err);
  process.exitCode = 1;
});
