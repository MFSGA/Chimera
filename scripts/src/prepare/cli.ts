import { chmod, copyFile, mkdir, stat } from 'node:fs/promises';
import * as path from 'node:path';
import { generateCompletions } from '../release/generate-completions.ts';
import { runCommand, type CommandOptions } from '../shared/command.ts';
import type { ResolveInfo } from './types.ts';

export type CliBuildProfile = 'release' | 'dev';

export interface CliCargoPlan {
  command: string;
  args: string[];
  cwd: string;
  targetBinaryPath: string;
  isCross: boolean;
}

export interface PrepareCliOptions {
  workspaceRoot: string;
  sidecarDir: string;
  completionsDir: string;
  sidecarHost: string;
  rustHost: string;
  profile?: CliBuildProfile;
  prebuiltBinaryPath?: string;
  platform?: NodeJS.Platform;
  debugLog?: (message: string) => void;
  run?: (
    command: string,
    options?: CommandOptions,
  ) => Promise<{
    success: boolean;
    code: number;
    stdout: Buffer;
    stderr: Buffer;
  }>;
}

export function cliSidecarTargetFile(sidecarHost: string): string {
  const ext = sidecarHost.includes('windows') ? '.exe' : '';
  return `chimera-cli-${sidecarHost}${ext}`;
}

export function planCliCargoBuild(options: {
  workspaceRoot: string;
  sidecarHost: string;
  rustHost: string;
  profile: CliBuildProfile;
  platform?: NodeJS.Platform;
}): CliCargoPlan {
  const { workspaceRoot, sidecarHost, rustHost, profile } = options;
  const platform = options.platform ?? process.platform;
  const isCross = sidecarHost !== rustHost;
  const useCrossContainer =
    isCross && platform === 'linux' && sidecarHost.includes('linux');

  const command = useCrossContainer ? 'cross' : 'cargo';
  const cwd = useCrossContainer
    ? path.join(workspaceRoot, 'backend')
    : workspaceRoot;
  const manifestPath = useCrossContainer ? 'Cargo.toml' : 'backend/Cargo.toml';
  const args = [
    'build',
    '--locked',
    '--manifest-path',
    manifestPath,
    '-p',
    'chimera-cli',
    '--bin',
    'chimera-cli',
    ...(profile === 'release'
      ? ['--profile', 'release-cli']
      : ['--features', 'verge-dev']),
    ...(isCross ? ['--target', sidecarHost] : []),
  ];

  const ext = sidecarHost.includes('windows') ? '.exe' : '';
  const profileDir = profile === 'release' ? 'release-cli' : 'debug';
  const targetBinaryPath = path.join(
    workspaceRoot,
    'backend/target',
    ...(isCross ? [sidecarHost] : []),
    profileDir,
    `chimera-cli${ext}`,
  );

  return { command, args, cwd, targetBinaryPath, isCross };
}

export async function prepareCliSidecarAndCompletions(
  options: PrepareCliOptions,
): Promise<ResolveInfo> {
  const profile = options.profile ?? 'release';
  const exec = options.run ?? runCommand;
  const targetFile = cliSidecarTargetFile(options.sidecarHost);
  const sidecarPath = path.join(options.sidecarDir, targetFile);

  await mkdir(options.sidecarDir, { recursive: true });

  let sourceBinary = options.prebuiltBinaryPath;
  const plan = planCliCargoBuild({
    workspaceRoot: options.workspaceRoot,
    sidecarHost: options.sidecarHost,
    rustHost: options.rustHost,
    profile,
    platform: options.platform,
  });

  if (!sourceBinary) {
    options.debugLog?.(
      `building chimera-cli with ${plan.command} ${plan.args.join(' ')}`,
    );
    const result = await exec(plan.command, {
      cwd: plan.cwd,
      args: plan.args,
      stdout: 'piped',
      stderr: 'piped',
    });
    if (!result.success) {
      throw new Error(
        `failed to build chimera-cli (${result.code}):\n${result.stderr.toString('utf8')}`,
      );
    }
    sourceBinary = plan.targetBinaryPath;
  }

  await copyFile(sourceBinary, sidecarPath);
  if (!options.sidecarHost.includes('windows')) {
    await chmod(sidecarPath, 0o755);
  }

  await generateCompletions({
    outputDir: options.completionsDir,
    workspaceRoot: options.workspaceRoot,
    executablePath:
      !plan.isCross && !options.prebuiltBinaryPath ? sidecarPath : undefined,
    profile,
    run: options.run,
  });

  return {
    file: targetFile,
    size: (await stat(sidecarPath)).size,
    cached: false,
  };
}

if (import.meta.main) {
  const { parseArgs } = await import('node:util');
  const { WORKSPACE_ROOT } = await import('../shared/repo-paths.ts');
  const { values } = parseArgs({
    options: {
      'sidecar-host': { type: 'string' },
      profile: { type: 'string' },
      prebuilt: { type: 'string' },
    },
  });
  const result = await runCommand('rustc', {
    args: ['-vV'],
    stdout: 'piped',
    stderr: 'piped',
  });
  const rustHost = result.stdout
    .toString('utf8')
    .match(/host: (.+)/)?.[1]
    ?.trim();
  if (!result.success || !rustHost) throw new Error('Cannot resolve Rust host');
  await prepareCliSidecarAndCompletions({
    workspaceRoot: WORKSPACE_ROOT,
    sidecarDir: path.join(WORKSPACE_ROOT, 'backend/tauri/sidecar'),
    completionsDir: path.join(WORKSPACE_ROOT, 'backend/tauri/completions'),
    sidecarHost: values['sidecar-host'] ?? rustHost,
    rustHost,
    profile: values.profile === 'dev' ? 'dev' : 'release',
    prebuiltBinaryPath:
      values.prebuilt || process.env.CHIMERA_PREPARE_CLI_BIN || undefined,
  });
}
