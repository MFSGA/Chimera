import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as path from 'node:path';
import { test } from 'node:test';
import { data, Evaluator, Lexer, Parser } from '@actions/expressions';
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
