import assert from 'node:assert/strict';
import { test } from 'node:test';
import { controlChannelPatch } from '../src/pages/(main)/main/settings/clash/control/_modules/control-channel-policy';
import {
  DEFAULT_LATENCY_TEST_URL,
  latencyUrlSchema,
} from '../src/pages/(main)/main/settings/clash/core/_modules/latency-test-schema';

test('HTTP-only is an atomic patch restoring the HTTP controller', () => {
  assert.deepEqual(controlChannelPatch('http_only'), {
    clash_control_channel: 'http_only',
    clash_ipc_disable_http_controller: false,
  });
  assert.deepEqual(controlChannelPatch('prefer_ipc'), {
    clash_control_channel: 'prefer_ipc',
  });
});

test('latency URL validation trims input, permits default restoration and rejects other protocols', () => {
  for (const url of [
    '',
    '  ',
    DEFAULT_LATENCY_TEST_URL,
    'https://example.test/generate_204',
    'http://127.0.0.1:8080/test',
  ]) {
    assert.equal(latencyUrlSchema.parse({ url }).url, url.trim());
  }
  for (const url of [
    'ftp://example.test',
    'file:///etc/passwd',
    'javascript:alert(1)',
    '//example.test',
    'not a URL',
  ]) {
    assert.equal(latencyUrlSchema.safeParse({ url }).success, false);
  }
});
