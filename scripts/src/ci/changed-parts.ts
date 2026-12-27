import { appendFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
import { runCommand } from '../shared/command.ts';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';

/** The parts of the repository CI checks independently. */
export type Part = 'frontend' | 'backend' | 'scripts';

export const PARTS: readonly Part[] = ['frontend', 'backend', 'scripts'];

/** Git null OID sent by GitHub for initial branch pushes. */
export const ZERO_SHA = '0000000000000000000000000000000000000000';

export interface ChangeRule {
  /** Repository-relative globs; `*` stays within one path segment. */
  patterns: string[];
  /** The parts a matching file needs checked; empty needs only Prettier. */
  parts: Part[];
}

/**
 * Ordered rules: the first rule matching a changed file decides its parts.
 * A file no rule matches checks every part, so a new directory or
 * configuration file is over-checked rather than missed. Update this table
 * when moving directories, configuration or frameworks.
 */
export const CHANGE_RULES: readonly ChangeRule[] = [
  {
    patterns: [
      'docs/**',
      '*.md',
      'LICENSE',
      '.editorconfig',
      '.github/WORKFLOWS.md',
      '.husky/**',
      '.serena/**',
      '.vscode/**',
    ],
    parts: [],
  },
  {
    // Tauri's Rust tests format the generated TypeScript before comparing it.
    patterns: ['frontend/interface/src/ipc/bindings.ts', '.prettierrc.cjs'],
    parts: ['frontend', 'backend'],
  },
  {
    // The CLI and Tauri build scripts embed the root package version.
    patterns: ['package.json', 'credits/**'],
    parts: ['frontend', 'backend', 'scripts'],
  },
  {
    // These inputs affect both JS workspaces. Credits are checked independently.
    patterns: ['pnpm-lock.yaml', 'pnpm-workspace.yaml', '.npmrc'],
    parts: ['frontend', 'scripts'],
  },
  {
    patterns: [
      'frontend/**',
      'tauri-e2e/**',
      'tsconfig*.json',
      'vitest.config.*',
      'knip.config.*',
      '.oxlintrc*',
      '.prettier*',
      '.stylelint*',
    ],
    parts: ['frontend'],
  },
  {
    patterns: [
      'backend/**',
      'skills/**',
      '.cargo/**',
      'rust-toolchain*',
      '.gitmodules',
    ],
    parts: ['backend'],
  },
  {
    patterns: [
      'scripts/**',
      'renovate.json',
      '.github/workflows/renovate.yaml',
      '.github/workflows/target-release-build.yaml',
    ],
    parts: ['scripts'],
  },
];

/** Files whose changes can affect open-source license credits (Rust or npm). */
export const CREDITS_PATTERNS: readonly string[] = [
  'Cargo.toml',
  '**/Cargo.toml',
  'Cargo.lock',
  '**/Cargo.lock',
  'package.json',
  '**/package.json',
  'pnpm-lock.yaml',
  'credits/**',
];

/** Compiles a glob where `*` stays in one segment and `**` crosses segments. */
function globToRegExp(pattern: string): RegExp {
  let source = '';
  for (let i = 0; i < pattern.length; i++) {
    const char = pattern[i];
    if (char === '*' && pattern[i + 1] === '*') {
      i++;
      if (pattern[i + 1] === '/') {
        i++;
        source += '(?:.*/)?';
      } else {
        source += '.*';
      }
    } else if (char === '*') {
      source += '[^/]*';
    } else {
      source += char.replace(/[.+^${}()|[\]\\?]/g, '\\$&');
    }
  }
  return new RegExp(`^${source}$`);
}

const compiledRules = CHANGE_RULES.map((rule) => ({
  regexps: rule.patterns.map((pattern) => globToRegExp(pattern)),
  parts: rule.parts,
}));

const compiledCreditsPatterns = CREDITS_PATTERNS.map((pattern) =>
  globToRegExp(pattern),
);

export function partsOf(file: string): readonly Part[] {
  return (
    compiledRules.find((rule) =>
      rule.regexps.some((regexp) => regexp.test(file)),
    )?.parts ?? PARTS
  );
}

export function changedParts(files: Iterable<string>): Set<Part> {
  const parts = new Set<Part>();
  for (const file of files) {
    for (const part of partsOf(file)) parts.add(part);
  }
  return parts;
}

export function creditsChanged(files: Iterable<string>): boolean {
  for (const file of files) {
    if (compiledCreditsPatterns.some((regexp) => regexp.test(file))) {
      return true;
    }
  }
  return false;
}

/**
 * Returns the changed repository-relative paths between `base` and `HEAD`,
 * or `null` when every part must be checked (missing base, initial branch
 * push all-zero SHA, unreachable force-push commit, or git diff failure).
 */
export async function resolveChangedFiles(
  cwd: string,
  base: string | undefined,
): Promise<string[] | null> {
  if (!base || base === ZERO_SHA) {
    return null;
  }
  const result = await runCommand('git', {
    cwd,
    args: ['diff', '--name-only', '--no-renames', '-z', base, 'HEAD', '--'],
  });
  if (result.code !== 0) {
    return null;
  }
  return result.stdout.toString('utf8').split('\0').filter(Boolean);
}

// specta_export::typescript_bindings_are_fresh uses the workspace formatter
// and its plugins. A formatter upgrade can invalidate the checked-in bindings.
function backendTools(dependencies: Record<string, string> = {}) {
  return Object.fromEntries(
    Object.entries(dependencies).filter(
      ([name]) => name === '@tauri-apps/cli' || name.includes('prettier'),
    ),
  );
}

// Only narrow the root rule for proven JS dependency edits. Read both committed
// blobs so an uncommitted file cannot mask changes to scripts or build inputs.
async function rootBuildInputs(cwd: string, ref: string) {
  const result = await runCommand('git', {
    cwd,
    args: ['show', '--end-of-options', `${ref}:package.json`],
  });
  if (result.code !== 0) return null;
  try {
    const pkg = JSON.parse(result.stdout.toString('utf8'));
    if (typeof pkg?.version !== 'string') return null;
    const { dependencies, devDependencies, ...inputs } = pkg;
    return {
      inputs,
      dependencies: backendTools(dependencies),
      devDependencies: backendTools(devDependencies),
    };
  } catch {
    return null;
  }
}

export async function classifyChanges(cwd: string, base: string | undefined) {
  const files = await resolveChangedFiles(cwd, base);
  if (!files || !base) return { parts: new Set(PARTS), credits: true };
  const parts = changedParts(files.filter((file) => file !== 'package.json'));
  if (files.includes('package.json')) {
    const [before, after] = await Promise.all([
      rootBuildInputs(cwd, base),
      rootBuildInputs(cwd, 'HEAD'),
    ]);
    parts.add('frontend');
    parts.add('scripts');
    if (!before || !after || !isDeepStrictEqual(before, after)) {
      parts.add('backend');
    }
  }
  return { parts, credits: creditsChanged(files) };
}

if (import.meta.main) {
  const { parts, credits } = await classifyChanges(
    WORKSPACE_ROOT,
    process.argv[2],
  );
  const lines = [
    ...PARTS.map((part) => `${part}=${parts.has(part)}`),
    `credits=${credits}`,
  ];
  console.log(lines.join('\n'));

  const output = process.env.GITHUB_OUTPUT;
  if (output) {
    await appendFile(output, `${lines.join('\n')}\n`);
  }
}
