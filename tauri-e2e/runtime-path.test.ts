import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import {
  allocateRuntimeDirectory,
  cleanupRuntimeDirectory,
  pruneRuntimeDirectories,
  resolveRuntimeDirectory,
} from './runtime-path.ts';

test(
  'Unix launchers own short private paths and workers reuse them',
  {
    skip: process.platform === 'win32' && 'Windows uses named pipes',
  },
  (t) => {
    const longRoot = path.join(os.tmpdir(), '嵌套'.repeat(30), '.tmp/runtime');
    const first = allocateRuntimeDirectory(longRoot);
    t.after(() => {
      first.cleanup?.();
    });
    const next = allocateRuntimeDirectory(longRoot);
    t.after(() => {
      next.cleanup?.();
    });
    assert.notEqual(first.directory, next.directory);
    assert.equal(fs.statSync(first.directory).mode & 0o077, 0);

    const socket = (dir: string) =>
      path.join(dir, 'config/runtime/control/core-18446744073709551615.sock');
    assert.ok(Buffer.byteLength(socket(longRoot)) >= 104);
    assert.ok(
      Buffer.byteLength(socket(fs.realpathSync(first.directory))) < 104,
    );

    const worker = allocateRuntimeDirectory(longRoot, first.directory);
    assert.equal(worker.directory, first.directory);
    assert.equal(worker.cleanup, undefined);
    assert.equal(first.cleanup?.(), true);
    assert.equal(fs.existsSync(first.directory), false);
    assert.equal(fs.existsSync(next.directory), true);
  },
);

test('an explicitly selected E2E directory never grants cleanup ownership', () => {
  const override = path.join(os.tmpdir(), 'explicit-runtime');
  const run = allocateRuntimeDirectory(os.tmpdir(), override);
  assert.equal(run.directory, path.resolve(override));
  assert.equal(run.cleanup, undefined);
});

test(
  'Unix cleanup refuses a symlink or a replacement directory',
  {
    skip: process.platform === 'win32' && 'Only Unix uses a shared temp root',
  },
  (t) => {
    const run = allocateRuntimeDirectory(os.tmpdir());
    const original = run.directory + '-moved';
    fs.renameSync(run.directory, original);
    t.after(() => {
      fs.rmdirSync(original);
    });
    fs.symlinkSync(original, run.directory, 'dir');
    try {
      assert.equal(run.cleanup?.(), false);
      assert.equal(fs.lstatSync(run.directory).isSymbolicLink(), true);
      assert.equal(fs.existsSync(original), true);
    } finally {
      fs.unlinkSync(run.directory);
    }
    fs.mkdirSync(run.directory, { mode: 0o700 });
    try {
      assert.equal(run.cleanup?.(), false);
      assert.equal(fs.existsSync(run.directory), true);
    } finally {
      fs.rmdirSync(run.directory);
    }
  },
);

test('consecutive E2E runs receive different runtime directories', () => {
  const root = path.join(os.tmpdir(), 'chimera-e2e-runtime-test');
  const first = resolveRuntimeDirectory(root, undefined, 'run-one');
  const second = resolveRuntimeDirectory(root, undefined, 'run-two');

  assert.notEqual(first, second);
  assert.equal(first, path.join(root, 'run-one'));
  assert.equal(second, path.join(root, 'run-two'));
});

test('a later run cannot see sentinel data from an earlier run', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'chimera-e2e-'));
  const first = resolveRuntimeDirectory(root, undefined, 'run-one');
  const second = resolveRuntimeDirectory(root, undefined, 'run-two');

  fs.mkdirSync(first, { recursive: true });
  fs.writeFileSync(path.join(first, 'sentinel.txt'), 'previous run');
  fs.mkdirSync(second, { recursive: true });

  assert.equal(fs.existsSync(path.join(second, 'sentinel.txt')), false);
  fs.rmSync(root, { recursive: true, force: true });
});

test('an explicit runtime override is preserved', () => {
  const root = path.join(os.tmpdir(), 'unused-root');
  const override = path.join(os.tmpdir(), 'chimera-explicit-runtime');

  assert.equal(
    resolveRuntimeDirectory(root, override, 'ignored'),
    path.resolve(override),
  );
});

test('runtime cleanup removes only a direct generated child', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'chimera-e2e-cleanup-'));
  const runtime = path.join(root, 'run-one');
  const nested = path.join(runtime, 'nested');
  const outside = fs.mkdtempSync(
    path.join(os.tmpdir(), 'chimera-e2e-outside-'),
  );

  fs.mkdirSync(nested, { recursive: true });
  fs.writeFileSync(path.join(nested, 'sentinel.txt'), 'data');

  assert.equal(cleanupRuntimeDirectory(root, root), false);
  assert.equal(cleanupRuntimeDirectory(root, nested), false);
  assert.equal(cleanupRuntimeDirectory(root, outside), false);
  assert.equal(cleanupRuntimeDirectory(root, runtime), true);
  assert.equal(fs.existsSync(runtime), false);
  assert.equal(fs.existsSync(outside), true);

  fs.rmSync(root, { recursive: true, force: true });
  fs.rmSync(outside, { recursive: true, force: true });
});

test('runtime pruning removes stale runs but preserves fresh and active runs', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'chimera-e2e-prune-'));
  const stale = path.join(root, 'stale');
  const fresh = path.join(root, 'fresh');
  const active = path.join(root, 'active');
  const marker = path.join(root, 'marker.txt');
  const now = Date.now();

  fs.mkdirSync(stale);
  fs.mkdirSync(fresh);
  fs.mkdirSync(active);
  fs.writeFileSync(marker, 'not a runtime directory');
  const staleTime = new Date(now - 2 * 60 * 60 * 1000);
  fs.utimesSync(stale, staleTime, staleTime);

  const removed = pruneRuntimeDirectories(root, {
    olderThanMs: 60 * 60 * 1000,
    now,
    exclude: [active],
  });

  assert.deepEqual(removed, [stale]);
  assert.equal(fs.existsSync(stale), false);
  assert.equal(fs.existsSync(fresh), true);
  assert.equal(fs.existsSync(active), true);
  assert.equal(fs.existsSync(marker), true);

  fs.rmSync(root, { recursive: true, force: true });
});
