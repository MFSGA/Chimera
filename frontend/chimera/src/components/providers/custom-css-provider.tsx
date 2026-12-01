import { useKvStorage } from '@interface/hooks';
import { useEffect, useRef, useState, type PropsWithChildren } from 'react';
import { CUSTOM_CSS_PRESETS } from '@/assets/custom-css-presets';
import { OS } from '@/consts';
import useCustomCss, {
  LEGACY_CUSTOM_CSS_COMPILED_KV_KEY,
  LEGACY_CUSTOM_CSS_KV_KEY,
  reportCustomCssError,
} from '@/hooks/use-custom-css';
import * as m from '@/paraglide/messages';
import { compileCustomCss } from '@/utils/custom-css-compiler';
import {
  isCustomCssStyleId,
  migrateLegacyCustomCss,
  resolveActiveStyles,
  type CustomCssPreset,
} from '@/utils/custom-css-items';
import { insertStyle, removeStyle } from '@/utils/styled';

const decodeLegacyCss = (value: unknown): string | null => {
  if (value === null || typeof value === 'string') return value;
  throw new Error('Invalid legacy CSS value');
};

// A preset's source never changes while the app runs, so compile it once.
const compiledPresets = new Map<string, Promise<string>>();

function compilePreset(preset: CustomCssPreset) {
  let compiled = compiledPresets.get(preset.id);

  if (!compiled) {
    compiled = compileCustomCss(preset.source);
    // Let a failed compile be retried instead of cached.
    compiled.catch(() => compiledPresets.delete(preset.id));
    compiledPresets.set(preset.id, compiled);
  }

  return compiled;
}

/**
 * Keeps the injected `<style>` elements in step with the saved state: one per
 * enabled preset and item, in cascade order.
 */
export default function CustomCssProvider({ children }: PropsWithChildren) {
  const { state, isMigrated, isLoading, readError, refresh, setState } =
    useCustomCss();

  const [
    legacySource,
    ,
    { isLoading: isLegacySourceLoading, readError: legacySourceError },
  ] = useKvStorage<string | null>(LEGACY_CUSTOM_CSS_KV_KEY, null, {
    confirmedOnly: true,
    migrate: decodeLegacyCss,
  });
  const [
    legacyCompiled,
    ,
    { isLoading: isLegacyCompiledLoading, readError: legacyCompiledError },
  ] = useKvStorage<string | null>(LEGACY_CUSTOM_CSS_COMPILED_KV_KEY, null, {
    confirmedOnly: true,
    migrate: decodeLegacyCss,
  });

  const isLegacyLoading = isLegacySourceLoading || isLegacyCompiledLoading;

  const migrationAttempted = useRef(false);
  const [migrationRetry, setMigrationRetry] = useState(0);
  useEffect(() => {
    if (isMigrated) return;
    const retry = () => {
      migrationAttempted.current = false;
      void refresh().then(() => setMigrationRetry((value) => value + 1));
    };
    window.addEventListener('focus', retry);
    return () => window.removeEventListener('focus', retry);
  }, [isMigrated, refresh]);

  // Carry the single CSS string of earlier versions over once. The old keys
  // stay, so a downgrade still finds its CSS. Every window runs this, so the
  // write keeps whatever another window saved first.
  useEffect(() => {
    if (
      isLoading ||
      isLegacyLoading ||
      isMigrated ||
      readError ||
      legacySourceError ||
      legacyCompiledError ||
      migrationAttempted.current
    ) {
      return;
    }

    migrationAttempted.current = true;
    void setState(
      (prev) =>
        prev ??
        migrateLegacyCustomCss(
          legacySource,
          legacyCompiled,
          m.custom_css_legacy_item_name(),
        ),
    )
      .then((saved) => {
        if (!saved) {
          void reportCustomCssError(
            new Error('Custom CSS migration was not confirmed'),
          );
        }
      })
      .catch(reportCustomCssError);
  }, [
    migrationRetry,
    readError,
    legacySourceError,
    legacyCompiledError,
    isLoading,
    isLegacyLoading,
    isMigrated,
    legacySource,
    legacyCompiled,
    setState,
  ]);

  useEffect(() => {
    if (isLoading || readError) return;
    if (!isMigrated) {
      if (!isLegacyLoading && !legacyCompiledError) {
        document.head
          .querySelectorAll<HTMLStyleElement>('style[id]')
          .forEach((element) => {
            if (isCustomCssStyleId(element.id)) removeStyle(element.id);
          });
        if (legacyCompiled !== null) {
          insertStyle('chimera-custom-css', legacyCompiled);
        } else removeStyle('chimera-custom-css');
      }
      return;
    }

    let cancelled = false;

    resolveActiveStyles(
      state,
      CUSTOM_CSS_PRESETS.filter(
        (preset) => !preset.platform || OS === preset.platform,
      ),
      compilePreset,
      (preset, error) => console.error(`Custom CSS preset ${preset.id}`, error),
    ).then((styles) => {
      if (cancelled) {
        return;
      }

      removeStyle('chimera-custom-css');
      // `insertStyle` appends, so replace every style to keep the cascade order.
      document.head
        .querySelectorAll<HTMLStyleElement>('style[id]')
        .forEach((element) => {
          if (isCustomCssStyleId(element.id)) {
            removeStyle(element.id);
          }
        });

      styles.forEach((style) => insertStyle(style.id, style.css));
    });

    return () => {
      cancelled = true;
    };
  }, [
    isLoading,
    readError,
    isMigrated,
    isLegacyLoading,
    legacyCompiled,
    legacyCompiledError,
    state,
  ]);

  return <>{children}</>;
}
