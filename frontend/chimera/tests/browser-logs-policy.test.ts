import assert from 'node:assert/strict';
import { test } from 'vitest';
import { canReadLogBodies } from '../src/browser/logs-policy';
import { visibleBrowserPages } from '../src/browser/routes';

const permits =
  (...names: string[]) =>
  (name: string) =>
    names.includes(name);
test('summary grant cannot mount the detailed log viewer', () => {
  const canCall = permits(
    'get_core_log_status_summary',
    'query_core_logs_summary',
  );
  assert.equal(canReadLogBodies(canCall), false);
  assert.deepEqual(
    visibleBrowserPages(canCall).map((page) => page.path),
    ['/main/logs'],
  );
});
test('raw log viewer requires all three sensitive reads', () => {
  const names = ['get_core_log_status', 'query_core_logs', 'get_core_log'];
  for (const name of names) {
    assert.equal(
      canReadLogBodies(permits(...names.filter((item) => item !== name))),
      false,
    );
  }
  assert.equal(canReadLogBodies(permits(...names)), true);
  assert.equal(canReadLogBodies(permits('clear_core_logs')), false);
});
test('DNS-only authorization admits settings tools without granting other settings reads', () => {
  assert.deepEqual(
    visibleBrowserPages(permits('clash_api_query_dns')).map(
      (page) => page.path,
    ),
    ['/main/settings'],
  );
  assert.deepEqual(
    visibleBrowserPages(permits('clash_api_flush_dns_cache')).map(
      (page) => page.path,
    ),
    ['/main/settings'],
  );
});

test('file log source requires list, open, close and a query mode', async () => {
  const { canReadFileLogs, canReadFileLogBodies } =
    await import('../src/browser/logs-policy');
  const summary = permits(
    'list_log_files',
    'open_log_session',
    'close_log_session',
    'query_logs_summary',
  );
  assert.equal(canReadFileLogs(summary), true);
  assert.equal(canReadFileLogBodies(summary), false);
  assert.equal(
    canReadFileLogBodies(
      permits(
        'list_log_files',
        'open_log_session',
        'close_log_session',
        'query_logs',
      ),
    ),
    true,
  );
  assert.equal(
    canReadFileLogs(permits('list_log_files', 'query_logs_summary')),
    false,
  );
  assert.deepEqual(
    visibleBrowserPages(summary).map((page) => page.path),
    ['/main/logs'],
  );
});
