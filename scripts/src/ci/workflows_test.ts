import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { data, Evaluator, Lexer, Parser } from '@actions/expressions';
import { parse as parseToml } from 'smol-toml';
import { parse } from 'yaml';
import { WORKSPACE_ROOT } from '../shared/repo-paths.ts';

function workflow(name: string) {
  const file = path.join(WORKSPACE_ROOT, '.github/workflows', name + '.yaml');
  return parse(readFileSync(file, 'utf8'));
}

// Evaluate the checked-in expressions with synthetic event/input contexts.
// These tests do not simulate GitHub event delivery or runner scheduling.
function render(template: string, context: Record<string, unknown>) {
  const values = JSON.parse(JSON.stringify(context), data.reviver);
  return template.replace(/\$\{\{(.*?)\}\}/g, (_, body: string) => {
    const tokens = new Lexer(body.trim()).lex().tokens;
    const expression = new Parser(tokens, Object.keys(context), []).parse();
    return new Evaluator(expression, values).evaluate().coerceString();
  });
}

const ci = workflow('ci');
const close = workflow('ci-closed');
const renovate = workflow('renovate');

// Read actual workflow inputs, then exercise the summary command with a local
// report. These fixtures do not replace checks on the hosted runner.
test('Renovate serializes scans, isolates its write token and preserves the review policy', () => {
  const config = JSON.parse(
    readFileSync(path.join(WORKSPACE_ROOT, 'renovate.json'), 'utf8'),
  );
  assert.equal(renovate.concurrency['cancel-in-progress'], false);
  assert.deepEqual(renovate.permissions, { contents: 'read' });
  assert.deepEqual(Object.keys(renovate.on).sort(), [
    'push',
    'schedule',
    'workflow_dispatch',
  ]);
  assert.equal(config.rebaseWhen, 'auto');
  assert.equal(config.automergeStrategy, 'rebase');
  assert.equal(config.platformAutomerge, false);
  assert.equal(config.ignoreTests, false);
  assert.ok(!config.extends.includes('default:rebaseStalePrs'));
  assert.ok(!config.extends.includes('default:prHourlyLimitNone'));
  assert.equal(config.prConcurrentLimit, 10);
  assert.equal(config.prHourlyLimit, 2);
  assert.deepEqual(config.ignorePaths, [
    'ref/**',
    'backend/chimera-runtime/**',
  ]);
  assert.deepEqual(
    config.packageRules
      .filter((rule: { automerge?: boolean }) => rule.automerge)
      .map((rule: { matchUpdateTypes?: string[] }) => rule.matchUpdateTypes),
    [['patch', 'minor']],
  );
  assert.ok(
    config.packageRules.some(
      (rule: { matchManagers?: string[]; automerge?: boolean }) =>
        rule.matchManagers?.includes('github-actions') &&
        rule.automerge === false,
    ),
  );
  assert.ok(
    config.packageRules.some(
      (rule: {
        matchDatasources?: string[];
        minimumReleaseAge?: string;
        internalChecksFilter?: string;
      }) =>
        rule.matchDatasources?.includes('npm') &&
        rule.minimumReleaseAge === '1 day' &&
        rule.internalChecksFilter === 'strict',
    ),
  );
});

// Network-free guard for the fork and its three pin sites. A Renovate lookup
// is still needed to exercise the GitHub response and JSONata transformation.
test('the YAML digest override matches the pinned Specta fork and requires manual review', () => {
  const config = JSON.parse(
    readFileSync(path.join(WORKSPACE_ROOT, 'renovate.json'), 'utf8'),
  );
  const source = 'serde-yaml-specta';
  const rules = config.packageRules.filter(
    (rule: { overrideDatasource?: string }) =>
      rule.overrideDatasource === `custom.${source}`,
  );
  assert.equal(rules.length, 1);
  const [rule] = rules;
  assert.deepEqual(rule.matchManagers, ['cargo']);
  assert.deepEqual(rule.matchDatasources, ['git-refs']);
  assert.deepEqual(rule.matchDepNames, ['serde_yaml_ng']);
  assert.equal(rule.automerge, false);
  const repo = 'libnyanpasu/serde-yaml-ng';
  assert.equal(
    config.customDatasources[source].defaultRegistryUrlTemplate,
    `https://api.github.com/repos/${repo}/git/ref/heads/feat/specta-update`,
  );
  const revisions = new Set<string>();
  for (const dir of ['.', 'chimera-config', 'tauri']) {
    const file = path.join(WORKSPACE_ROOT, 'backend', dir, 'Cargo.toml');
    const cargo = parseToml(readFileSync(file, 'utf8'));
    const table = dir === '.' ? cargo.workspace : cargo;
    const { dependencies } = table as {
      dependencies: Record<
        string,
        { git: string; version: string; rev: string; features: string[] }
      >;
    };
    const pin = dependencies.serde_yaml_ng;
    assert.equal(pin.git, `https://github.com/${repo}.git`);
    assert.deepEqual(rule.matchPackageNames, [pin.git]);
    assert.equal(rule.matchCurrentValue, pin.version);
    assert.ok(pin.features.includes('specta'));
    assert.match(pin.rev, /^[0-9a-f]{40}$/);
    revisions.add(pin.rev);
  }
  assert.equal(revisions.size, 1);
});

test('frozen Deno tests use their own lock without importing pnpm workspace versions', () => {
  const { scripts } = JSON.parse(
    readFileSync(path.join(WORKSPACE_ROOT, 'package.json'), 'utf8'),
  );
  for (const command of ['test:manifest', 'test:release-preflight']) {
    const args = scripts[command].split(' ');
    assert.ok(args.includes('--frozen'), command);
    assert.equal(
      args[args.indexOf('--config') + 1],
      'scripts/src/ci/deno.jsonc',
    );
  }
  const lock = JSON.parse(
    readFileSync(new URL('./deno.lock', import.meta.url), 'utf8'),
  );
  assert.equal(lock.workspace.packageJson, undefined);
  assert.ok(
    lock.workspace.dependencies.some((dep: string) =>
      dep.startsWith('jsr:@std/path@'),
    ),
  );
  assert.ok(
    Object.keys(lock.specifiers).every((dep) => !dep.startsWith('npm:')),
  );
});

test('the job summary flags edited branches without publishing raw Renovate data or treating missing reports as zero', async () => {
  const job = renovate.jobs.renovate;
  const steps: Step[] = job.steps;
  assert.equal(
    steps.find((step) => step.name === 'Self-hosted Renovate')?.env
      ?.RENOVATE_REPORT_TYPE,
    'file',
  );
  const step = steps.find(
    (step) => step.name === 'Summarize dependency updates',
  );
  assert.ok(step?.run);
  assert.equal(step.env, undefined);
  assert.equal(
    render(job.env.RENOVATE_REPORT_PATH, {
      github: { run_id: '45', run_attempt: '2' },
    }),
    '/tmp/renovate-45-2.json',
  );
  const [command, script] = step.run.split(' ');
  assert.equal(command, 'node');
  const cwd = await mkdtemp(path.join(tmpdir(), 'chimera-renovate-'));
  const report = path.join(cwd, 'report.json');
  const summary = path.join(cwd, 'summary.md');
  const run = () =>
    execFileSync(process.execPath, [path.join(WORKSPACE_ROOT, script)], {
      cwd,
      encoding: 'utf8',
      env: {
        ...process.env,
        GITHUB_REPOSITORY: 'fixture/app',
        RENOVATE_REPORT_PATH: report,
        GITHUB_STEP_SUMMARY: summary,
      },
    });
  try {
    assert.match(run(), /::warning::Renovate report unavailable/);
    await writeFile(report, '{');
    assert.match(run(), /::warning::Renovate report unavailable/);
    const branches = [
      'pr-edited',
      'pr-limit-reached',
      'branch-limit-reached',
      'error',
      'pr-created',
    ].map((result) => ({ result, branchName: 'untrusted-text' }));
    await writeFile(
      report,
      JSON.stringify({ repositories: { 'fixture/app': { branches } } }),
    );
    const warning = run();
    assert.match(
      warning,
      /::warning::Edited branches blocked = 1, update errors = 1/,
    );
    const output = await readFile(summary, 'utf8');
    assert.match(output, /\| 5 \| 1 \| 2 \| 1 \|/);
    assert.doesNotMatch(warning + output, /untrusted-text/);
    await writeFile(
      report,
      JSON.stringify({ repositories: { 'fixture/app': { branches: [] } } }),
    );
    assert.equal(run(), '');
  } finally {
    await rm(cwd, { recursive: true, force: true });
  }
});

test('PR closure uses an unprivileged, checkout-free workflow without starting normal checks', () => {
  assert.deepEqual(Object.keys(ci.on).sort(), [
    'merge_group',
    'pull_request',
    'push',
  ]);
  assert.equal(ci.on.pull_request.types, undefined);
  assert.deepEqual(close.on, {
    pull_request: { types: ['closed'], branches: ci.on.pull_request.branches },
  });
  assert.deepEqual(close.permissions, {});
  assert.deepEqual(Object.keys(close.jobs), ['cancel']);
  assert.equal(close.jobs.cancel.permissions, undefined);
  assert.deepEqual(close.jobs.cancel.steps, [
    { run: "echo 'Pull request closed.'" },
  ]);
  assert.equal(close.concurrency['cancel-in-progress'], true);
});

test('closure shares only its own PR group, never a push, merge queue, or later reopened PR on rerun', () => {
  const ref = 'refs/heads/master';
  function group(flow: typeof ci, event: object, attempt = '1') {
    return render(flow.concurrency.group, {
      github: {
        workflow: flow.name,
        event,
        ref,
        run_id: '901',
        run_attempt: attempt,
      },
    });
  }
  const pr = { pull_request: { number: 646 } };
  const active = group(ci, pr);
  assert.equal(active, 'CI-646');
  assert.equal(group(close, pr), active);
  assert.equal(group(close, { number: 646 }), active);
  assert.notEqual(group(close, { number: 645 }), active);
  assert.notEqual(group(close, pr, '2'), active);
  assert.equal(group(close, {}), 'CI-closed-run-901');
  assert.equal(group(ci, {}), 'CI-refs/heads/master');
  for (const [event_name, source, cancel] of [
    ['push', ref, 'false'],
    ['merge_group', 'refs/heads/gh-readonly-queue/master/pr-646', 'true'],
  ]) {
    const github = { workflow: ci.name, event_name, ref: source, event: {} };
    assert.equal(render(ci.concurrency.group, { github }), `CI-${source}`);
    assert.equal(
      render(ci.concurrency['cancel-in-progress'], { github }),
      cancel,
    );
  }
});

interface Step {
  id?: string;
  'continue-on-error'?: boolean;
  name?: string;
  uses?: string;
  run?: string;
  if?: string;
  env?: Record<string, string>;
}

test('stable and developer builds verify the right target and options before invoking Tauri', () => {
  for (const [platform, suffix] of [
    ['linux', 'unknown-linux-gnu'],
    ['macos', 'apple-darwin'],
    ['windows-nsis', 'pc-windows-msvc'],
  ]) {
    const job = workflow('deps-build-' + platform).jobs.build;
    const steps: Step[] = job.steps;
    const index = steps.findIndex(
      (step) => step.name === 'Check bundle resources',
    );
    const check = steps[index];
    assert.ok(check, platform);
    assert.equal(check.if, undefined);
    const preparation = steps.findIndex(
      (step) => step.name === 'Nightly Prepare',
    );
    const build = steps.findIndex((step) =>
      /pnpm (?:tauri build|build:nightly)/.test(step.run ?? ''),
    );
    assert.ok(
      preparation >= 0 && preparation < index && index < build,
      platform,
    );
    for (const arch of ['x86_64', 'aarch64']) {
      for (const nightly of [false, true]) {
        for (const fixed of platform === 'windows-nsis'
          ? [false, true]
          : [false]) {
          const inputs = {
            arch,
            aarch64: arch === 'aarch64',
            nightly,
            'fixed-webview': fixed,
          };
          const target = render(check.env!.BUNDLE_TARGET, { inputs });
          assert.equal(target, `${arch}-${suffix}`);
          assert.deepEqual(render(check.run!, { inputs }).trim().split(/\s+/), [
            'pnpm',
            'check:bundle-resources',
            '"$BUNDLE_TARGET"',
            ...(nightly ? ['--nightly'] : []),
            ...(fixed ? ['--fixed-webview'] : []),
          ]);
        }
      }
    }
  }
});

test('the Linux check and cross build inherit the repository skills directory', () => {
  const job = workflow('deps-build-linux').jobs.build;
  const github = { workspace: '/home/runner/work/Chimera/Chimera' };
  const steps: Step[] = job.steps;
  for (const name of [
    'Prepare sidecars and resources',
    'Check bundle resources',
    'Tauri build and upload (cross)',
  ]) {
    const step = steps.find((step) => step.name === name);
    assert.ok(step);
    const env = { ...job.env, ...step.env };
    assert.equal(
      render(env.CHIMERA_SKILLS_DIR, { github }),
      github.workspace + '/skills',
    );
  }
});

test('CI schedules lint, Tauri builds and unit tests on Ubuntu and Windows only', () => {
  const targets = [{ os: 'ubuntu-24.04' }, { os: 'windows-latest' }];
  for (const [key, name] of [
    ['lint', 'Lint'],
    ['build', 'Build Tauri'],
    ['test_unit', 'Unit Test'],
  ]) {
    const job = ci.jobs[key];
    assert.equal(job.name, name);
    assert.deepEqual(job.strategy.matrix, { targets }, name);
    assert.equal(job.strategy['fail-fast'], false, name);
    for (const target of targets) {
      const runner = render(job['runs-on'], { matrix: { targets: target } });
      assert.equal(runner, target.os, name);
    }
    const steps: Step[] = job.steps;
    assert.ok(
      !steps.some((step) =>
        step.uses?.startsWith('maxim-lobanov/setup-xcode@'),
      ),
      name,
    );
  }
  assert.equal(workflow('e2e').jobs.desktop['runs-on'], 'windows-latest');
});

// Exercise the checked-in conditions, including the two ARM64 paths. Upload
// must depend on successful signing, while stable and cross builds stay intact.
test('nightly NSIS and x64 AppImage are re-signed between packaging and upload', () => {
  for (const [platform, buildName, uploadName] of [
    ['windows-nsis', 'Tauri build', 'Upload NSIS Installer'],
    ['linux', 'Tauri build (x86_64)', 'Upload AppImage to Github Artifact'],
  ]) {
    const steps: Step[] = workflow('deps-build-' + platform).jobs.build.steps;
    const sign = steps.filter(
      (step) => step.run === 'pnpm run sign:nightly-updater',
    );
    assert.equal(sign.length, 1, platform);
    const [signer] = sign;
    const buildIndex = steps.findIndex((step) => step.name === buildName);
    const uploadIndex = steps.findIndex((step) => step.name === uploadName);
    assert.ok(
      buildIndex >= 0 &&
        buildIndex < steps.indexOf(signer) &&
        steps.indexOf(signer) < uploadIndex,
    );
    assert.equal('continue-on-error' in signer, false);
    assert.deepEqual(signer.env, {
      TAURI_SIGNING_PRIVATE_KEY: '${{ secrets.TAURI_PRIVATE_KEY }}',
      TAURI_SIGNING_PRIVATE_KEY_PASSWORD: '${{ secrets.TAURI_KEY_PASSWORD }}',
    });
    assert.ok(signer.if);
    for (const nightly of [true, false]) {
      for (const arch of ['x86_64', 'aarch64']) {
        for (const fixed of [true, false]) {
          const inputs = { nightly, arch, 'fixed-webview': fixed };
          assert.equal(
            render(signer.if, { inputs }),
            String(
              nightly && (platform === 'windows-nsis' || arch === 'x86_64'),
            ),
          );
        }
      }
    }
  }
  const mac: Step[] = workflow('deps-build-macos').jobs.build.steps;
  const check = mac.find(
    (step) => step.run === 'pnpm run check:nightly-updater:macos',
  );
  assert.ok(check?.if);
  assert.equal(check.env, undefined);
  assert.equal(check['continue-on-error'], undefined);
  assert.equal(render(check.if, { inputs: { nightly: true } }), 'true');
  assert.equal(render(check.if, { inputs: { nightly: false } }), 'false');
  const rename = mac.findIndex((step) => step.name === 'Rename updater files');
  const upload = mac.findIndex(
    (step) => step.name === 'Upload to Github Artifact',
  );
  assert.ok(
    rename >= 0 && rename < mac.indexOf(check) && mac.indexOf(check) < upload,
  );
  assert.ok(!mac.some((step) => step.run?.includes('sign:nightly-updater')));
});

// Exercise the real credential guard without invoking Deno or an upload.
test('only configured nightlies enable mirror uploads and only successful uploads send results', async (t) => {
  const cwd = await mkdtemp(path.join(tmpdir(), 'chimera-mirror-'));
  t.after(() => rm(cwd, { recursive: true, force: true }));
  const bash =
    process.platform === 'win32'
      ? path.resolve(
          execFileSync('git', ['--exec-path'], { encoding: 'utf8' }).trim(),
          '../../../bin/bash.exe',
        )
      : 'bash';
  for (const platform of ['linux', 'macos']) {
    const job = workflow('deps-build-' + platform).jobs.build;
    const steps: Step[] = job.steps;
    const configure = steps.find(
      (step) => step.name === 'Configure nightly file server',
    );
    const upload = steps.find((step) => step.name === 'Upload to file server');
    const results = steps.find(
      (step) => step.name === 'Upload file server results',
    );
    const warning = steps.find(
      (step) => step.name === 'Report optional mirror failure',
    );
    assert.ok(
      configure?.if &&
        configure.run &&
        upload?.if &&
        results?.if &&
        warning?.if,
    );
    const setup = steps.find((step) => step.id === 'archive_setup');
    assert.equal(Boolean(setup), platform === 'linux');
    assert.equal(upload.id, 'archive_upload');
    assert.equal(results.id, 'archive_results');
    for (const step of steps.filter(
      (step) =>
        step.uses?.startsWith('actions/upload-artifact@') ||
        step.uses?.startsWith('denoland/setup-deno@') ||
        step === upload,
    )) {
      if (step === setup || step === upload || step === results)
        assert.equal(step['continue-on-error'], true);
      else assert.equal(step['continue-on-error'], undefined);
    }
    assert.equal(job.env.ARCHIVE_UPLOAD_ENABLED, 'false');
    assert.equal(job.env.FILE_SERVER_TOKEN, undefined);
    assert.equal(
      configure.env?.FILE_SERVER_TOKEN,
      '${{ secrets.FILE_SERVER_TOKEN }}',
    );
    assert.equal(
      upload.env?.FILE_SERVER_TOKEN,
      '${{ secrets.FILE_SERVER_TOKEN }}',
    );
    assert.equal(render(configure.if, { inputs: { nightly: false } }), 'false');
    const inputs = { nightly: true };
    assert.equal(render(configure.if, { inputs }), 'true');
    for (const [token, enabled] of [
      ['', false],
      [' \t', false],
      ['fixture-only', true],
    ] as const) {
      const file = 'github-env';
      await writeFile(path.join(cwd, file), '');
      const stdout = execFileSync(
        bash,
        ['--noprofile', '--norc', '-eo', 'pipefail', '-c', configure.run],
        {
          cwd,
          timeout: 10_000,
          encoding: 'utf8',
          env: {
            FILE_SERVER_TOKEN: token,
            GITHUB_ENV: file,
            GITHUB_SHA: '0e1f88a7826a26f2b91db948fecff35fd6e5d21b',
          },
        },
      );
      const output = await readFile(path.join(cwd, file), 'utf8');
      assert.doesNotMatch(stdout + output, /fixture-only/);
      assert.equal(
        output.trim(),
        enabled
          ? 'ARCHIVE_UPLOAD_ENABLED=true\nFOLDER_PATH=nightly/0e1f88a'
          : '',
      );
      if (!enabled) assert.match(stdout, /::notice::Skipping/);
      const env = { ...job.env, ARCHIVE_UPLOAD_ENABLED: String(enabled) };
      if (setup) {
        assert.ok(setup.if);
        assert.equal(render(setup.if, { inputs, env }), String(enabled));
      }
      for (const [setupOutcome, uploadOutcome, resultOutcome] of [
        ['success', 'success', 'success'],
        ['success', 'failure', 'skipped'],
        ['success', 'success', 'failure'],
        ['skipped', 'skipped', 'skipped'],
        ...(setup ? [['failure', 'skipped', 'skipped']] : []),
      ]) {
        const ctx = {
          inputs,
          env,
          steps: {
            archive_setup: { outcome: setupOutcome },
            archive_upload: { outcome: uploadOutcome },
            archive_results: { outcome: resultOutcome },
          },
        };
        assert.equal(
          render(upload.if, ctx),
          String(enabled && (!setup || setupOutcome === 'success')),
        );
        assert.equal(
          render(results.if, ctx),
          String(enabled && uploadOutcome === 'success'),
        );
        assert.equal(
          render(warning.if, ctx),
          String(
            [setupOutcome, uploadOutcome, resultOutcome].includes('failure'),
          ),
        );
      }
    }
  }
});
