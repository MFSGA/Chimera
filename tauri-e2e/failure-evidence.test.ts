import assert from 'node:assert/strict';
import { mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, type TestContext } from 'node:test';
import { captureFailedTest, recordFailedSpecs } from './failure-evidence.ts';

function setup(t: TestContext) {
  const directory = mkdtempSync(join(tmpdir(), 'e2e-test-evidence-'));
  const previous = process.env.CHIMERA_E2E_ARTIFACT_DIR;
  process.env.CHIMERA_E2E_ARTIFACT_DIR = directory;
  t.after(() => {
    if (previous === undefined) delete process.env.CHIMERA_E2E_ARTIFACT_DIR;
    else process.env.CHIMERA_E2E_ARTIFACT_DIR = previous;
    rmSync(directory, { recursive: true, force: true });
  });
  return directory;
}

test('launcher records only portable spec names and does not overwrite earlier workers', (t) => {
  const dir = setup(t);
  const name = 'dashboard-main-layout.e2e.ts';
  recordFailedSpecs(dir, ['file:///D:/project/specs/' + name, 'other.txt']);
  recordFailedSpecs(dir, ['D:\\specs\\' + name]);
  const files = readdirSync(dir);
  assert.equal(files.length, 2);
  for (const file of files) {
    assert.match(file, /\.failed-spec\.json$/);
    assert.deepEqual(JSON.parse(readFileSync(join(dir, file), 'utf8')), {
      spec: name,
    });
  }
});

test('pending and passing cases never produce failure evidence', async (t) => {
  const dir = setup(t);
  await captureFailedTest({}, null, { passed: false, skipped: true });
  await captureFailedTest({}, null, { passed: true });
  assert.deepEqual(readdirSync(dir), []);
});

test('a failed screenshot preserves error, hook identity, source and request settings', async (t) => {
  const dir = setup(t);
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'browser');
  const options = { connectionRetryTimeout: 120000, connectionRetryCount: 1 };
  const observed: (typeof options)[] = [];
  const driver = {
    sessionId: 'test',
    options,
    async saveScreenshot() {
      observed.push({ ...options });
      throw new Error('failed screenshot');
    },
    async getPageSource() {
      observed.push({ ...options });
      return '<main />';
    },
  };
  Object.defineProperty(globalThis, 'browser', {
    value: driver,
    configurable: true,
  });
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'browser', previous);
    else Reflect.deleteProperty(globalThis, 'browser');
  });
  const warnings = t.mock.method(console, 'warn', () => {});
  const failure = { passed: false, error: new Error('Bearer abc123') };
  await captureFailedTest({ title: 'setup' }, null, failure, 'before');
  assert.deepEqual(
    observed,
    Array(2).fill({ connectionRetryTimeout: 5000, connectionRetryCount: 0 }),
  );
  assert.deepEqual(options, {
    connectionRetryTimeout: 120000,
    connectionRetryCount: 1,
  });
  assert.equal(warnings.mock.callCount(), 1);
  const files = readdirSync(dir);
  const [error, source] = files.sort();
  assert.match(error, /^hook-before-.*\.error\.txt$/);
  assert.doesNotMatch(readFileSync(join(dir, error), 'utf8'), /abc123/);
  assert.equal(readFileSync(join(dir, source), 'utf8'), '<main />');
  driver.sessionId = '';
  await captureFailedTest({ title: 'setup' }, null, failure);
  assert.equal(observed.length, 2);
  assert.equal(readdirSync(dir).length, 3);
});

test('nested invalid sessions suppress driver requests and retain sanitized causes', async (t) => {
  const dir = setup(t);
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'browser');
  const driver = {
    sessionId: 'already-lost',
    options: {},
    saveScreenshot: t.mock.fn(async () => {
      throw new Error('no such session');
    }),
    getPageSource: t.mock.fn(async () => ''),
  };
  Object.defineProperty(globalThis, 'browser', {
    value: driver,
    configurable: true,
  });
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'browser', previous);
    else Reflect.deleteProperty(globalThis, 'browser');
  });
  t.mock.method(console, 'warn', () => {});
  const lost = Object.assign(new Error('Bearer secret-value'), {
    name: 'invalid session id',
  });
  const group = new AggregateError([lost], 'cleanup');
  group.errors.push(group);
  const failure = { passed: false, error: new Error('wait', { cause: group }) };
  await captureFailedTest({ title: 'invalid' }, null, failure);
  const text = readFileSync(join(dir, readdirSync(dir)[0]), 'utf8');
  assert.match(text, /invalid session id/);
  assert.match(text, /cleanup/);
  assert.doesNotMatch(text, /secret-value/);
  assert.equal(driver.saveScreenshot.mock.callCount(), 0);
  driver.sessionId = 'lost-during-screenshot';
  const failed = { passed: false, error: new Error('expectation') };
  await captureFailedTest({}, null, failed);
  await captureFailedTest({}, null, failed);
  assert.equal(driver.saveScreenshot.mock.callCount(), 1);
  assert.equal(driver.getPageSource.mock.callCount(), 0);
});
