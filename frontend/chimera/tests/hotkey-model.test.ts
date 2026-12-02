import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  parseHotkeyMap,
  serializeHotkeyMap,
} from '../src/pages/(main)/main/settings/chimera/shortcuts/_modules/hotkey-model';
import { parseHotkey } from '../src/utils/parse-hotkey';

test('shortcut mapping preserves native action names and punctuation', () => {
  const source = [
    'clash_mode_script,CTRL+SHIFT+S',
    'toggle_tun_mode,CTRL+PLUS',
    'open_or_close_dashboard,CMD+,',
  ];
  const map = parseHotkeyMap(source);
  assert.deepEqual(map.toggle_tun_mode, ['CTRL', '+']);
  assert.deepEqual(map.open_or_close_dashboard, ['CMD', ',']);
  assert.deepEqual(serializeHotkeyMap(map), source);
  assert.deepEqual(serializeHotkeyMap({ ...map, toggle_tun_mode: [] }), [
    source[0],
    source[2],
  ]);
});
test('key capture retains native physical numpad and modifier mapping', () => {
  assert.equal(parseHotkey('+', 'NumpadAdd'), 'NUMPADADD');
  assert.equal(parseHotkey('Control', 'ControlLeft'), 'CTRL');
  assert.equal(parseHotkey('Meta', 'MetaLeft'), 'CMD');
  assert.equal(parseHotkey('ArrowLeft'), 'LEFT');
  assert.equal(parseHotkey('!'), '1');
});
