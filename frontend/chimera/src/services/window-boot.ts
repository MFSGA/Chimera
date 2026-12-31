import { setLocale } from '@/paraglide/runtime';
import { normalizeLanguage } from '@/utils/language';
import type { takeWindowBoot } from '@/utils/window-boot';

export function applyWindowBoot({ state }: ReturnType<typeof takeWindowBoot>) {
  const language = normalizeLanguage(state?.settings.language);
  if (language) setLocale(language, { reload: false });
}
