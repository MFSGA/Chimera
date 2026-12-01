import { useKvStorage } from '@interface/hooks';
import { useCallback } from 'react';
import { compileCustomCss } from '@/utils/custom-css-compiler';
import { insertStyle } from '@/utils/styled';

const CUSTOM_CSS_KV_KEY = 'custom-css';
const CUSTOM_CSS_COMPILED_KV_KEY = 'custom-css-compiled';

const STYLE_ID = 'chimera-custom-css';

export default function useCustomCss() {
  const [
    customCss,
    setCustomCss,
    { isLoading: isCustomCssLoading, readError: customCssReadError },
  ] = useKvStorage<string | null>(CUSTOM_CSS_KV_KEY, null);

  const [
    compiledCss,
    setCompiledCss,
    { isLoading: isCompiledCssLoading, readError: compiledCssReadError },
  ] = useKvStorage<string | null>(CUSTOM_CSS_COMPILED_KV_KEY, null);

  const tryInjectCss = useCallback(() => {
    if (compiledCss !== null) {
      insertStyle(STYLE_ID, compiledCss);
    }
  }, [compiledCss]);

  /** Compile raw CSS source, save the compiled result to KV, and inject it into the DOM. */
  const upsert = useCallback(
    async (rawCss: string) => {
      const compiled = await compileCustomCss(rawCss);
      if (!(await setCustomCss(rawCss))) {
        throw new Error('Custom CSS source save failed');
      }
      if (!(await setCompiledCss(compiled))) {
        throw new Error('Compiled CSS save failed');
      }
    },
    [setCustomCss, setCompiledCss],
  );

  return {
    value: customCss,
    upsert,
    isLoading: isCustomCssLoading || isCompiledCssLoading,
    readError: customCssReadError ?? compiledCssReadError,
    tryInjectCss,
  };
}
