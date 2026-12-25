import assert from 'node:assert/strict';
import { test } from 'vitest';
import {
  EDITOR_SHORTCUTS,
  formatShortcut,
  matchesShortcut,
  shortcutLabel,
} from '../src/pages/(editor)/editor/_modules/shortcuts';

test('apply and save shortcuts distinguish platform and shift', () => {
  const ctrl = {
    code: 'KeyS',
    ctrlKey: true,
    metaKey: false,
    shiftKey: false,
    altKey: false,
  };
  assert.ok(matchesShortcut(ctrl, EDITOR_SHORTCUTS.apply, false));
  assert.ok(!matchesShortcut(ctrl, EDITOR_SHORTCUTS.save, false));
  assert.ok(
    matchesShortcut({ ...ctrl, shiftKey: true }, EDITOR_SHORTCUTS.save, false),
  );
  assert.ok(!matchesShortcut(ctrl, EDITOR_SHORTCUTS.apply, true));
  assert.ok(
    matchesShortcut(
      { ...ctrl, ctrlKey: false, metaKey: true },
      EDITOR_SHORTCUTS.apply,
      true,
    ),
  );
  assert.ok(
    !matchesShortcut({ ...ctrl, metaKey: true }, EDITOR_SHORTCUTS.apply, false),
  );
});

test('shortcut labels reflect platform and Monaco formatting keys', () => {
  assert.equal(shortcutLabel(EDITOR_SHORTCUTS.save, true), '⇧⌘S');
  assert.equal(shortcutLabel(EDITOR_SHORTCUTS.save, false), 'Ctrl+Shift+S');
  assert.equal(shortcutLabel(formatShortcut('linux'), false), 'Ctrl+Shift+I');
  assert.equal(shortcutLabel(formatShortcut('windows'), false), 'Shift+Alt+F');
});
