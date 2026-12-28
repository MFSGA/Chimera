import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const messagesDirectory = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  '../../frontend/chimera/messages',
);

const supportedLocales = new Set(['en', 'ja', 'ru', 'zh-cn', 'zh-tw']);
const localeAliases: Record<string, string> = {
  'en-us': 'en',
  'ja-jp': 'ja',
};

export function normalizeLocale(value: unknown): string | null {
  if (typeof value !== 'string') return null;

  const normalized = value.toLowerCase();
  const locale = localeAliases[normalized] ?? normalized;
  return supportedLocales.has(locale) ? locale : null;
}

// Startup may correct a locale left in the WebView cache by another spec.
// Observe the existing language setting without writing to the application.
export async function waitForLocaleSynchronization(
  handle: string,
  readConfig: () => Promise<{ language?: string | null }>,
) {
  let lastState: unknown;
  try {
    const result = await browser.waitUntil(
      async () => {
        try {
          const config = await readConfig();
          const ui = await browser.execute(() => ({
            ready:
              document.readyState === 'complete' &&
              (document.getElementById('root')?.childElementCount ?? 0) > 0,
            language: document.documentElement.lang.toLowerCase(),
            cachedLanguage: localStorage.getItem(
              btoa('paraglide-language-cache'),
            ),
          }));
          const configuredLocale = normalizeLocale(config.language);
          const cachedLocale = normalizeLocale(ui.cachedLanguage);
          const expectedLocale = configuredLocale ?? cachedLocale ?? 'en';
          const cacheSynchronized =
            configuredLocale === null || cachedLocale === configuredLocale;
          lastState = {
            handle,
            configured: config.language,
            cachedLocale,
            cacheSynchronized,
            expectedLocale,
            ...ui,
          };
          return (
            ui.ready && ui.language === expectedLocale && cacheSynchronized
          );
        } catch (error) {
          // Return a terminal result. WDIO may retry a rejected condition.
          return { error };
        }
      },
      {
        timeout: 30_000,
        interval: 250,
        timeoutMsg: `${handle} locale did not synchronize before its snapshot.`,
      },
    );
    if (typeof result === 'object') throw result.error;
  } catch (cause) {
    throw new Error(
      `${handle} locale did not synchronize before its snapshot: ${JSON.stringify(lastState)}`,
      { cause },
    );
  }
}

export async function readAppMessageCatalog(): Promise<
  Record<string, unknown>
> {
  const locale = await browser.execute(() =>
    document.documentElement.lang.toLowerCase(),
  );
  const locales = [...new Set([locale, locale.split('-')[0]])];

  for (const candidate of locales) {
    const messagesPath = path.join(messagesDirectory, `${candidate}.json`);
    if (fs.existsSync(messagesPath)) {
      return JSON.parse(fs.readFileSync(messagesPath, 'utf8')) as Record<
        string,
        unknown
      >;
    }
  }

  throw new Error(`No message catalog was found for locale ${locale}.`);
}

export function xpathLiteral(value: string): string {
  if (!value.includes("'")) return `'${value}'`;
  return `concat(${value
    .split("'")
    .map((part) => `'${part}'`)
    .join(`, "'", `)})`;
}
