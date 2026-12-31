import { useSetting } from '@chimera/interface';
import { createMDYTheme } from '@chimera/ui';
import { alpha, darken, lighten } from '@chimera/utils';
import {
  argbFromHex,
  hexFromArgb,
  Theme,
  themeFromSourceColor,
} from '@material/material-color-utilities';
import { ThemeProvider } from '@mui/material/styles';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import {
  createContext,
  PropsWithChildren,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import {
  THEME_CSS_VARS_KEY,
  THEME_PALETTE_KEY,
} from '@/utils/persisted-state-keys';
import { insertStyle } from '@/utils/styled';
import {
  generateThemeCssVars,
  getThemeScheme,
  ThemeMode,
  type ResolvedThemeMode,
} from '@/utils/theme';
import { windowBoot } from '@/utils/window-boot';

export { ThemeMode } from '@/utils/theme';

const appWindow = getCurrentWebviewWindow();

export const DEFAULT_COLOR = '#1867C0';

const DEFAULT_FONT_FAMILY = `"Roboto", "Helvetica", "Arial", sans-serif, "Color Emoji Flags"," Color Emoji"`;

const CUSTOM_THEME_KEY = 'custom-theme' as const;

const changeHtmlThemeMode = (mode: Omit<ThemeMode, 'system'>) => {
  const root = document.documentElement;

  if (mode === ThemeMode.DARK) {
    root.classList.add(ThemeMode.DARK);
  } else {
    root.classList.remove(ThemeMode.DARK);
  }

  if (mode === ThemeMode.LIGHT) {
    root.classList.add(ThemeMode.LIGHT);
  } else {
    root.classList.remove(ThemeMode.LIGHT);
  }
};

const getSystemThemeMode = () => {
  return window.matchMedia('(prefers-color-scheme: dark)').matches
    ? ThemeMode.DARK
    : ThemeMode.LIGHT;
};

const applyRootStyleVar = (mode: ResolvedThemeMode, themePalette: Theme) => {
  const root = document.documentElement;
  const scheme = getThemeScheme(themePalette, mode);
  const secondaryColor = hexFromArgb(scheme.secondary);
  const primaryColor = hexFromArgb(scheme.primary);
  const reactRootDom = document.getElementById('root');
  const isDarkMode = mode === ThemeMode.DARK;

  root.style.setProperty(
    '--background-color',
    isDarkMode ? darken(secondaryColor, 0.95) : lighten(secondaryColor, 0.95),
  );
  root.style.setProperty(
    '--selection-color',
    isDarkMode ? '#d5d5d5' : '#f5f5f5',
  );
  root.style.setProperty(
    '--scroller-color',
    isDarkMode ? '#54545480' : '#90939980',
  );
  root.style.setProperty('--primary-main', primaryColor);
  root.style.setProperty('--background-color-alpha', alpha(primaryColor, 0.1));

  if (reactRootDom) {
    reactRootDom.classList.toggle(ThemeMode.DARK, isDarkMode);
    reactRootDom.classList.toggle(ThemeMode.LIGHT, !isDarkMode);
  }
};

export type ThemePreview = { color?: string; mode?: ThemeMode };

const ThemeContext = createContext<{
  themePalette: Theme;
  themeCssVars: string;
  themeColor: string;
  setThemeColor: (color: string) => Promise<void>;
  themeMode: ThemeMode;
  currentThemeMode: ResolvedThemeMode;
  setThemeMode: (mode: ThemeMode) => Promise<void>;
  setThemePreview: (preview: ThemePreview | null) => void;
} | null>(null);

export function useExperimentalThemeContext() {
  const context = useContext(ThemeContext);

  if (!context) {
    throw new Error(
      'useExperimentalThemeContext must be used within a ExperimentalThemeProvider',
    );
  }

  return context;
}

export function ExperimentalThemeProvider({ children }: PropsWithChildren) {
  const themeMode = useSetting('theme_mode');

  const themeColor = useSetting('theme_color');
  const [resolvedThemeMode, setResolvedThemeMode] =
    useState<ResolvedThemeMode>(getSystemThemeMode());

  const [preview, setPreview] = useState<ThemePreview | null>(null);
  const effectiveColor =
    preview?.color ??
    themeColor.value ??
    windowBoot.state?.settings.theme_color;
  const effectiveMode =
    preview?.mode ?? themeMode.value ?? windowBoot.state?.settings.theme_mode;
  const [cachedTheme] = useState(() => {
    try {
      const palette = localStorage.getItem(THEME_PALETTE_KEY);
      const cssVars = localStorage.getItem(THEME_CSS_VARS_KEY);
      if (palette && cssVars) {
        const parsed = JSON.parse(palette) as Theme;
        const css = JSON.parse(cssVars);
        if (
          parsed?.schemes?.light &&
          parsed?.schemes?.dark &&
          typeof css === 'string'
        ) {
          return { palette: parsed, cssVars: css };
        }
      }
    } catch {
      /* fall through to the default */
    }
    const palette = themeFromSourceColor(argbFromHex(DEFAULT_COLOR));
    return { palette, cssVars: generateThemeCssVars(palette) };
  });
  const theme = useMemo(() => {
    if (effectiveColor === undefined) return cachedTheme;
    const palette = themeFromSourceColor(
      argbFromHex(effectiveColor || DEFAULT_COLOR),
    );
    return { palette, cssVars: generateThemeCssVars(palette) };
  }, [effectiveColor, cachedTheme]);

  useEffect(() => {
    insertStyle(CUSTOM_THEME_KEY, theme.cssVars);
  }, [theme.cssVars]);
  useEffect(() => {
    // Only cache the persisted theme, never a preview.
    if (theme === cachedTheme || effectiveColor !== themeColor.value) return;
    try {
      localStorage.setItem(THEME_PALETTE_KEY, JSON.stringify(theme.palette));
      localStorage.setItem(THEME_CSS_VARS_KEY, JSON.stringify(theme.cssVars));
    } catch {
      /* quota or unavailable storage */
    }
  }, [theme, cachedTheme, effectiveColor, themeColor.value]);

  const colorRef = useRef(themeColor);
  colorRef.current = themeColor;
  const setThemeColor = useCallback(async (color: string) => {
    const setting = colorRef.current;
    if (setting.value === undefined) {
      throw new Error('Theme settings are not loaded');
    }
    if (color !== setting.value) {
      await setting.upsert(color);
      const confirmed = await setting.refetch();
      if (confirmed.data?.theme_color?.toLowerCase() !== color.toLowerCase()) {
        throw new Error('Theme color save was not confirmed');
      }
    }
  }, []);
  const setThemePreview = useCallback((next: ThemePreview | null) => {
    setPreview((current) =>
      current?.color === next?.color && current?.mode === next?.mode
        ? current
        : next,
    );
  }, []);

  const applyThemeMode = useCallback((mode: ResolvedThemeMode) => {
    changeHtmlThemeMode(mode);
    setResolvedThemeMode(mode);
  }, []);

  // initialize theme mode on mount
  useEffect(() => {
    let cancelled = false;
    const initializeTheme = async () => {
      if (effectiveMode === ThemeMode.SYSTEM) {
        // Apply a synchronous system fallback first to avoid a light flash.
        applyThemeMode(getSystemThemeMode());

        const systemTheme = await appWindow.theme();
        if (cancelled) return;
        applyThemeMode(
          systemTheme === ThemeMode.DARK ? ThemeMode.DARK : ThemeMode.LIGHT,
        );
      } else if (
        effectiveMode === ThemeMode.LIGHT ||
        effectiveMode === ThemeMode.DARK
      ) {
        applyThemeMode(
          effectiveMode === 'dark' ? ThemeMode.DARK : ThemeMode.LIGHT,
        );
      } else {
        // Setting value may still be loading; keep current class to avoid visual flicker.
      }
    };

    void initializeTheme().catch(() => {
      if (!cancelled && effectiveMode === ThemeMode.SYSTEM) {
        applyThemeMode(getSystemThemeMode());
      }
    });
    return () => {
      cancelled = true;
    };
  }, [applyThemeMode, effectiveMode]);

  // listen to theme changed event and change html theme mode
  useEffect(() => {
    const unlisten = appWindow.onThemeChanged((e) => {
      if (effectiveMode === ThemeMode.SYSTEM) {
        applyThemeMode(
          e.payload === ThemeMode.DARK ? ThemeMode.DARK : ThemeMode.LIGHT,
        );
      }
    });

    return () => {
      void unlisten.then((fn) => fn()).catch(() => {});
    };
  }, [applyThemeMode, effectiveMode]);

  const setThemeMode = useCallback(
    async (mode: ThemeMode) => {
      // if theme mode is not system, change html theme mode
      if (mode !== ThemeMode.SYSTEM) {
        applyThemeMode(mode);
      }

      if (mode !== themeMode.value) {
        await themeMode.upsert(mode);
      }
    },
    [applyThemeMode, themeMode],
  );

  const currentThemeMode = useMemo<ResolvedThemeMode>(() => {
    if (effectiveMode === ThemeMode.DARK) {
      return ThemeMode.DARK;
    }

    if (effectiveMode === ThemeMode.LIGHT) {
      return ThemeMode.LIGHT;
    }

    return resolvedThemeMode;
  }, [resolvedThemeMode, effectiveMode]);

  useEffect(() => {
    applyRootStyleVar(currentThemeMode, theme.palette);
  }, [theme.palette, currentThemeMode]);

  const muiTheme = useMemo(
    () =>
      createMDYTheme(
        effectiveColor || hexFromArgb(theme.palette.source),
        DEFAULT_FONT_FAMILY,
      ),
    [effectiveColor, theme.palette.source],
  );

  return (
    <ThemeContext.Provider
      value={{
        themePalette: theme.palette,
        themeCssVars: theme.cssVars,
        themeColor: themeColor.value || DEFAULT_COLOR,
        setThemeColor,
        themeMode: themeMode.value as ThemeMode,
        currentThemeMode,
        setThemeMode,
        setThemePreview,
      }}
    >
      <ThemeProvider theme={muiTheme}>{children}</ThemeProvider>
    </ThemeContext.Provider>
  );
}
