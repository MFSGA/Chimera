import {
  argbFromHex,
  themeFromSourceColor,
} from '@material/material-color-utilities';
import { generateThemeCssVars } from '@/utils/theme';

// The desktop entry applies the main baseline to main and candidate windows.
// Legacy and the profile editor only receive the runtime palette. This models
// the default theme at startup, without persisting any user settings.
export function installDiagnosticWindowTheme(
  kind: 'main' | 'candidate' | 'legacy' | 'editor',
  mode: 'light' | 'dark' = 'light',
) {
  const root = document.documentElement;
  const original = root.className;
  root.classList.toggle(
    'chimera-main',
    kind === 'main' || kind === 'candidate',
  );
  root.classList.toggle('dark', mode === 'dark');
  root.classList.toggle('light', mode === 'light');
  const style = document.createElement('style');
  style.textContent = generateThemeCssVars(
    themeFromSourceColor(argbFromHex('#1867C0')),
  );
  document.head.append(style);
  return async () => {
    style.remove();
    root.className = original;
  };
}
