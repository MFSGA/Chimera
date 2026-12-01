import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { compileCustomCss } from '../src/utils/custom-css-compiler';
import {
  addItem,
  decodeCustomCssState,
  EMPTY_CUSTOM_CSS_STATE,
  migrateLegacyCustomCss,
  removeItem,
  reorderItems,
  resolveActiveStyles,
  setPresetEnabled,
  updateItem,
  type CustomCssItem,
  type CustomCssPreset,
} from '../src/utils/custom-css-items';

const item = (id: string, enabled = true): CustomCssItem => ({
  id,
  name: id,
  enabled,
  source: '.' + id + ' {}',
  compiled: '.' + id + ' {}',
});
const preset = (id: string): CustomCssPreset => ({
  id,
  name: () => id,
  description: () => id,
  source: '.' + id + ' {}',
});
test('legacy source and compiled CSS survive one-item migration including compiled-only legacy data', () => {
  assert.deepEqual(
    migrateLegacyCustomCss(null, null, 'Legacy'),
    EMPTY_CUSTOM_CSS_STATE,
  );
  assert.deepEqual(migrateLegacyCustomCss('a {}', '.a {}', 'Legacy').items[0], {
    id: 'legacy',
    name: 'Legacy',
    enabled: true,
    source: 'a {}',
    compiled: '.a {}',
  });
  assert.equal(
    migrateLegacyCustomCss(null, '.a {}', 'Legacy').items[0].source,
    '.a {}',
  );
});
test('item mutation, order and preset toggles do not lose unlisted items', () => {
  let state = addItem(
    addItem(addItem(EMPTY_CUSTOM_CSS_STATE, item('a')), item('b')),
    item('c'),
  );
  state = updateItem(state, 'b', { enabled: false });
  state = reorderItems(state, ['c', 'c', 'unknown', 'a']);
  assert.deepEqual(
    state.items.map((it) => it.id),
    ['c', 'a', 'b'],
  );
  assert.equal(state.items[2].enabled, false);
  assert.deepEqual(
    removeItem(state, 'a').items.map((it) => it.id),
    ['c', 'b'],
  );
  assert.deepEqual(
    setPresetEnabled(setPresetEnabled(state, 'one', true), 'one', true)
      .enabledPresets,
    ['one'],
  );
});
test('rejects malformed or duplicate stored item data instead of destroying it', () => {
  assert.equal(decodeCustomCssState(null), null);
  assert.deepEqual(
    decodeCustomCssState(EMPTY_CUSTOM_CSS_STATE),
    EMPTY_CUSTOM_CSS_STATE,
  );
  for (const invalid of [
    42,
    {},
    { items: [item('a'), item('a')], enabledPresets: [] },
    { items: [item('a/b')], enabledPresets: [] },
  ]) {
    assert.throws(() => decodeCustomCssState(invalid));
  }
});
test('active presets cascade before enabled items and failed presets do not block others', async () => {
  const errors: string[] = [];
  const styles = await resolveActiveStyles(
    {
      items: [item('a'), item('off', false), item('c')],
      enabledPresets: ['two', 'bad', 'one'],
    },
    [preset('one'), preset('bad'), preset('two')],
    async (p) => {
      if (p.id === 'bad') throw new Error('bad preset');
      return p.source;
    },
    (p) => errors.push(p.id),
  );
  assert.deepEqual(errors, ['bad']);
  assert.deepEqual(
    styles.map((s) => s.id),
    [
      'chimera-custom-css-preset-one',
      'chimera-custom-css-preset-two',
      'chimera-custom-css-item-a',
      'chimera-custom-css-item-c',
    ],
  );
});
test('all bundled reference presets compile to actual data-slot selectors', async () => {
  const dir = new URL('../src/assets/custom-css-presets/', import.meta.url);
  const files = readdirSync(dir).filter((name) => name.endsWith('.less'));
  assert.equal(files.length, 3);
  for (const file of files) {
    const css = await compileCustomCss(
      readFileSync(new URL(file, dir), 'utf8'),
    );
    assert.match(css, /\[data-slot=["']/);
    assert.doesNotMatch(
      css,
      /(^|[\s>},])(app-|animated-tabs-|navbar-)[a-z-]+\s*[{,]/,
    );
  }
});
