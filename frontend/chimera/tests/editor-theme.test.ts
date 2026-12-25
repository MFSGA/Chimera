import assert from 'node:assert/strict';
import {
  argbFromHex,
  themeFromSourceColor,
} from '@material/material-color-utilities';
import { test } from 'vitest';
import {
  createMonacoTheme,
  monacoThemeName,
} from '../src/pages/(editor)/editor/_modules/monaco-theme';
import {
  generateThemeCssVars,
  getSyntaxColors,
  ThemeMode,
  type Theme,
} from '../src/utils/theme';

test('Monaco and read-only syntax use the same Material theme roles', () => {
  for (const color of ['#1867C0', '#C01867']) {
    const palette = themeFromSourceColor(argbFromHex(color));
    const css = generateThemeCssVars(palette);
    for (const mode of [ThemeMode.LIGHT, ThemeMode.DARK] as const) {
      const syntax = getSyntaxColors(palette, mode);
      const theme = createMonacoTheme(palette, mode);
      assert.equal(theme.base, mode === ThemeMode.DARK ? 'vs-dark' : 'vs');
      assert.equal(theme.colors['editor.foreground'], syntax.foreground);
      assert.equal(
        theme.rules.find((rule) => rule.token === 'type.yaml')?.foreground,
        syntax.keyword.slice(1),
      );
      assert.equal(
        theme.rules.find((rule) => rule.token === 'string')?.foreground,
        syntax.stringExpression.slice(1),
      );
      assert.ok(
        css.includes(
          `--syntax-token-string-expression: ${syntax.stringExpression};`,
        ),
      );
      assert.equal(monacoThemeName(mode), `chimera-${mode}`);
      assert.match(
        theme.colors['editor.selectionBackground'],
        /^#[0-9a-f]{8}$/i,
      );
    }
  }
});

test('persisted plain-object theme palettes match live Material scheme instances', () => {
  const palette = themeFromSourceColor(argbFromHex('#1867C0'));
  const cached = JSON.parse(JSON.stringify(palette)) as Theme;
  for (const mode of [ThemeMode.LIGHT, ThemeMode.DARK] as const) {
    assert.deepEqual(
      createMonacoTheme(cached, mode),
      createMonacoTheme(palette, mode),
    );
  }
  assert.equal(generateThemeCssVars(cached), generateThemeCssVars(palette));
});
